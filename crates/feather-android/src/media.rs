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
pub(crate) mod embeds;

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
    first: Option<TextureHandle>,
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
            first: None,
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

    pub(crate) fn network(&self) -> Option<(Handle, ApiClient)> {
        self.source
            .as_ref()
            .map(|source| (source.runtime.clone(), source.api.clone()))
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

    /// Keep partial mosaics still. A separate texture lets the same tile animate
    /// elsewhere without modifying the frame displayed in an incomplete group.
    pub(crate) fn mosaic(
        &mut self,
        ui: &Ui,
        mosaic: &fchat_bbcode::mosaic::Mosaic<'_>,
        start: egui::Pos2,
        side: f32,
    ) {
        self.poll(ui.ctx());
        let mut ready = true;
        let mut tiles = Vec::new();
        for (y, row) in mosaic.rows.iter().enumerate() {
            for (x, name) in row.iter().enumerate() {
                let key = eicon_url(name, true);
                let offset = egui::vec2(x as f32, y as f32) * side;
                let tile = Rect::from_min_size(start + offset, egui::Vec2::splat(side));
                ready &= is_valid_flist_name(name) && self.ensure(ui, name, &key, false);
                tiles.push((name, key, tile));
            }
        }
        for (name, key, tile) in tiles {
            if !ui.is_rect_visible(tile) {
                continue;
            }
            if let Some((_, Some(icon))) = self.entries.get_mut(&key) {
                if ready || icon.frames.len() == 1 {
                    icon.paint(ui, tile, 0);
                } else {
                    let first = icon.first.get_or_insert_with(|| {
                        ui.ctx().load_texture(
                            "Mosaic preview",
                            icon.frames[0].0.clone(),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                    egui::Image::new(&*first).paint_at(ui, tile);
                }
            } else if side >= 14. {
                crate::eicons::placeholder(ui, tile, name);
            }
        }
    }

    /// Loads an image at up to `max_side` px preserving aspect ratio for inline images and lightbox.
    /// Returns `Some((texture_id, [w, h]))` once loaded, `None` while loading or on failure.
    pub fn full_image(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        max_side: u32,
    ) -> Option<(egui::TextureId, [usize; 2], bool)> {
        self.load_full(ctx, url, max_side, false)
    }

    pub fn chat_image(
        &mut self,
        ctx: &egui::Context,
        url: &str,
    ) -> Option<(egui::TextureId, [usize; 2], bool)> {
        self.load_full(ctx, url, 1280, true)
    }

    fn load_full(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        max_side: u32,
        external: bool,
    ) -> Option<(egui::TextureId, [usize; 2], bool)> {
        let key = if external {
            format!("chat:{url}")
        } else {
            url.to_owned()
        };
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return None;
        }
        self.poll(ctx);
        if let Some((used, tex, size)) = self.full.get_mut(&key) {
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
        if self.pending.len() >= MAX_FETCHES || !self.pending.insert(key.clone()) {
            return None;
        }
        let api = source.api.clone();
        let tx = source.tx.clone();
        let ctx = ctx.clone();
        let url = url.to_owned();
        source.runtime.spawn(async move {
            let frames = if external {
                embeds::fetch_image(&url).await
            } else {
                fetch(&api, &url, false, max_side).await
            };
            if tx.send((key, true, frames)).is_ok() {
                ctx.request_repaint();
            }
        });
        None
    }

    pub fn paint_url(&mut self, ui: &Ui, url: &str, rect: Rect, round: u8) -> bool {
        if !ui.is_rect_visible(rect) || !(url.starts_with("https://") || url.starts_with("http://"))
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
        if self.ensure(ui, name, &key, portrait.is_some()) {
            if let Some((_, Some(image))) = self.entries.get_mut(&key) {
                image.paint(ui, rect, portrait.unwrap_or(0));
                return true;
            }
        }
        false
    }

    fn ensure(&mut self, ui: &Ui, name: &str, key: &str, portrait: bool) -> bool {
        if let Some((used, image)) = self.entries.get_mut(key) {
            if image.is_some() {
                *used = Instant::now();
                return true;
            }
            if used.elapsed() < Duration::from_secs(60) {
                return false;
            }
        }
        let Some(source) = &self.source else {
            return false;
        };
        if self.pending.len() >= MAX_FETCHES || !self.pending.insert(key.to_owned()) {
            return false;
        }
        let api = source.api.clone();
        let tx = source.tx.clone();
        let ctx = ui.ctx().clone();
        let key = key.to_owned();
        let still = (!portrait).then(|| eicon_url(name, false));
        source.runtime.spawn(async move {
            let mut frames = fetch(&api, &key, !portrait, 128).await;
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
    let response = api
        .http()
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    read_image(response, animated, max_side).await
}

async fn read_image(
    mut response: reqwest::Response,
    animated: bool,
    max_side: u32,
) -> Option<Vec<DecodedFrame>> {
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

pub(crate) fn decode(data: &[u8], max_side: u32) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6144);
    limits.max_image_height = Some(6144);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader
        .decode()
        .ok()?
        .thumbnail(max_side, max_side)
        .into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests;
