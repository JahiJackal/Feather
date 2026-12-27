//! Visualiser remote image fetching/decoding, transparent border trimming,
//! and Share-to-Clipboard stage image capture helpers.

use crate::svg_silhouettes::{parse_document, Vector};
use egui::{Color32, ColorImage, Rect};
use image::{DynamicImage, RgbaImage};
use std::borrow::Cow;
#[cfg(target_os = "linux")]
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetHeightUnit {
    Cm,
    Meters,
    Inches,
    Feet,
}

impl PresetHeightUnit {
    pub const ALL: [Self; 4] = [Self::Cm, Self::Meters, Self::Inches, Self::Feet];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cm => "cm",
            Self::Meters => "m",
            Self::Inches => "in",
            Self::Feet => "ft",
        }
    }

    pub fn to_cm(self, value: f64) -> f64 {
        match self {
            Self::Cm => value,
            Self::Meters => value * 100.0,
            Self::Inches => value * 2.54,
            Self::Feet => value * 30.48,
        }
    }
}

/// Format a shareable `[url=...]Visualiser: <size>[/url]` BBCode tag for a real image URL
/// and height in cm. Returns `None` if `url` is not a valid `http://` or `https://` URL.
pub fn format_visualiser_bbcode(url: &str, height_cm: f64) -> Option<String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return None;
    }
    let clean_size = if height_cm >= 100.0 {
        let m = (height_cm / 100.0).floor() as u64;
        let rem_cm = (height_cm - (m as f64) * 100.0).round() as u64;
        if rem_cm == 0 {
            format!("{m}m")
        } else if rem_cm >= 100 {
            format!("{}m", m + 1)
        } else {
            format!("{m}m{rem_cm:02}cm")
        }
    } else if (height_cm - height_cm.round()).abs() < 0.05 {
        format!("{}cm", height_cm.round() as u64)
    } else {
        format!("{height_cm:.1}cm")
    };
    Some(format!("[url={trimmed}]Visualiser: {clean_size}[/url]"))
}

/// Decode raw image bytes (PNG/WebP/JPEG/GIF/SVG) into an `egui::ColorImage`
/// with transparent margins auto-trimmed for accurate height scaling.
pub fn decode_preset_bytes(raw: &[u8], ext_hint: &str) -> Result<DownloadedRemotePreset, String> {
    let looks_svg = ext_hint.eq_ignore_ascii_case("svg")
        || std::str::from_utf8(&raw[..raw.len().min(512)])
            .ok()
            .is_some_and(|s| s.to_ascii_lowercase().contains("<svg"));

    if looks_svg {
        let svg_text =
            std::str::from_utf8(raw).map_err(|e| format!("Invalid UTF-8 in SVG: {e}"))?;
        let ink = Color32::from_rgb(18, 20, 26);
        let vector = parse_document(svg_text, ink)?;
        return Ok(DownloadedRemotePreset {
            image: vector.preview(1024),
            vector: Some(std::sync::Arc::new(vector)),
        });
    }

    let decoded = image::load_from_memory(raw).map_err(|e| format!("Invalid image file: {e}"))?;
    let rgba = decoded.to_rgba8();
    let trimmed = trim_transparent_borders(&rgba);
    // Downscale very large images so GPU texture uploads stay fast and crisp
    let final_rgba = if trimmed.height() > 768 || trimmed.width() > 768 {
        DynamicImage::ImageRgba8(trimmed)
            .resize(768, 768, image::imageops::FilterType::Lanczos3)
            .to_rgba8()
    } else {
        trimmed
    };
    let size = [final_rgba.width() as usize, final_rgba.height() as usize];
    Ok(DownloadedRemotePreset {
        image: ColorImage::from_rgba_unmultiplied(size, final_rgba.as_raw()),
        vector: None,
    })
}

pub struct DownloadedRemotePreset {
    pub vector: Option<std::sync::Arc<Vector>>,
    pub image: ColorImage,
}

/// Fetch a remote image URL (PNG/WebP/JPG/GIF/SVG) on a background thread and decode it
/// for on-demand display in the Visualiser.
pub fn spawn_remote_preset_fetch(
    url: String,
    ctx: egui::Context,
) -> std::sync::mpsc::Receiver<Result<DownloadedRemotePreset, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let res = (|| -> Result<DownloadedRemotePreset, String> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("Runtime init failed: {e}"))?;
            rt.block_on(async move {
                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(20))
                    .user_agent("Feather")
                    .build()
                    .map_err(|e| format!("HTTP client error: {e}"))?;
                let resp = client
                    .get(&url)
                    .send()
                    .await
                    .map_err(|e| format!("Download failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("Server returned HTTP {}", resp.status()));
                }
                let content_type = resp
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Failed reading image body: {e}"))?;
                if bytes.len() > 20 * 1024 * 1024 {
                    return Err("Image is too large (> 20 MB).".into());
                }
                let url_path = url.split('?').next().unwrap_or(&url);
                let url_ext = Path::new(url_path)
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                let ext = if content_type.contains("svg") || url_ext == "svg" {
                    "svg".to_string()
                } else if content_type.contains("webp") || url_ext == "webp" {
                    "webp".to_string()
                } else if content_type.contains("jpeg")
                    || content_type.contains("jpg")
                    || url_ext == "jpg"
                    || url_ext == "jpeg"
                {
                    "jpg".to_string()
                } else {
                    "png".to_string()
                };
                decode_preset_bytes(&bytes, &ext)
            })
        })();
        let _ = tx.send(res);
        ctx.request_repaint();
    });
    rx
}

