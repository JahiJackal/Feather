//! Session-scoped F-List portraits and animated eicons. Only visible widgets request images.
use egui::{ColorImage, Rect, TextureHandle, Ui};
use fchat_protocol::{avatar_url, eicon_url, is_valid_flist_name, ApiClient};
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use tokio::runtime::Handle;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 160;
const MAX_FULL_ENTRIES: usize = 8;
const MAX_FETCHES: usize = 4;

// The desktop decoder depends only on egui, image, Tokio and this frame type.
// Keep the same animation limits and delay handling without linking the desktop UI.
#[path = "../../feather-ui/src/media/decode.rs"]
mod decode;

struct DecodedFrame {
    image: ColorImage,
    delay: Duration,
}

const MAX_PIXELS: usize = 6 * 1024 * 1024;
type ResultImage = (String, bool, Option<Vec<DecodedFrame>>);

struct Animation {
    frames: Vec<(Arc<ColorImage>, u64)>,
    duration: u64,
    pixels: usize,
    texture: Option<(usize, TextureHandle)>,
}

impl Animation {
    fn new(images: Vec<DecodedFrame>) -> Self {
        let mut duration = 0;
        let mut pixels = 0;
        let frames = images
            .into_iter()
            .map(|frame| {
                pixels += frame.image.pixels.len();
                duration += frame.delay.as_millis().max(1) as u64;
                (Arc::new(frame.image), duration)
            })
            .collect();
        Self {
            frames,
            duration,
            pixels,
            texture: None,
        }
    }

    fn frame(&self, ms: u64) -> (usize, u64) {
        let t = ms % self.duration;
        let i = self.frames.partition_point(|(_, end)| *end <= t);
        (i, self.frames[i].1 - t)
    }

    fn paint(&mut self, ui: &Ui, rect: Rect, round: u8) {
        let (i, wait) = self.frame(ui.input(|i| (i.time * 1000.) as u64));
        if self.frames.len() > 1 {
            ui.ctx().request_repaint_after(Duration::from_millis(wait));
        }
        let (shown, texture) = self.texture.get_or_insert_with(|| {
            (
                i,
                ui.ctx().load_texture(
                    "F-List",
                    self.frames[i].0.clone(),
                    egui::TextureOptions::LINEAR,
                ),
            )
        });
        if *shown != i {
            texture.set(self.frames[i].0.clone(), egui::TextureOptions::LINEAR);
            *shown = i;
        }
        egui::Image::new(&*texture)
            .corner_radius(round)
            .paint_at(ui, rect);
    }
}

struct Source {
    runtime: Handle,
    api: ApiClient,
    tx: mpsc::Sender<ResultImage>,
    rx: mpsc::Receiver<ResultImage>,
}

#[derive(Default)]
pub struct Media {
    source: Option<Source>,
    pending: HashSet<String>,
    entries: HashMap<String, (Instant, Option<Animation>)>,
    full: HashMap<String, (Instant, Option<TextureHandle>, [usize; 2])>,
    pixels: usize,
}

