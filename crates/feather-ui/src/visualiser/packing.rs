//! Pixel-accurate 4px Euclidean contour skyline packers for the Measurement Visualiser.
//!
//! Used across all stage modes:
//! - Horizontal (`OppositeSides` and `LeftToRight`): packs items top-to-bottom along a
//!   256-column skyline so each item's opaque alpha contour sits 4px from the shapes above it.
//! - Vertical (`Vertical`): packs upright items left-to-right along a 256-row skyline so
//!   adjacent silhouettes nest tightly within 4px of each other's opaque contours.

use super::horizontal::{HorizontalSlot, HorizontalStageLayout};
use super::outline::OutlineProfile;
use super::stage::{ComputedSlot, StageLayout};

/// Target pixel-to-pixel Euclidean clearance between nested opaque silhouettes.
pub const CONTOUR_CLEARANCE_PX: f32 = 4.0;
const SKYLINE_BUCKETS: usize = 256;

fn pack_horizontal_pass(
    item_specs: &[(f64, f32, bool)],
    outlines: &[OutlineProfile],
    px_per_cm: f64,
    plot_w: f32,
    opposite_sides: bool,
    clearance_px: f32,
) -> (Vec<(f32, f32, f32, bool)>, f32, f32) {
    let col_w = (plot_w / (SKYLINE_BUCKETS as f32)).max(0.25);
    let radius_cols = (clearance_px / col_w).ceil() as isize;
    let mut horizon_y = [f32::NEG_INFINITY; SKYLINE_BUCKETS];
    let mut placed: Vec<(f32, f32, f32, bool)> = Vec::with_capacity(item_specs.len());
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for (idx, (&(cm, aspect, horizontal_source), outline)) in
        item_specs.iter().zip(outlines.iter()).enumerate()
    {
        let draw_len = ((cm * px_per_cm) as f32).max(2.0);
        let draw_thick = (draw_len * aspect.max(0.05)).max(4.0);
        let from_right = opposite_sides && (idx % 2 == 1);
        let x_min = if from_right {
            (plot_w - draw_len).max(0.0)
        } else {
            0.0
        };
        let x_max = (x_min + draw_len).min(plot_w);
        let c_start = ((x_min / col_w).floor() as usize).min(SKYLINE_BUCKETS - 1);
        let c_end = ((x_max / col_w).ceil() as usize)
            .min(SKYLINE_BUCKETS)
            .max(c_start + 1);

        let mut spans: Vec<(usize, f32, f32)> = Vec::with_capacity(c_end - c_start);
        for c in c_start..c_end {
            let xa = (c as f32 * col_w).max(x_min);
            let xb = (((c + 1) as f32) * col_w).min(x_max);
            if xb <= xa {
                continue;
            }
            let sampled = if horizontal_source {
                let (u0, u1) = if from_right {
                    (1.0 - (xb - x_min) / draw_len, 1.0 - (xa - x_min) / draw_len)
                } else {
                    ((xa - x_min) / draw_len, (xb - x_min) / draw_len)
                };
                outline.sample_horizontal_source_range(u0, u1)
            } else {
                let (v0, v1) = if from_right {
                    ((xa - x_min) / draw_len, (xb - x_min) / draw_len)
                } else {
                    (1.0 - (xb - x_min) / draw_len, 1.0 - (xa - x_min) / draw_len)
                };
                outline.sample_rotated_range(v0, v1, from_right)
            };
            if let Some((rel_top, rel_bot)) = sampled {
                spans.push((c, rel_top, rel_bot));
            }
        }

        let top_y = if idx == 0 {
            0.0
        } else {
            let mut req_top = f32::NEG_INFINITY;
            for &(c, rel_top, _) in &spans {
                for dc in -radius_cols..=radius_cols {
                    let c2 = c as isize + dc;
                    if c2 < 0 || c2 >= SKYLINE_BUCKETS as isize {
                        continue;
                    }
                    let h = horizon_y[c2 as usize];
                    if !h.is_finite() {
                        continue;
                    }
                    let dist_cols = dc.unsigned_abs();
                    let dx = if dist_cols == 0 {
                        0.0
                    } else {
                        ((dist_cols - 1) as f32) * col_w
                    };
                    if dx < clearance_px {
                        let dy = (clearance_px * clearance_px - dx * dx).sqrt();
                        req_top = req_top.max(h + dy - rel_top * draw_thick);
                    }
                }
            }
            if req_top.is_finite() {
                req_top
            } else {
                let (prev_top, _, prev_thick, _) = placed[idx - 1];
                prev_top + prev_thick * 0.25
            }
        };

        if spans.is_empty() {
            min_y = min_y.min(top_y);
            max_y = max_y.max(top_y + draw_thick);
        } else {
            for &(c, rel_top, rel_bot) in &spans {
                horizon_y[c] = horizon_y[c].max(top_y + rel_bot * draw_thick);
                min_y = min_y.min(top_y + rel_top * draw_thick);
                max_y = max_y.max(top_y + rel_bot * draw_thick);
            }
        }
        placed.push((top_y, draw_len, draw_thick, from_right));
    }

    (placed, min_y, max_y)
}

