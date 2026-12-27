//! Screen-resolution detail for the modal stage. Only the visible part of an
//! enlarged figure needs pixels. Keep layout, picking and outlines on previews.
use super::model::Projection;
use crate::svg_silhouettes::Vector;
use egui::{ColorImage, Context, Id, TextureHandle, TextureId, TextureOptions, Vec2};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
};

pub(super) const TILE: usize = 512;
const CACHE_BYTES: usize = 48 * 1024 * 1024;
const CACHE_ID: &str = "visualiser_detail";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Region {
    pub full: [usize; 2],
    pub origin: [usize; 2],
    pub size: [usize; 2],
}

impl Region {
    pub fn whole(size: [usize; 2]) -> Self {
        Self {
            full: size,
            origin: [0, 0],
            size,
        }
    }

    // One texel on each internal edge for bilinear filtering across tiles.
    pub(super) fn padded(full: [usize; 2], start: [usize; 2], end: [usize; 2]) -> Self {
        let origin = start.map(|v| v.saturating_sub(1));
        let size = std::array::from_fn(|i| (end[i] + 1).min(full[i]) - origin[i]);
        Self { full, origin, size }
    }

    /// Local coordinates in the model rasterizer's 2x2 supersample buffer.
    pub fn screen(self, u: f32, v: f32) -> Vec2 {
        Vec2::new(
            u * self.full[0] as f32 - self.origin[0] as f32,
            v * self.full[1] as f32 - self.origin[1] as f32,
        ) * 2.
    }
}

#[derive(Clone)]
pub(super) enum Source {
    Svg(Arc<Vector>),
    Model(Projection),
}

impl Source {
    fn render(&self, region: Region) -> ColorImage {
        match self {
            Self::Svg(svg) => svg.render(region),
            Self::Model(model) => model.render(region),
        }
    }
}

// The preview ID identifies the exact pose, alignment, material and tones.
type Key = (TextureId, Region);
type Job = (Key, Source);

#[derive(Default)]
struct Worker {
    running: bool,
    pending: VecDeque<Job>,
    active: Option<Key>,
    ready: Vec<(Key, ColorImage)>,
}

#[derive(Default)]
struct Cache {
    worker: Arc<Mutex<Worker>>,
    textures: HashMap<Key, (TextureHandle, u64)>,
    frame: u64,
    capture: bool,
    requests: VecDeque<Job>,
}

type Shared = Arc<Mutex<Cache>>;

pub(crate) fn clear(ctx: &Context) {
    if let Some(cache) = ctx.data_mut(|d| d.remove_temp::<Shared>(Id::new(CACHE_ID))) {
        cache.lock().unwrap().worker.lock().unwrap().pending.clear();
    }
}

/// Each new view replaces queued work. The worker finishes at most one stale
/// tile, and never holds a cache lock while rasterizing or calling egui.
pub(crate) fn begin(ctx: &Context, capture: bool) {
    let shared = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Shared>(Id::new(CACHE_ID))
            .clone()
    });
    let mut cache = shared.lock().unwrap();
    cache.requests.clear();
    cache.capture = capture;
    cache.frame += 1;
    let ready = {
        let mut worker = cache.worker.lock().unwrap();
        worker.pending.clear();
        std::mem::take(&mut worker.ready)
    };
    for (key, pixels) in ready {
        let handle = ctx.load_texture("visualiser detail", pixels, TextureOptions::LINEAR);
        cache.textures.insert(key, (handle, 0));
    }
}

pub(super) fn lookup(
    ctx: &Context,
    base: TextureId,
    region: Region,
    source: &Source,
) -> Option<TextureHandle> {
    let shared = ctx.data(|d| d.get_temp::<Shared>(Id::new(CACHE_ID)))?;
    let mut cache = shared.lock().unwrap();
    let key = (base, region);
    let frame = cache.frame;
    if let Some((handle, used)) = cache.textures.get_mut(&key) {
        *used = frame;
        return Some(handle.clone());
    }
    if cache.capture {
        // Both mattes of a transparent capture must use the same resolution.
        let pixels = source.render(region);
        let handle = ctx.load_texture("visualiser capture", pixels, TextureOptions::LINEAR);
        cache.textures.insert(key, (handle.clone(), frame));
        return Some(handle);
    }
    if !cache.requests.iter().any(|(k, _)| *k == key) {
        cache.requests.push_back((key, source.clone()));
    }
    None
}

