use fchat_storage::ImageUploaderSettings;
use image::codecs::{png::PngDecoder, webp::WebPDecoder};
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader, Limits};
use std::io::Cursor;
use std::path::Path;

pub fn mime_for_filename(filename: &str) -> &'static str {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        _ => "application/octet-stream",
    }
}

pub fn generate_test_png() -> Vec<u8> {
    let img = image::RgbaImage::from_fn(16, 16, |x, y| {
        if (x + y) % 2 == 0 {
            image::Rgba([0x3b, 0x82, 0xf6, 0xff])
        } else {
            image::Rgba([0x10, 0xb9, 0x81, 0xff])
        }
    });
    let mut out = Cursor::new(Vec::new());
    let _ = DynamicImage::ImageRgba8(img).write_to(&mut out, ImageFormat::Png);
    out.into_inner()
}

/// Inspect animation before decoding. A still-image decoder would silently
/// replace an animation with its first frame.
fn decode_still(bytes: &[u8], max_dim: u32, webp: bool) -> Option<DynamicImage> {
    let reader = Cursor::new(bytes);
    let mut limits = Limits::default();
    let mut decoder: Box<dyn ImageDecoder + '_> = match image::guess_format(bytes).ok()? {
        ImageFormat::Png => {
            let png = PngDecoder::with_limits(reader, limits.clone()).ok()?;
            if png.is_apng().ok()? {
                return None;
            }
            Box::new(png)
        }
        ImageFormat::WebP => {
            let decoder = WebPDecoder::new(reader).ok()?;
            let (width, height) = decoder.dimensions();
            if decoder.has_animation() || (webp && width.max(height) <= max_dim) {
                return None;
            }
            Box::new(decoder)
        }
        format @ (ImageFormat::Jpeg | ImageFormat::Bmp) => Box::new(
            ImageReader::with_format(reader, format)
                .into_decoder()
                .ok()?,
        ),
        // Preserve GIFs and any unsupported format byte-for-byte.
        _ => return None,
    };
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    Some(image)
}

fn encode_webp(image: &DynamicImage, quality: u8) -> Option<Vec<u8>> {
    let (width, height) = image.dimensions();
    let quality = quality.clamp(1, 100);
    let rgba;
    let encoder = match image {
        DynamicImage::ImageRgb8(rgb) => webp::Encoder::from_rgb(rgb, width, height),
        DynamicImage::ImageRgba8(pixels) => webp::Encoder::from_rgba(pixels, width, height),
        _ => {
            rgba = image.to_rgba8();
            webp::Encoder::from_rgba(&rgba, width, height)
        }
    };
    // WebP preserves the alpha channel even when RGB is compressed.
    let mut config = webp::WebPConfig::new().ok()?;
    config.quality = quality.into();
    if quality == 100 {
        config.lossless = 1;
        config.exact = 1; // Keep RGB values even at fully transparent pixels.
    }
    let encoded = encoder.encode_advanced(&config).ok()?;
    Some(encoded.to_vec())
}

fn fallback(image: DynamicImage, quality: u8) -> Option<(&'static str, Vec<u8>)> {
    let mut out = Cursor::new(Vec::new());
    if image.color().has_alpha() && image.pixels().any(|(_, _, p)| p[3] != 255) {
        image.write_to(&mut out, ImageFormat::Png).ok()?;
        Some(("png", out.into_inner()))
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(50, 100))
            .encode_image(&image.into_rgb8())
            .ok()?;
        Some(("jpg", out.into_inner()))
    }
}

pub fn optimize_image_bytes(
    filename: &str,
    raw_bytes: Vec<u8>,
    settings: &ImageUploaderSettings,
) -> (String, String, Vec<u8>) {
    let original = |bytes| {
        (
            filename.to_owned(),
            mime_for_filename(filename).to_owned(),
            bytes,
        )
    };
    if !settings.optimize_images {
        return original(raw_bytes);
    }
    let webp = settings.use_webp_for(&settings.active_provider);
    let max_dim = settings.max_dimension.clamp(256, 8192);
    let Some(mut image) = decode_still(&raw_bytes, max_dim, webp) else {
        return original(raw_bytes);
    };
    let resized = image.width().max(image.height()) > max_dim;
    if resized {
        image = image.resize(max_dim, max_dim, FilterType::Lanczos3);
    }

    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("image");

    if webp {
        if let Some(encoded) = encode_webp(&image, settings.webp_quality) {
            // The user's maximum dimension takes priority over keeping the source.
            if !resized && settings.webp_only_if_smaller && encoded.len() >= raw_bytes.len() {
                return original(raw_bytes);
            }
            return (format!("{stem}.webp"), "image/webp".into(), encoded);
        }
    }
    if let Some((extension, bytes)) = fallback(image, settings.jpeg_quality) {
        let name = format!("{stem}.{extension}");
        let mime = mime_for_filename(&name).to_owned();
        return (name, mime, bytes);
    }
    original(raw_bytes)
}

fn unique_clipboard_filename(ext: &str) -> String {
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..8];
    format!("clipboard-{short_id}.{ext}")
}

/// Read an image from the OS clipboard (supports Wayland `wl-paste` + cross-platform `arboard`).
pub fn read_clipboard_image() -> Option<(String, Vec<u8>)> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        if let Some(img) = read_wayland_clipboard_image() {
            return Some(img);
        }
    }

    let mut cb = arboard::Clipboard::new().ok()?;
    let img = cb.get_image().ok()?;
    let rgba =
        image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())?;
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(rgba)
        .write_to(&mut out, ImageFormat::Png)
        .ok()?;
    Some((unique_clipboard_filename("png"), out.into_inner()))
}

#[cfg(target_os = "linux")]
fn read_wayland_clipboard_image() -> Option<(String, Vec<u8>)> {
    let list = std::process::Command::new("wl-paste")
        .arg("--list-types")
        .output()
        .ok()?;
    if !list.status.success() {
        return None;
    }
    let types = String::from_utf8_lossy(&list.stdout);
    let preferred = [
        ("image/gif", "gif"),
        ("image/png", "png"),
        ("image/jpeg", "jpg"),
        ("image/webp", "webp"),
    ];
    for (mime, ext) in preferred {
        if types.lines().any(|l| l.trim() == mime) {
            let out = std::process::Command::new("wl-paste")
                .args(["--type", mime])
                .output()
                .ok()?;
            if out.status.success() && !out.stdout.is_empty() {
                return Some((unique_clipboard_filename(ext), out.stdout));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;