/// Compute pixel-accurate 4px-clearance skyline packing for horizontal modes
/// (`OppositeSides` and `LeftToRight`).
#[cfg(test)]
pub fn compute_horizontal_packed_layout(
    item_specs: &[(f64, f32, bool)],
    outlines: &[OutlineProfile],
    plot_top: f32,
    plot_w: f32,
    plot_h: f32,
    opposite_sides: bool,
) -> HorizontalStageLayout {
    compute_horizontal_packed_layout_with_clearance(
        item_specs,
        outlines,
        plot_top,
        plot_w,
        plot_h,
        opposite_sides,
        CONTOUR_CLEARANCE_PX,
    )
}

/// Compute horizontal skyline packing with an explicit contour clearance (`clearance_px`).
pub fn compute_horizontal_packed_layout_with_clearance(
    item_specs: &[(f64, f32, bool)],
    outlines: &[OutlineProfile],
    plot_top: f32,
    plot_w: f32,
    plot_h: f32,
    opposite_sides: bool,
    clearance_px: f32,
) -> HorizontalStageLayout {
    if item_specs.is_empty() {
        return HorizontalStageLayout {
            px_per_cm: (plot_w as f64) / 30.0,
            scale_max_cm: 30.0,
            slots: Vec::new(),
        };
    }

    let max_cm = item_specs
        .iter()
        .map(|&(cm, _, _)| cm)
        .fold(super::measurements::MIN_CM, f64::max);
    let mut scale_max_cm = max_cm * 1.12;
    let mut px_per_cm = (plot_w as f64) / scale_max_cm;

    let (mut placed, mut min_y, mut max_y) = pack_horizontal_pass(
        item_specs,
        outlines,
        px_per_cm,
        plot_w,
        opposite_sides,
        clearance_px,
    );
    for _ in 0..2 {
        let packed_h = (max_y - min_y).max(1.0);
        if packed_h <= plot_h {
            break;
        }
        let shrink = ((plot_h / packed_h) * 0.96).clamp(0.1, 0.99) as f64;
        px_per_cm *= shrink;
        scale_max_cm = (plot_w as f64) / px_per_cm;
        let res = pack_horizontal_pass(
            item_specs,
            outlines,
            px_per_cm,
            plot_w,
            opposite_sides,
            clearance_px,
        );
        placed = res.0;
        min_y = res.1;
        max_y = res.2;
    }

    let packed_h = (max_y - min_y).max(0.0);
    let y_offset = plot_top + ((plot_h - packed_h).max(0.0) * 0.5) - min_y;
    let slots = placed
        .into_iter()
        .map(|(top_y, draw_len, draw_thick, from_right)| HorizontalSlot {
            cy: top_y + draw_thick * 0.5 + y_offset,
            draw_len,
            draw_thick,
            from_right,
        })
        .collect();

    HorizontalStageLayout {
        px_per_cm,
        scale_max_cm,
        slots,
    }
}

