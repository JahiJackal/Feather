//! Alpha-outline extraction and per-texture cache for tight silhouette nesting
//! in the Measurement Visualiser.
//!
//! For each uploaded Visualiser texture we extract a compact 128-slice horizontal
//! opaque span `(min_u, max_u)` along its vertical axis (`v ∈ [0, 1]`, top/tip to
//! bottom/base). Each profile is ~1 KB and is freed whenever the Visualiser closes.

use egui::{ColorImage, TextureId};
use std::collections::HashMap;

/// Number of vertical slices sampled along an upright texture's length (`v ∈ [0, 1]`).
pub const OUTLINE_BINS: usize = 128;

/// Alpha threshold above which a pixel is considered solid/opaque for nesting.
const ALPHA_THRESHOLD: u8 = 24;

const OUTLINE_CACHE_ID: &str = "feather_visualiser_outline_cache_v1";

/// Compact opaque envelope of a texture along both its vertical axis (`v ∈ [0, 1]`, for upright
/// sources) and its horizontal axis (`u ∈ [0, 1]`, for side-view horizontal sources).
#[derive(Debug, Clone, Copy)]
pub struct OutlineProfile {
    /// Leftmost opaque `u ∈ [0, 1]` in each vertical slice (`1.0` if slice is empty).
    pub min_u: [f32; OUTLINE_BINS],
    /// Rightmost opaque `u ∈ [0, 1]` in each vertical slice (`0.0` if slice is empty).
    pub max_u: [f32; OUTLINE_BINS],
    /// Topmost opaque `v ∈ [0, 1]` in each horizontal slice (`1.0` if slice is empty).
    pub min_v: [f32; OUTLINE_BINS],
    /// Bottommost opaque `v ∈ [0, 1]` in each horizontal slice (`0.0` if slice is empty).
    pub max_v: [f32; OUTLINE_BINS],
}

impl OutlineProfile {
    /// Fallback full-rectangle profile when a texture has no extracted alpha outline.
    pub fn full() -> Self {
        Self {
            min_u: [0.0; OUTLINE_BINS],
            max_u: [1.0; OUTLINE_BINS],
            min_v: [0.0; OUTLINE_BINS],
            max_v: [1.0; OUTLINE_BINS],
        }
    }

    /// Scan a decoded `ColorImage` and compute its opaque envelopes along both axes.
    pub fn from_color_image(img: &ColorImage) -> Self {
        let w = img.size[0];
        let h = img.size[1];
        if w == 0 || h == 0 || img.pixels.len() < w * h {
            return Self::full();
        }

        let mut min_u = [1.0_f32; OUTLINE_BINS];
        let mut max_u = [0.0_f32; OUTLINE_BINS];
        let mut min_v = [1.0_f32; OUTLINE_BINS];
        let mut max_v = [0.0_f32; OUTLINE_BINS];
        let wf = w as f32;
        let hf = h as f32;
        let mut any_opaque = false;

        for bin in 0..OUTLINE_BINS {
            let y_start = (bin * h) / OUTLINE_BINS;
            let y_end = (((bin + 1) * h) / OUTLINE_BINS).max(y_start + 1).min(h);
            let mut left_x = w;
            let mut right_x = 0usize;
            for y in y_start..y_end {
                let row = &img.pixels[y * w..(y + 1) * w];
                for (x, px) in row.iter().enumerate() {
                    if px.a() > ALPHA_THRESHOLD {
                        if x < left_x {
                            left_x = x;
                        }
                        if x + 1 > right_x {
                            right_x = x + 1;
                        }
                    }
                }
            }
            if left_x < right_x {
                min_u[bin] = (left_x as f32) / wf;
                max_u[bin] = (right_x as f32) / wf;
                any_opaque = true;
            }
        }

        for bin in 0..OUTLINE_BINS {
            let x_start = (bin * w) / OUTLINE_BINS;
            let x_end = (((bin + 1) * w) / OUTLINE_BINS).max(x_start + 1).min(w);
            let mut top_y = h;
            let mut bot_y = 0usize;
            for y in 0..h {
                let row = &img.pixels[y * w..(y + 1) * w];
                for px in &row[x_start..x_end] {
                    if px.a() > ALPHA_THRESHOLD {
                        if y < top_y {
                            top_y = y;
                        }
                        if y + 1 > bot_y {
                            bot_y = y + 1;
                        }
                        break;
                    }
                }
            }
            if top_y < bot_y {
                min_v[bin] = (top_y as f32) / hf;
                max_v[bin] = (bot_y as f32) / hf;
            }
        }

        if !any_opaque {
            return Self::full();
        }
        Self {
            min_u,
            max_u,
            min_v,
            max_v,
        }
    }