/// Trim fully-transparent (alpha <= 8) margins from an RGBA image so silhouettes sit cleanly
/// on the ground line and span their exact configured height.
pub fn trim_transparent_borders(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return img.clone();
    }
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x, y)[3] > 8 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x || min_y > max_y {
        return img.clone();
    }
    let cw = (max_x - min_x + 1).max(1);
    let ch = (max_y - min_y + 1).max(1);
    if cw == w && ch == h {
        return img.clone();
    }
    image::imageops::crop_imm(img, min_x, min_y, cw, ch).to_image()
}

/// Crop a full-window screenshot `ColorImage` to a logical `egui::Rect`.
pub fn crop_color_image(
    full: &ColorImage,
    rect: Rect,
    pixels_per_point: f32,
) -> Option<ColorImage> {
    let fw = full.size[0];
    let fh = full.size[1];
    if fw == 0 || fh == 0 || pixels_per_point <= 0.0 {
        return None;
    }
    let x0 = ((rect.min.x * pixels_per_point).round().max(0.0) as usize).min(fw.saturating_sub(1));
    let y0 = ((rect.min.y * pixels_per_point).round().max(0.0) as usize).min(fh.saturating_sub(1));
    let x1 = ((rect.max.x * pixels_per_point).round().max(0.0) as usize).min(fw);
    let y1 = ((rect.max.y * pixels_per_point).round().max(0.0) as usize).min(fh);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let cw = x1 - x0;
    let ch = y1 - y0;
    let mut pixels = Vec::with_capacity(cw * ch);
    for y in y0..y1 {
        let row = y * fw;
        pixels.extend_from_slice(&full.pixels[row + x0..row + x1]);
    }
    Some(ColorImage {
        size: [cw, ch],
        pixels,
    })
}

/// Save an `egui::ColorImage` to the OS clipboard as an image.
/// Uses `wl-copy` on Wayland and `xclip` on X11 when available so the image persists in the
/// clipboard even after the modal/window loses focus, falling back to `arboard` cross-platform.
pub fn copy_color_image_to_clipboard(img: &ColorImage) -> Result<(), String> {
    let w = img.size[0];
    let h = img.size[1];
    if w == 0 || h == 0 {
        return Err("Captured image is empty.".into());
    }
    let mut rgba_bytes = Vec::with_capacity(w * h * 4);
    for c in &img.pixels {
        rgba_bytes.extend_from_slice(&c.to_srgba_unmultiplied());
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(png_bytes) = encode_rgba_png(w as u32, h as u32, &rgba_bytes) {
            if std::env::var_os("WAYLAND_DISPLAY").is_some()
                && write_stdin_to_cmd("wl-copy", &["--type", "image/png"], &png_bytes).is_ok()
            {
                return Ok(());
            }
            if write_stdin_to_cmd(
                "xclip",
                &["-selection", "clipboard", "-t", "image/png", "-i"],
                &png_bytes,
            )
            .is_ok()
            {
                return Ok(());
            }
        }
    }

    let mut cb = arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    cb.set_image(arboard::ImageData {
        width: w,
        height: h,
        bytes: Cow::Borrowed(&rgba_bytes),
    })
    .map_err(|e| format!("Failed to copy image to clipboard: {e}"))?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn encode_rgba_png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let buf = RgbaImage::from_raw(w, h, rgba.to_vec())
        .ok_or_else(|| "Invalid RGBA buffer size".to_string())?;
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(buf)
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    Ok(out.into_inner())
}

#[cfg(target_os = "linux")]
fn write_stdin_to_cmd(program: &str, args: &[&str], bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn {program}: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(bytes)
            .map_err(|e| format!("Failed to write to {program}: {e}"))?;
    }
    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting for {program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} exited with status {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    #[test]
    fn test_svg_document_with_shapes_and_arcs_rasterizes() {
        let svg = r##"
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
                <circle cx="50" cy="20" r="14" fill="#000"/>
                <rect x="35" y="36" width="30" height="44"/>
                <path d="M 35 80 A 15 15 0 0 0 65 80 Z"/>
            </svg>
        "##;
        let img = parse_document(svg, Color32::BLACK)
            .expect("should rasterize")
            .preview(128);
        assert_eq!(img.size[1], 128);
        assert!(img.size[0] >= 32);
        let filled = img.pixels.iter().filter(|c| c.a() > 128).count();
        assert!(filled > 400, "expected filled pixels, got {filled}");
    }

    #[test]
    fn test_trim_transparent_borders() {
        let mut img = RgbaImage::from_pixel(20, 20, image::Rgba([0, 0, 0, 0]));
        for y in 5..15 {
            for x in 4..12 {
                img.put_pixel(x, y, image::Rgba([10, 20, 30, 255]));
            }
        }
        let trimmed = trim_transparent_borders(&img);
        assert_eq!(trimmed.dimensions(), (8, 10));
    }

    #[test]
    fn test_crop_color_image() {
        let full = ColorImage::new([100, 80], Color32::WHITE);
        let rect = Rect::from_min_max(Pos2::new(10.0, 5.0), Pos2::new(40.0, 25.0));
        let cropped = crop_color_image(&full, rect, 2.0).expect("should crop");
        assert_eq!(cropped.size, [60, 40]);
    }
}
