//! Asynchronous lightweight preview loader and live compositor for the Eicon Maker.

use super::canvas::process_single_frame;
use super::EiconMakerConfig;
use image::codecs::gif::GifDecoder;
use image::imageops::FilterType;
use image::{AnimationDecoder, ImageReader, RgbaImage};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const MAX_PREVIEW_FRAMES: usize = 36;
const MAX_PREVIEW_SOURCE_DIM: u32 = 420;

#[derive(Debug, Clone)]
pub struct SourceMetadata {
    pub orig_width: u32,
    pub orig_height: u32,
    pub total_frames: usize,
    pub is_gif: bool,
}

pub struct LoadedSource {
    pub path: PathBuf,
    pub meta: SourceMetadata,
    pub frames: Vec<(RgbaImage, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
struct RenderKey {
    path: PathBuf,
    config: EiconMakerConfig,
}

#[derive(Default)]
pub struct PreviewState {
    requested_path: Option<PathBuf>,
    loading: bool,
    loader_rx: Option<mpsc::Receiver<(PathBuf, Result<LoadedSource, String>)>>,
    pub source: Option<LoadedSource>,
    pub load_error: Option<String>,
    render_key: Option<RenderKey>,
    textures: Vec<(egui::TextureHandle, u32)>,
    anim_frame: usize,
    next_frame_at: Option<Instant>,
}

impl PreviewState {
    pub fn request_load(&mut self, ctx: &egui::Context, path: &Path) {
        let path_buf = path.to_path_buf();
        if self.requested_path.as_ref() == Some(&path_buf) {
            return;
        }
        self.requested_path = Some(path_buf.clone());
        self.loading = true;
        self.load_error = None;
        self.source = None;
        self.render_key = None;
        self.textures.clear();
        self.anim_frame = 0;
        self.next_frame_at = None;

        let (tx, rx) = mpsc::channel();
        self.loader_rx = Some(rx);
        let egui_ctx = ctx.clone();

        std::thread::spawn(move || {
            let res = decode_preview_source(&path_buf);
            let _ = tx.send((path_buf, res));
            egui_ctx.request_repaint();
        });
    }

    pub fn clear(&mut self) {
        self.requested_path = None;
        self.loading = false;
        self.loader_rx = None;
        self.source = None;
        self.load_error = None;
        self.render_key = None;
        self.textures.clear();
        self.anim_frame = 0;
        self.next_frame_at = None;
    }

    /// Release GPU textures when the modal closes while keeping path ready to re-render.
    pub fn release_textures(&mut self) {
        self.render_key = None;
        self.textures.clear();
        self.anim_frame = 0;
        self.next_frame_at = None;
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn poll_and_prepare(
        &mut self,
        ctx: &egui::Context,
        config: &EiconMakerConfig,
    ) -> Option<&egui::TextureHandle> {
        if let Some(rx) = &self.loader_rx {
            match rx.try_recv() {
                Ok((path, result)) => {
                    self.loader_rx = None;
                    if self.requested_path.as_ref() == Some(&path) {
                        self.loading = false;
                        match result {
                            Ok(src) => {
                                self.source = Some(src);
                                self.load_error = None;
                            }
                            Err(err) => {
                                self.source = None;
                                self.load_error = Some(err);
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.loader_rx = None;
                    self.loading = false;
                }
            }
        }

        let source = self.source.as_ref()?;
        let mut sanitized = config.clone();
        sanitized.sanitize();
        let desired_key = RenderKey {
            path: source.path.clone(),
            config: sanitized.clone(),
        };

        if self.render_key.as_ref() != Some(&desired_key) {
            self.rebuild_textures(ctx, &sanitized);
            self.render_key = Some(desired_key);
        }

        if self.textures.is_empty() {
            return None;
        }

        if self.textures.len() > 1 {
            let now = Instant::now();
            let current_delay = Duration::from_millis(self.textures[self.anim_frame].1.max(30) as u64);
            match self.next_frame_at {
                None => {
                    self.next_frame_at = Some(now + current_delay);
                    ctx.request_repaint_after(current_delay);
                }
                Some(due) if now >= due => {
                    self.anim_frame = (self.anim_frame + 1) % self.textures.len();
                    let next_delay =
                        Duration::from_millis(self.textures[self.anim_frame].1.max(30) as u64);
                    self.next_frame_at = Some(now + next_delay);
                    ctx.request_repaint_after(next_delay);
                }
                Some(due) => {
                    ctx.request_repaint_after(due.saturating_duration_since(now));
                }
            }
        }

        Some(&self.textures[self.anim_frame].0)
    }

    fn rebuild_textures(&mut self, ctx: &egui::Context, config: &EiconMakerConfig) {
        self.textures.clear();
        self.anim_frame = 0;
        self.next_frame_at = None;

        let Some(source) = &self.source else {
            return;
        };

        let border_rgb = config.resolved_border_rgb().ok().flatten();
        let overlay_rgb = config.resolved_overlay_rgb().ok().flatten();
        // If Circle is selected on a non-square grid, preview Square shape cleanly while UI shows warning.
        let mut preview_cfg = config.clone();
        if preview_cfg.frame_shape == super::FrameShape::Circle && !preview_cfg.grid.is_square() {
            preview_cfg.frame_shape = super::FrameShape::Square;
        }

        for (idx, (raw, delay_ms)) in source.frames.iter().enumerate() {
            if let Ok(processed) = process_single_frame(raw, &preview_cfg, border_rgb, overlay_rgb) {
                let color_img = egui::ColorImage::from_rgba_unmultiplied(
                    [processed.width() as usize, processed.height() as usize],
                    processed.as_raw(),
                );
                let handle = ctx.load_texture(
                    format!("eicon_maker_preview_{idx}"),
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                self.textures.push((handle, *delay_ms));
            }
        }
    }
}

fn decode_preview_source(path: &Path) -> Result<LoadedSource, String> {
    if !path.exists() {
        return Err("File not found.".to_string());
    }
    if super::InputMode::detect_from_path(path) == Some(super::InputMode::Gif) {
        let file = File::open(path).map_err(|e| format!("Could not open GIF: {e}"))?;
        let decoder = GifDecoder::new(BufReader::new(file))
            .map_err(|e| format!("Could not decode GIF: {e}"))?;
        let all_frames = decoder
            .into_frames()
            .collect_frames()
            .map_err(|e| format!("Could not read GIF frames: {e}"))?;
        if all_frames.is_empty() {
            return Err("GIF contains no frames.".to_string());
        }
        let (orig_w, orig_h) = all_frames[0].buffer().dimensions();
        let total_frames = all_frames.len();
        let step = (total_frames / MAX_PREVIEW_FRAMES).max(1);
        let mut frames = Vec::with_capacity(total_frames.min(MAX_PREVIEW_FRAMES));
        let mut i = 0;
        while i < total_frames && frames.len() < MAX_PREVIEW_FRAMES {
            let end = (i + step).min(total_frames);
            let mut sum_ms = 0u32;
            for f in &all_frames[i..end] {
                let (num, den) = f.delay().numer_denom_ms();
                let ms = num.checked_div(den).unwrap_or(40);
                sum_ms = sum_ms.saturating_add(if ms == 0 { 40 } else { ms });
            }
            let buf = scale_for_preview(all_frames[i].buffer());
            frames.push((buf, sum_ms.max(30)));
            i += step;
        }
        Ok(LoadedSource {
            path: path.to_path_buf(),
            meta: SourceMetadata {
                orig_width: orig_w,
                orig_height: orig_h,
                total_frames,
                is_gif: true,
            },
            frames,
        })
    } else {
        let img = ImageReader::open(path)
            .map_err(|e| format!("Could not open image: {e}"))?
            .with_guessed_format()
            .map_err(|e| format!("Could not recognize image format: {e}"))?
            .decode()
            .map_err(|e| format!("Could not decode image: {e}"))?
            .into_rgba8();
        let (orig_w, orig_h) = img.dimensions();
        let scaled = scale_for_preview(&img);
        Ok(LoadedSource {
            path: path.to_path_buf(),
            meta: SourceMetadata {
                orig_width: orig_w,
                orig_height: orig_h,
                total_frames: 1,
                is_gif: false,
            },
            frames: vec![(scaled, 100)],
        })
    }
}

fn scale_for_preview(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w <= MAX_PREVIEW_SOURCE_DIM && h <= MAX_PREVIEW_SOURCE_DIM {
        return img.clone();
    }
    let scale = (MAX_PREVIEW_SOURCE_DIM as f32 / w.max(h) as f32).min(1.0);
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    image::imageops::resize(img, nw, nh, FilterType::Triangle)
}