    /// Sample the opaque `[min_v, max_v]` span in `[0, 1]` for a horizontal-source image
    /// along its length axis `u ∈ [u0, u1]` (base at `u = 0`, tip at `u = 1`).
    pub fn sample_horizontal_source_range(&self, u0: f32, u1: f32) -> Option<(f32, f32)> {
        let lo = u0.min(u1).clamp(0.0, 1.0);
        let hi = u0.max(u1).clamp(0.0, 1.0);
        let b0 = ((lo * (OUTLINE_BINS as f32)).floor() as usize).min(OUTLINE_BINS - 1);
        let b1 = ((hi * (OUTLINE_BINS as f32)).floor() as usize).min(OUTLINE_BINS - 1);

        let mut v_min = 1.0_f32;
        let mut v_max = 0.0_f32;
        for b in b0..=b1 {
            if self.min_v[b] < self.max_v[b] {
                v_min = v_min.min(self.min_v[b]);
                v_max = v_max.max(self.max_v[b]);
            }
        }
        if v_min >= v_max {
            None
        } else {
            Some((v_min, v_max))
        }
    }

    /// Sample the opaque vertical span `(rel_top, rel_bot)` in `[0, 1]` for a horizontal
    /// slice covering texture `v ∈ [v0, v1]` when rotated 90° clockwise (`from_right == false`)
    /// or 90° counter-clockwise (`from_right == true`).
    ///
    /// Returns `None` if all bins in `[v0, v1]` are fully transparent.
    pub fn sample_rotated_range(&self, v0: f32, v1: f32, from_right: bool) -> Option<(f32, f32)> {
        let lo = v0.min(v1).clamp(0.0, 1.0);
        let hi = v0.max(v1).clamp(0.0, 1.0);
        let b0 = ((lo * (OUTLINE_BINS as f32)).floor() as usize).min(OUTLINE_BINS - 1);
        let b1 = ((hi * (OUTLINE_BINS as f32)).floor() as usize).min(OUTLINE_BINS - 1);

        let mut u_min = 1.0_f32;
        let mut u_max = 0.0_f32;
        for b in b0..=b1 {
            if self.min_u[b] < self.max_u[b] {
                u_min = u_min.min(self.min_u[b]);
                u_max = u_max.max(self.max_u[b]);
            }
        }
        if u_min >= u_max {
            return None;
        }
        if from_right {
            Some((1.0 - u_max, 1.0 - u_min))
        } else {
            Some((u_min, u_max))
        }
    }
}

/// Record a precomputed `OutlineProfile` for `tex_id` in egui's temp cache.
pub fn record_outline_profile(ctx: &egui::Context, tex_id: TextureId, profile: OutlineProfile) {
    let cache_id = egui::Id::new(OUTLINE_CACHE_ID);
    ctx.data_mut(|d| {
        let map = d.get_temp_mut_or_default::<HashMap<TextureId, OutlineProfile>>(cache_id);
        map.insert(tex_id, profile);
    });
}

/// Look up the cached `OutlineProfile` for `tex_id`, if available.
pub fn get_texture_outline(ctx: &egui::Context, tex_id: TextureId) -> Option<OutlineProfile> {
    let cache_id = egui::Id::new(OUTLINE_CACHE_ID);
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<HashMap<TextureId, OutlineProfile>>(cache_id)
            .get(&tex_id)
            .copied()
    })
}

/// Release all cached outline profiles (called when the Visualiser & Settings→Visualiser close).
pub fn clear_outline_cache(ctx: &egui::Context) {
    let cache_id = egui::Id::new(OUTLINE_CACHE_ID);
    ctx.data_mut(|d| {
        d.remove::<HashMap<TextureId, OutlineProfile>>(cache_id);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn extracts_tapered_opaque_envelope_and_maps_both_rotations() {
        // 100w x 128h image: narrow tip on top half (x in 40..60), wide base on bottom half (x in 10..90).
        let w = 100;
        let h = 128;
        let mut pixels = vec![Color32::TRANSPARENT; w * h];
        for y in 0..h {
            let (x0, x1) = if y < 64 { (40, 60) } else { (10, 90) };
            for x in x0..x1 {
                pixels[y * w + x] = Color32::BLACK;
            }
        }
        let img = ColorImage {
            size: [w, h],
            pixels,
        };
        let profile = OutlineProfile::from_color_image(&img);

        let tip_ltr = profile.sample_rotated_range(0.1, 0.2, false).unwrap();
        let base_ltr = profile.sample_rotated_range(0.8, 0.9, false).unwrap();
        assert!((tip_ltr.0 - 0.40).abs() < 0.02 && (tip_ltr.1 - 0.60).abs() < 0.02);
        assert!((base_ltr.0 - 0.10).abs() < 0.02 && (base_ltr.1 - 0.90).abs() < 0.02);

        // Asymmetric test for right-to-left flip: opaque only on left side u in [0.1, 0.3]
        let mut asym = vec![Color32::TRANSPARENT; w * h];
        for y in 0..h {
            for x in 10..30 {
                asym[y * w + x] = Color32::BLACK;
            }
        }
        let asym_profile = OutlineProfile::from_color_image(&ColorImage {
            size: [w, h],
            pixels: asym,
        });
        let ltr = asym_profile.sample_rotated_range(0.4, 0.5, false).unwrap();
        let rtl = asym_profile.sample_rotated_range(0.4, 0.5, true).unwrap();
        assert!((ltr.0 - 0.10).abs() < 0.02 && (ltr.1 - 0.30).abs() < 0.02);
        assert!((rtl.0 - 0.70).abs() < 0.02 && (rtl.1 - 0.90).abs() < 0.02);
    }
}