fn pack_vertical_pass(
    item_specs: &[(f64, f32, bool)],
    outlines: &[OutlineProfile],
    px_per_cm: f64,
    plot_h: f32,
    clearance_px: f32,
) -> (Vec<(f32, f32, f32)>, f32, f32) {
    let row_h = (plot_h / (SKYLINE_BUCKETS as f32)).max(0.25);
    let radius_rows = (clearance_px / row_h).ceil() as isize;
    let mut horizon_x = [f32::NEG_INFINITY; SKYLINE_BUCKETS];
    let mut placed: Vec<(f32, f32, f32)> = Vec::with_capacity(item_specs.len());
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;

    for (idx, (&(cm, aspect, horizontal_source), outline)) in
        item_specs.iter().zip(outlines.iter()).enumerate()
    {
        let draw_h = ((cm * px_per_cm) as f32).max(2.0);
        let draw_w = (draw_h * aspect.max(0.05)).max(1.0);
        let r_end = ((draw_h / row_h).ceil() as usize)
            .min(SKYLINE_BUCKETS)
            .max(1);

        let mut spans: Vec<(usize, f32, f32)> = Vec::with_capacity(r_end);
        for r in 0..r_end {
            let ya = r as f32 * row_h;
            let yb = (((r + 1) as f32) * row_h).min(draw_h);
            if yb <= ya {
                continue;
            }
            let sampled = if horizontal_source {
                // Spun -90° CCW: ground (y = 0) -> base (u = 0), top (y = draw_h) -> tip (u = 1).
                outline.sample_horizontal_source_range(ya / draw_h, yb / draw_h)
            } else {
                // Upright: ground (y = 0) -> texture v = 1.0; top (y = draw_h) -> texture v = 0.0.
                outline.sample_rotated_range(1.0 - yb / draw_h, 1.0 - ya / draw_h, false)
            };
            if let Some((min_u, max_u)) = sampled {
                spans.push((r, min_u, max_u));
            }
        }

        let left_x = if idx == 0 {
            0.0
        } else {
            let mut req_left = f32::NEG_INFINITY;
            for &(r, min_u, _) in &spans {
                for dr in -radius_rows..=radius_rows {
                    let r2 = r as isize + dr;
                    if r2 < 0 || r2 >= SKYLINE_BUCKETS as isize {
                        continue;
                    }
                    let h = horizon_x[r2 as usize];
                    if !h.is_finite() {
                        continue;
                    }
                    let dist_rows = dr.unsigned_abs();
                    let dy = if dist_rows == 0 {
                        0.0
                    } else {
                        ((dist_rows - 1) as f32) * row_h
                    };
                    if dy < clearance_px {
                        let dx = (clearance_px * clearance_px - dy * dy).sqrt();
                        req_left = req_left.max(h + dx - min_u * draw_w);
                    }
                }
            }
            if req_left.is_finite() {
                req_left
            } else {
                let (prev_left, prev_w, _) = placed[idx - 1];
                prev_left + prev_w + clearance_px
            }
        };

        if spans.is_empty() {
            min_x = min_x.min(left_x);
            max_x = max_x.max(left_x + draw_w);
        } else {
            for &(r, min_u, max_u) in &spans {
                horizon_x[r] = horizon_x[r].max(left_x + max_u * draw_w);
                min_x = min_x.min(left_x + min_u * draw_w);
                max_x = max_x.max(left_x + max_u * draw_w);
            }
        }
        placed.push((left_x, draw_w, draw_h));
    }

    (placed, min_x, max_x)
}

/// Compute pixel-accurate 4px-clearance skyline packing for upright Vertical mode.
#[cfg(test)]
pub fn compute_vertical_packed_layout(
    item_specs: &[(f64, f32, bool)],
    outlines: &[OutlineProfile],
    plot_left: f32,
    plot_w: f32,
    plot_h: f32,
) -> StageLayout {
    compute_vertical_packed_layout_with_clearance(
        item_specs,
        outlines,
        plot_left,
        plot_w,
        plot_h,
        CONTOUR_CLEARANCE_PX,
    )
}