pub(crate) fn finish(ctx: &Context) {
    let Some(shared) = ctx.data(|d| d.get_temp::<Shared>(Id::new(CACHE_ID))) else {
        return;
    };
    let mut cache = shared.lock().unwrap();
    // Keep at most the current viewport plus whatever fits in the LRU budget.
    let mut bytes: usize = cache.textures.values().map(|(t, _)| t.byte_size()).sum();
    let frame = cache.frame;
    while bytes > CACHE_BYTES {
        let Some(key) = cache
            .textures
            .iter()
            .filter(|(_, (_, used))| *used < frame)
            .min_by_key(|(_, (_, used))| *used)
            .map(|(key, _)| *key)
        else {
            break;
        };
        bytes -= cache.textures.remove(&key).unwrap().0.byte_size();
    }
    let worker = cache.worker.clone();
    {
        let mut w = worker.lock().unwrap();
        w.pending = cache
            .requests
            .drain(..)
            .filter(|(k, _)| w.active != Some(*k) && !w.ready.iter().any(|(done, _)| done == k))
            .collect();
        if w.running || w.pending.is_empty() {
            return;
        }
        w.running = true;
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || loop {
        let (key, source) = {
            let mut w = worker.lock().unwrap();
            // Limit completed images awaiting the next UI frame.
            if w.ready.len() >= 4 || w.pending.is_empty() {
                w.running = false;
                return;
            }
            let job = w.pending.pop_front().unwrap();
            w.active = Some(job.0);
            job
        };
        let image = source.render(key.1);
        {
            let mut w = worker.lock().unwrap();
            w.ready.push((key, image));
            w.active = None;
        }
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::super::artwork::Artwork;
    use super::*;
    use crate::svg_silhouettes::{get_or_rasterize_silhouette, require};
    use egui::{Color32, Pos2, Rect};

    #[test]
    fn deep_zoom_only_renders_visible_tiles_and_reuses_them_for_capture() {
        let ctx = Context::default();
        let svg = get_or_rasterize_silhouette(&ctx, require("human_male"));
        let art = Artwork::Silhouette(svg);
        let stage = Rect::from_min_size(Pos2::ZERO, Vec2::new(300., 300.));
        let figure = Rect::from_min_size(Pos2::new(-2000., -8000.), Vec2::new(4096., 16384.));
        let paint = |capture| {
            let _ = ctx.run(Default::default(), |ctx| {
                begin(ctx, capture);
                let painter = ctx
                    .layer_painter(egui::LayerId::background())
                    .with_clip_rect(stage);
                art.paint(&painter, figure, None, false, Color32::WHITE);
                finish(ctx);
            });
        };
        paint(false);
        let cache = ctx
            .data(|d| d.get_temp::<Shared>(Id::new(CACHE_ID)))
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while cache.lock().unwrap().textures.len() < 4 {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
            paint(false);
        }
        let ids = || {
            let cache = cache.lock().unwrap();
            assert_eq!(cache.textures.len(), 4);
            cache
                .textures
                .iter()
                .map(|((_, region), (tex, _))| {
                    assert_eq!(region.full, [4096, 16384]);
                    assert_eq!(tex.size(), [TILE + 2, TILE + 2]);
                    (*region, tex.id())
                })
                .collect::<HashMap<_, _>>()
        };
        let initial = ids();
        paint(true);
        assert_eq!(ids(), initial);
        clear(&ctx);
        assert!(ctx
            .data(|d| d.get_temp::<Shared>(Id::new(CACHE_ID)))
            .is_none());
    }
}
