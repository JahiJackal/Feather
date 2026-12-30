//! Fast Median-Cut color quantization with RGB555 lookup table for GIF export.
//!
//! Builds a shared global palette across sampled animation frames with exact control
//! over palette size (`16..=256` colors) and optional reserved transparency index `0`.

use image::RgbaImage;

const LUT_BITS: usize = 5;
const LUT_SIZE: usize = 1 << (LUT_BITS * 3); // 32,768 RGB555 entries
const MAX_SAMPLED_FRAMES: usize = 80;

#[derive(Debug, Clone)]
pub struct Palette {
    /// Flat `[r0, g0, b0, r1, g1, b1, ...]` bytes passed directly to `gif::Encoder`.
    pub rgb: Vec<u8>,
    /// Index reserved for transparent pixels (`Some(0)` when transparency is present).
    pub transparent_index: Option<u8>,
    /// Precomputed RGB555 -> palette index table for O(1) opaque pixel lookup.
    lut: Vec<u8>,
    /// Number of opaque entries starting at `first_opaque_index`.
    entries: Vec<[u8; 3]>,
    first_opaque_index: usize,
}

impl Palette {
    #[cfg(test)]
    pub fn color_count(&self) -> usize {
        self.rgb.len() / 3
    }

    #[inline]
    pub fn lookup_rgb(&self, r: u8, g: u8, b: u8) -> u8 {
        let key = rgb555_key(r, g, b);
        self.lut[key]
    }

    #[inline]
    fn nearest_exact(&self, r: i32, g: i32, b: i32) -> (u8, [i32; 3]) {
        let mut best_idx = self.first_opaque_index;
        let mut best_dist = i32::MAX;
        let mut best_rgb = [0i32; 3];
        for (offset, &[pr, pg, pb]) in self.entries.iter().enumerate() {
            let dr = r - pr as i32;
            let dg = g - pg as i32;
            let db = b - pb as i32;
            // Perceptually weighted squared distance (2R + 4G + 3B).
            let dist = 2 * dr * dr + 4 * dg * dg + 3 * db * db;
            if dist < best_dist {
                best_dist = dist;
                best_idx = self.first_opaque_index + offset;
                best_rgb = [pr as i32, pg as i32, pb as i32];
                if dist == 0 {
                    break;
                }
            }
        }
        (best_idx as u8, best_rgb)
    }
}

#[derive(Clone, Copy)]
struct Bucket {
    count: u64,
    sum_r: u64,
    sum_g: u64,
    sum_b: u64,
    r: u8,
    g: u8,
    b: u8,
}

struct ColorBox {
    start: usize,
    end: usize,
    min_r: u8,
    max_r: u8,
    min_g: u8,
    max_g: u8,
    min_b: u8,
    max_b: u8,
    population: u64,
}

impl ColorBox {
    fn from_slice(buckets: &[Bucket], start: usize, end: usize) -> Self {
        let mut min_r = 255u8;
        let mut max_r = 0u8;
        let mut min_g = 255u8;
        let mut max_g = 0u8;
        let mut min_b = 255u8;
        let mut max_b = 0u8;
        let mut population = 0u64;
        for b in &buckets[start..end] {
            min_r = min_r.min(b.r);
            max_r = max_r.max(b.r);
            min_g = min_g.min(b.g);
            max_g = max_g.max(b.g);
            min_b = min_b.min(b.b);
            max_b = max_b.max(b.b);
            population += b.count;
        }
        Self {
            start,
            end,
            min_r,
            max_r,
            min_g,
            max_g,
            min_b,
            max_b,
            population,
        }
    }

    fn can_split(&self) -> bool {
        self.end - self.start > 1
            && (self.max_r > self.min_r || self.max_g > self.min_g || self.max_b > self.min_b)
    }

    fn split_priority(&self) -> u64 {
        let range = (self.max_r - self.min_r)
            .max(self.max_g - self.min_g)
            .max(self.max_b - self.min_b) as u64;
        range.saturating_mul(self.population)
    }

    fn widest_channel(&self) -> u8 {
        let dr = self.max_r - self.min_r;
        let dg = self.max_g - self.min_g;
        let db = self.max_b - self.min_b;
        if dg >= dr && dg >= db {
            1
        } else if dr >= db {
            0
        } else {
            2
        }
    }
}

#[inline]
fn rgb555_key(r: u8, g: u8, b: u8) -> usize {
    (((r as usize) >> 3) << 10) | (((g as usize) >> 3) << 5) | ((b as usize) >> 3)
}