/// Compute upright Vertical skyline packing with an explicit contour clearance (`clearance_px`).
pub fn compute_vertical_packed_layout_with_clearance(
    item_specs: &[(f64, f32, bool)],
    outlines: &[OutlineProfile],
    plot_left: f32,
    plot_w: f32,
    plot_h: f32,
    clearance_px: f32,
) -> StageLayout {
    if item_specs.is_empty() {
        return StageLayout {
            px_per_cm: (plot_h as f64) / 100.0,
            scale_max_cm: 100.0,
            slots: Vec::new(),
        };
    }

    let max_cm = item_specs
        .iter()
        .map(|&(cm, _, _)| cm)
        .fold(super::measurements::MIN_CM, f64::max);
    let mut scale_max_cm = max_cm * 1.14;
    let mut px_per_cm = (plot_h as f64) / scale_max_cm;

    let (mut placed, mut min_x, mut max_x) =
        pack_vertical_pass(item_specs, outlines, px_per_cm, plot_h, clearance_px);
    for _ in 0..2 {
        let packed_w = (max_x - min_x).max(1.0);
        if packed_w <= plot_w {
            break;
        }
        let shrink = ((plot_w / packed_w) * 0.96).clamp(0.1, 0.99) as f64;
        px_per_cm *= shrink;
        scale_max_cm = (plot_h as f64) / px_per_cm;
        let res = pack_vertical_pass(item_specs, outlines, px_per_cm, plot_h, clearance_px);
        placed = res.0;
        min_x = res.1;
        max_x = res.2;
    }

    let packed_w = (max_x - min_x).max(0.0);
    let x_offset = plot_left + ((plot_w - packed_w).max(0.0) * 0.5) - min_x;
    let slots = placed
        .into_iter()
        .map(|(left_x, draw_w, draw_h)| ComputedSlot {
            cx: left_x + draw_w * 0.5 + x_offset,
            draw_w,
            draw_h,
        })
        .collect();

    StageLayout {
        px_per_cm,
        scale_max_cm,
        slots,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualiser::outline::OUTLINE_BINS;

    #[test]
    fn a_single_object_fits_the_plot_at_both_size_limits() {
        for cm in [
            super::super::measurements::MIN_CM,
            super::super::measurements::MAX_CM,
        ] {
            let specs = [(cm, 0.25, false)];
            let outlines = [tapered_profile()];
            let vertical = compute_vertical_packed_layout(&specs, &outlines, 0., 800., 600.);
            assert!((500.0..600.0).contains(&vertical.slots[0].draw_h));
            let horizontal =
                compute_horizontal_packed_layout(&specs, &outlines, 0., 800., 600., false);
            assert!((700.0..800.0).contains(&horizontal.slots[0].draw_len));
        }
    }

    fn tapered_profile() -> OutlineProfile {
        let mut min_u = [0.0_f32; OUTLINE_BINS];
        let mut max_u = [1.0_f32; OUTLINE_BINS];
        for b in 0..(OUTLINE_BINS / 2) {
            min_u[b] = 0.4;
            max_u[b] = 0.6;
        }
        OutlineProfile {
            min_u,
            max_u,
            min_v: [0.0; OUTLINE_BINS],
            max_v: [1.0; OUTLINE_BINS],
        }
    }

    #[test]
    fn opposite_packed_nests_tapered_silhouettes_closer_than_bboxes_with_4px_gap() {
        let tapered = tapered_profile();
        let specs = vec![(20.0, 0.30, false), (20.0, 0.30, false)];
        let outlines = vec![tapered, tapered];
        let layout = compute_horizontal_packed_layout(&specs, &outlines, 48.0, 900.0, 600.0, true);
        assert_eq!(layout.slots.len(), 2);
        let s0 = layout.slots[0];
        let s1 = layout.slots[1];
        assert!(!s0.from_right && s1.from_right);

        let bbox_gap = (s1.cy - s1.draw_thick * 0.5) - (s0.cy + s0.draw_thick * 0.5);
        assert!(bbox_gap < 0.0, "expected bbox overlap, got {bbox_gap}");
        let opaque_gap =
            (s1.cy - s1.draw_thick * 0.5 + 0.4 * s1.draw_thick) - (s0.cy + s0.draw_thick * 0.5);
        assert!(
            opaque_gap >= CONTOUR_CLEARANCE_PX - 0.5 && opaque_gap <= CONTOUR_CLEARANCE_PX + 2.0,
            "expected ~4px opaque clearance, got {opaque_gap}"
        );
    }

    #[test]
    fn vertical_packed_nests_tall_and_short_tapered_silhouettes_within_4px() {
        // Tall T-shaped silhouette (narrow lower half u in 0.4..0.6, wide upper half u in 0..1)
        // next to a short full-width item: the short item tucks under the overhang!
        let mut min_u = [0.0_f32; OUTLINE_BINS];
        let mut max_u = [1.0_f32; OUTLINE_BINS];
        for b in (OUTLINE_BINS / 2)..OUTLINE_BINS {
            min_u[b] = 0.4;
            max_u[b] = 0.6;
        }
        let overhang = OutlineProfile {
            min_u,
            max_u,
            min_v: [0.0; OUTLINE_BINS],
            max_v: [1.0; OUTLINE_BINS],
        };
        let specs = vec![(200.0, 0.60, false), (60.0, 0.50, false)];
        let outlines = vec![overhang, OutlineProfile::full()];
        let layout = compute_vertical_packed_layout(&specs, &outlines, 100.0, 800.0, 500.0);
        assert_eq!(layout.slots.len(), 2);
        let s0 = layout.slots[0];
        let s1 = layout.slots[1];

        let bbox_gap = (s1.cx - s1.draw_w * 0.5) - (s0.cx + s0.draw_w * 0.5);
        assert!(
            bbox_gap < 0.0,
            "expected short item to tuck under tall overhang, got bbox_gap={bbox_gap}"
        );
        let opaque_gap = (s1.cx - s1.draw_w * 0.5) - (s0.cx - s0.draw_w * 0.5 + 0.6 * s0.draw_w);
        assert!(
            opaque_gap >= CONTOUR_CLEARANCE_PX - 0.5 && opaque_gap <= CONTOUR_CLEARANCE_PX + 2.0,
            "expected ~4px vertical-mode opaque clearance, got {opaque_gap}"
        );
    }
}