impl Media {
    pub fn new(runtime: Handle, api: ApiClient) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            source: Some(Source {
                runtime,
                api,
                tx,
                rx,
            }),
            ..Default::default()
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(source) = &self.source else { return };
        while let Ok((key, is_full, frames)) = source.rx.try_recv() {
            self.pending.remove(&key);
            if is_full {
                let (tex, size) = match frames.and_then(|mut f| f.pop()) {
                    Some(frame) => {
                        let size = frame.image.size;
                        let handle = ctx.load_texture(
                            format!("full:{key}"),
                            frame.image,
                            egui::TextureOptions::LINEAR,
                        );
                        (Some(handle), size)
                    }
                    None => (None, [0, 0]),
                };
                while self.full.len() >= MAX_FULL_ENTRIES {
                    let Some(old) = self
                        .full
                        .iter()
                        .min_by_key(|(_, v)| v.0)
                        .map(|(k, _)| k.clone())
                    else {
                        break;
                    };
                    self.full.remove(&old);
                }
                self.full.insert(key, (Instant::now(), tex, size));
                continue;
            }
            let image = frames.map(Animation::new);
            self.pixels += image.as_ref().map_or(0, |a| a.pixels);
            while self.entries.len() >= MAX_ENTRIES || self.pixels > MAX_PIXELS {
                let Some(old) = self
                    .entries
                    .iter()
                    .min_by_key(|(_, v)| v.0)
                    .map(|(k, _)| k.clone())
                else {
                    break;
                };
                if let Some((_, Some(removed))) = self.entries.remove(&old) {
                    self.pixels -= removed.pixels;
                }
            }
            self.entries.insert(key, (Instant::now(), image));
        }
    }

    pub fn paint(&mut self, ui: &Ui, name: &str, rect: Rect, round: u8) -> bool {
        self.request(ui, name, rect, Some(round))
    }

    pub fn eicon(&mut self, ui: &Ui, name: &str, rect: Rect) -> bool {
        self.request(ui, name, rect, None)
    }

    /// Loads an image at up to `max_side` px preserving aspect ratio for inline images and lightbox.
    /// Returns `Some((texture_id, [w, h]))` once loaded, `None` while loading or on failure.
    pub fn full_image(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        max_side: u32,
    ) -> Option<(egui::TextureId, [usize; 2], bool)> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return None;
        }
        self.poll(ctx);
        if let Some((used, tex, size)) = self.full.get_mut(url) {
            if let Some(handle) = tex {
                *used = Instant::now();
                return Some((handle.id(), *size, false));
            }
            if used.elapsed() < Duration::from_secs(60) {
                return Some((egui::TextureId::default(), [0, 0], true));
            }
        }
        let Some(source) = &self.source else {
            return None;
        };
        if self.pending.len() >= MAX_FETCHES || !self.pending.insert(url.to_owned()) {
            return None;
        }
        let api = source.api.clone();
        let tx = source.tx.clone();
        let ctx = ctx.clone();
        let key = url.to_owned();
        source.runtime.spawn(async move {
            let frames = fetch(&api, &key, false, max_side).await;
            if tx.send((key, true, frames)).is_ok() {
                ctx.request_repaint();
            }
        });
        None
    }

    pub fn paint_url(&mut self, ui: &Ui, url: &str, rect: Rect, round: u8) -> bool {
        if !ui.is_rect_visible(rect)
            || !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return false;
        }
        self.poll(ui.ctx());
        if let Some((used, image)) = self.entries.get_mut(url) {
            if let Some(image) = image {
                *used = Instant::now();
                image.paint(ui, rect, round);
                return true;
            }
            if used.elapsed() < Duration::from_secs(60) {
                return false;
            }
        }
        let Some(source) = &self.source else {
            return false;
        };
        if self.pending.len() >= MAX_FETCHES || !self.pending.insert(url.to_owned()) {
            return false;
        }
        let api = source.api.clone();
        let tx = source.tx.clone();
        let ctx = ui.ctx().clone();
        let key = url.to_owned();
        source.runtime.spawn(async move {
            let frames = fetch(&api, &key, false, 256).await;
            if tx.send((key, false, frames)).is_ok() {
                ctx.request_repaint();
            }
        });
        false
    }

    fn request(&mut self, ui: &Ui, name: &str, rect: Rect, portrait: Option<u8>) -> bool {
        if !ui.is_rect_visible(rect) || !is_valid_flist_name(name) {
            return false;
        }
        self.poll(ui.ctx());
        let key = if portrait.is_some() {
            avatar_url(name)
        } else {
            eicon_url(name, true)
        };
        if let Some((used, image)) = self.entries.get_mut(&key) {
            if let Some(image) = image {
                *used = Instant::now();
                image.paint(ui, rect, portrait.unwrap_or(0));
                return true;
            }
            if used.elapsed() < Duration::from_secs(60) {
                return false;
            }
        }
        let Some(source) = &self.source else {
            return false;
        };
        if self.pending.len() >= MAX_FETCHES || !self.pending.insert(key.clone()) {
            return false;
        }
        let api = source.api.clone();
        let tx = source.tx.clone();
        let ctx = ui.ctx().clone();
        let still = portrait.is_none().then(|| eicon_url(name, false));
        source.runtime.spawn(async move {
            let mut frames = fetch(&api, &key, portrait.is_none(), 128).await;
            if let (None, Some(url)) = (&frames, still) {
                frames = fetch(&api, &url, false, 128).await;
            }
            if tx.send((key, false, frames)).is_ok() {
                ctx.request_repaint();
            }
        });
        false
    }
}