/// Build a shared global GIF palette using Median-Cut over up to 80 evenly sampled frames.
pub fn build_global_palette(
    frames: &[RgbaImage],
    max_colors: usize,
    has_transparency: bool,
) -> Palette {
    let max_colors = max_colors.clamp(2, 256);
    let target_opaque = if has_transparency {
        (max_colors - 1).max(1)
    } else {
        max_colors
    };

    let mut counts = vec![0u64; LUT_SIZE];
    let mut sum_r = vec![0u64; LUT_SIZE];
    let mut sum_g = vec![0u64; LUT_SIZE];
    let mut sum_b = vec![0u64; LUT_SIZE];

    if !frames.is_empty() {
        let step = (frames.len() / MAX_SAMPLED_FRAMES).max(1);
        for frame in frames.iter().step_by(step).take(MAX_SAMPLED_FRAMES) {
            for px in frame.pixels() {
                if has_transparency && px[3] < 128 {
                    continue;
                }
                let key = rgb555_key(px[0], px[1], px[2]);
                counts[key] += 1;
                sum_r[key] += px[0] as u64;
                sum_g[key] += px[1] as u64;
                sum_b[key] += px[2] as u64;
            }
        }
    }

    let mut buckets: Vec<Bucket> = Vec::new();
    for key in 0..LUT_SIZE {
        let c = counts[key];
        if c > 0 {
            buckets.push(Bucket {
                count: c,
                sum_r: sum_r[key],
                sum_g: sum_g[key],
                sum_b: sum_b[key],
                r: (sum_r[key] / c) as u8,
                g: (sum_g[key] / c) as u8,
                b: (sum_b[key] / c) as u8,
            });
        }
    }

    let entries = if buckets.is_empty() {
        vec![[0u8, 0, 0]]
    } else if buckets.len() <= target_opaque {
        buckets.iter().map(|b| [b.r, b.g, b.b]).collect()
    } else {
        median_cut(&mut buckets, target_opaque)
    };

    let first_opaque_index = usize::from(has_transparency);
    let mut rgb = Vec::with_capacity((entries.len() + first_opaque_index) * 3);
    if has_transparency {
        // Magenta sentinel at index 0, marked transparent in GIF control block.
        rgb.extend_from_slice(&[255, 0, 255]);
    }
    for &[r, g, b] in &entries {
        rgb.extend_from_slice(&[r, g, b]);
    }

    let mut palette = Palette {
        rgb,
        transparent_index: if has_transparency { Some(0) } else { None },
        lut: vec![first_opaque_index as u8; LUT_SIZE],
        entries,
        first_opaque_index,
    };

    // Precompute RGB555 LUT so every pixel lookup during frame encoding is O(1).
    for r5 in 0..32u8 {
        let r = (r5 << 3) | (r5 >> 2);
        for g5 in 0..32u8 {
            let g = (g5 << 3) | (g5 >> 2);
            for b5 in 0..32u8 {
                let b = (b5 << 3) | (b5 >> 2);
                let key = ((r5 as usize) << 10) | ((g5 as usize) << 5) | (b5 as usize);
                let (idx, _) = palette.nearest_exact(r as i32, g as i32, b as i32);
                palette.lut[key] = idx;
            }
        }
    }

    palette
}

fn median_cut(buckets: &mut [Bucket], target_colors: usize) -> Vec<[u8; 3]> {
    let mut boxes = vec![ColorBox::from_slice(buckets, 0, buckets.len())];

    while boxes.len() < target_colors {
        let Some((best_idx, _)) = boxes
            .iter()
            .enumerate()
            .filter(|(_, bx)| bx.can_split())
            .max_by_key(|(_, bx)| bx.split_priority())
        else {
            break;
        };

        let bx = boxes.swap_remove(best_idx);
        let slice = &mut buckets[bx.start..bx.end];
        match bx.widest_channel() {
            0 => slice.sort_unstable_by_key(|b| b.r),
            1 => slice.sort_unstable_by_key(|b| b.g),
            _ => slice.sort_unstable_by_key(|b| b.b),
        }

        let half = bx.population / 2;
        let mut acc = 0u64;
        let mut split_rel = 1usize;
        for (idx, b) in slice.iter().enumerate() {
            acc += b.count;
            if acc >= half {
                split_rel = (idx + 1).clamp(1, slice.len() - 1);
                break;
            }
        }
        let mid = bx.start + split_rel;
        boxes.push(ColorBox::from_slice(buckets, bx.start, mid));
        boxes.push(ColorBox::from_slice(buckets, mid, bx.end));
    }

    boxes
        .into_iter()
        .map(|bx| {
            let (mut c, mut sr, mut sg, mut sb) = (0u64, 0u64, 0u64, 0u64);
            for b in &buckets[bx.start..bx.end] {
                c += b.count;
                sr += b.sum_r;
                sg += b.sum_g;
                sb += b.sum_b;
            }
            if c == 0 {
                [0, 0, 0]
            } else {
                [(sr / c) as u8, (sg / c) as u8, (sb / c) as u8]
            }
        })
        .collect()
}

