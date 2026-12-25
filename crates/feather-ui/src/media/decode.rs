//! Bound image decoding separately from HTTP and disk fetches.
use super::DecodedFrame;
use egui::ColorImage;
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, DynamicImage, ImageReader};
use std::io::Cursor;
use std::time::Duration;
use tokio::sync::Semaphore;

const MAX_ANIM_DIM: u32 = 720;
const MAX_GIF_FRAMES: usize = 60;
static DECODE_SLOTS: Semaphore = Semaphore::const_new(2);

type Decoded = (Vec<DecodedFrame>, [u32; 2]);

pub(super) async fn decode_image_bytes(
    bytes: impl AsRef<[u8]> + Send + 'static,
    is_gif_hint: bool,
    max_dim: u32,
) -> Result<Decoded, String> {
    let slot = DECODE_SLOTS.acquire().await.map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        // Keep the permit until the blocking job finishes even if its caller is cancelled.
        let _slot = slot;
        decode(bytes.as_ref(), is_gif_hint, max_dim).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn decode(bytes: &[u8], is_gif_hint: bool, max_dim: u32) -> image::ImageResult<Decoded> {
    if is_gif_hint || bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        if let Ok(decoder) = GifDecoder::new(Cursor::new(bytes)) {
            if let Ok(Some(animation)) = gif_frames(decoder.into_frames(), max_dim) {
                return Ok(animation);
            }
        }
    }
    // Also handles mislabeled GIFs and the first frame of a damaged animation.
    let mut image = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .decode()?;
    if image.width() > max_dim || image.height() > max_dim {
        image = image.resize(max_dim, max_dim, image::imageops::FilterType::Lanczos3);
    }
    let dims = [image.width(), image.height()];
    Ok((vec![convert(image, 100)], dims))
}

fn gif_frames(
    frames: impl Iterator<Item = image::ImageResult<image::Frame>>,
    max_dim: u32,
) -> image::ImageResult<Option<Decoded>> {
    // Look ahead once to preserve the higher resolution of single-frame GIFs.
    let mut frames = frames.take(MAX_GIF_FRAMES).peekable();
    let Some(first) = frames.next().transpose()? else {
        return Ok(None);
    };
    let limit = if frames.peek().is_some() {
        max_dim.min(MAX_ANIM_DIM)
    } else {
        max_dim
    };
    let mut out = Vec::new();
    let mut dims = [0, 0];
    for frame in std::iter::once(Ok(first)).chain(frames) {
        let frame = frame?;
        let (num, den) = frame.delay().numer_denom_ms();
        let ms = num.checked_div(den).unwrap_or(100).max(40);
        let mut image = DynamicImage::ImageRgba8(frame.into_buffer());
        if image.width() > limit || image.height() > limit {
            image = image.thumbnail(limit, limit);
        }
        dims = [image.width(), image.height()];
        out.push(convert(image, ms));
    }
    Ok(Some((out, dims)))
}

fn convert(image: DynamicImage, ms: u32) -> DecodedFrame {
    let rgba = image.into_rgba8();
    DecodedFrame {
        image: ColorImage::from_rgba_unmultiplied(
            [rgba.width() as usize, rgba.height() as usize],
            rgba.as_raw(),
        ),
        delay: Duration::from_millis(ms.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Delay, Frame, RgbaImage};

    #[test]
    fn stops_requesting_frames_at_preview_limit() {
        let mut decoded = 0;
        let source = (0..300).map(|i| {
            decoded += 1;
            Ok(Frame::from_parts(
                RgbaImage::new(4, 2),
                0,
                0,
                Delay::from_numer_denom_ms(i * 10, 1),
            ))
        });
        let (frames, dims) = gif_frames(source, 2).unwrap().unwrap();
        assert_eq!(decoded, 60);
        assert_eq!(frames.len(), 60);
        assert_eq!(dims, [2, 1]);
        assert_eq!(frames[0].delay, Duration::from_millis(40));
        assert_eq!(frames[59].delay, Duration::from_millis(590));
    }

    #[test]
    fn gif_header_detection_keeps_still_resolution_and_caps_animations() {
        for count in [1, 2] {
            let mut bytes = Vec::new();
            let frames = (0..count).map(|_| Frame::new(RgbaImage::new(800, 8)));
            image::codecs::gif::GifEncoder::new(&mut bytes)
                .encode_frames(frames)
                .unwrap();
            let (out, dims) = decode(&bytes, false, 2048).unwrap();
            assert_eq!(out.len(), count);
            assert_eq!(dims[0], if count == 1 { 800 } else { 720 });
            assert_eq!(out[0].image.size[0], dims[0] as usize);
        }
    }
}