async fn fetch(
    api: &ApiClient,
    url: &str,
    animated: bool,
    max_side: u32,
) -> Option<Vec<DecodedFrame>> {
    let mut response = api
        .http()
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    if response.content_length().unwrap_or_default() > MAX_BYTES as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX_BYTES - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    if animated && bytes.starts_with(b"GIF") {
        return animation(bytes).await;
    }
    let image = tokio::task::spawn_blocking(move || decode(&bytes, max_side))
        .await
        .ok()??;
    Some(vec![DecodedFrame {
        image,
        delay: Duration::from_millis(100),
    }])
}

async fn animation(bytes: Vec<u8>) -> Option<Vec<DecodedFrame>> {
    // Limit the GIF canvas before the desktop decoder allocates composited frames.
    let (w, h) = image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Gif)
        .into_dimensions()
        .ok()?;
    if w > 256 || h > 256 || w == 0 || h == 0 {
        return None;
    }
    let (frames, _) = decode::decode_image_bytes(bytes, true, 80).await.ok()?;
    (!frames.is_empty()).then_some(frames)
}

fn decode(data: &[u8], max_side: u32) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().ok()?.thumbnail(max_side, max_side).into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resizes_valid_images_and_rejects_non_images() {
        assert_eq!(
            decode(include_bytes!("../../../assets/icon.png"), 128)
                .unwrap()
                .size,
            [128, 128]
        );
        assert!(decode(b"<html>unavailable</html>", 128).is_none());
    }

    #[test]
    fn animated_eicons_follow_frame_delays_and_reject_oversized_canvases() {
        let mut bytes = Vec::new();
        let frames = [60, 130].into_iter().map(|ms| {
            image::Frame::from_parts(
                image::RgbaImage::from_pixel(32, 32, image::Rgba([ms as u8, 0, 0, 255])),
                0,
                0,
                image::Delay::from_numer_denom_ms(ms, 1),
            )
        });
        image::codecs::gif::GifEncoder::new(&mut bytes)
            .encode_frames(frames)
            .unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let icon = Animation::new(rt.block_on(animation(bytes.clone())).unwrap());
        assert_eq!(icon.pixels, 2048);
        assert_eq!(icon.frame(59), (0, 1));
        assert_eq!(icon.frame(60), (1, 130));
        assert_eq!(icon.frame(190), (0, 60));
        bytes[6..8].copy_from_slice(&5000u16.to_le_bytes());
        assert!(rt.block_on(animation(bytes)).is_none());
    }

    #[test]
    fn inline_images_follow_wrapped_glyphs_and_skip_hidden_spoilers() {
        let mut media = Media::default();
        let frame = || DecodedFrame {
            image: ColorImage::new([4, 4], egui::Color32::RED),
            delay: Duration::from_millis(50),
        };
        for key in ["one", "two", "hidden"] {
            media.entries.insert(
                eicon_url(key, true),
                (Instant::now(), Some(Animation::new(vec![frame()]))),
            );
        }
        let mut msg=crate::chat::Message::new("A",
            "🐦 [eicon]one[/eicon][eicon]two[/eicon]\n[eicon]one[/eicon][spoiler][eicon]hidden[/eicon][/spoiler]");
        let ctx = egui::Context::default();
        crate::rich::install_fonts(&ctx);
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_max_width(180.);
                msg.show(ui, Some((&mut media, "A")));
            });
        });
        let tiles: Vec<_> = output
            .shapes
            .into_iter()
            .filter(|s| s.shape.texture_id() != egui::TextureId::default())
            .map(|s| s.shape.visual_bounding_rect())
            .collect();
        assert_eq!(tiles.len(), 3);
        assert!(tiles[2].top() >= tiles[0].bottom());
        assert!(media.entries[&eicon_url("hidden", true)]
            .1
            .as_ref()
            .unwrap()
            .texture
            .is_none());
    }
}