/// Quantize an RGBA frame to palette indices.
/// Transparent pixels (`alpha < 128`) are mapped to `0` when the palette has transparency.
pub fn map_frame_to_indices(frame: &RgbaImage, palette: &Palette, dither: bool) -> Vec<u8> {
    let w = frame.width() as usize;
    let h = frame.height() as usize;
    let transparent = palette.transparent_index;
    let mut out = vec![0u8; w * h];

    if !dither {
        for (i, px) in frame.pixels().enumerate() {
            if let Some(t_idx) = transparent {
                if px[3] < 128 {
                    out[i] = t_idx;
                    continue;
                }
            }
            out[i] = palette.lookup_rgb(px[0], px[1], px[2]);
        }
        return out;
    }

    // Clamped Floyd-Steinberg error diffusion: keeps gradients smooth while avoiding
    // error runaway or speckling on solid borders/backgrounds.
    let mut err_curr = vec![[0i32; 3]; w + 2];
    let mut err_next = vec![[0i32; 3]; w + 2];
    let raw = frame.as_raw();

    for y in 0..h {
        for slot in &mut err_next {
            *slot = [0, 0, 0];
        }
        for x in 0..w {
            let off = (y * w + x) * 4;
            let a = raw[off + 3];
            if let Some(t_idx) = transparent {
                if a < 128 {
                    out[y * w + x] = t_idx;
                    continue;
                }
            }
            let e = err_curr[x + 1];
            let r = (raw[off] as i32 + (e[0] / 16).clamp(-32, 32)).clamp(0, 255) as u8;
            let g = (raw[off + 1] as i32 + (e[1] / 16).clamp(-32, 32)).clamp(0, 255) as u8;
            let b = (raw[off + 2] as i32 + (e[2] / 16).clamp(-32, 32)).clamp(0, 255) as u8;

            let idx = palette.lookup_rgb(r, g, b);
            out[y * w + x] = idx;

            let p_off = (idx as usize) * 3;
            let dr = r as i32 - palette.rgb[p_off] as i32;
            let dg = g as i32 - palette.rgb[p_off + 1] as i32;
            let db = b as i32 - palette.rgb[p_off + 2] as i32;

            // Skip error diffusion on near-exact matches so flat borders stay clean & LZW-friendly.
            if dr * dr + dg * dg + db * db <= 16 {
                continue;
            }

            let add = |dst: &mut [i32; 3], w_factor: i32| {
                dst[0] += dr * w_factor;
                dst[1] += dg * w_factor;
                dst[2] += db * w_factor;
            };
            add(&mut err_curr[x + 2], 7);
            add(&mut err_next[x], 3);
            add(&mut err_next[x + 1], 5);
            add(&mut err_next[x + 2], 1);
        }
        std::mem::swap(&mut err_curr, &mut err_next);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn palette_respects_color_limit_and_transparency_slot() {
        let mut img = RgbaImage::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                if x < 8 {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                } else {
                    img.put_pixel(x, y, Rgba([(x * 8) as u8, (y * 8) as u8, 128, 255]));
                }
            }
        }

        let pal = build_global_palette(&[img.clone()], 16, true);
        assert_eq!(pal.transparent_index, Some(0));
        assert!(pal.color_count() <= 16);

        let indices = map_frame_to_indices(&img, &pal, true);
        assert_eq!(indices[0], 0, "transparent pixel must map to index 0");
        assert_ne!(indices[16], 0, "opaque pixel must not map to transparent index 0");
    }

    #[test]
    fn opaque_palette_handles_single_solid_color() {
        let img = RgbaImage::from_pixel(16, 16, Rgba([160, 60, 255, 255]));
        let pal = build_global_palette(&[img.clone()], 64, false);
        assert_eq!(pal.transparent_index, None);
        assert_eq!(pal.color_count(), 1);
        let indices = map_frame_to_indices(&img, &pal, false);
        assert!(indices.iter().all(|&i| i == 0));
    }
}
