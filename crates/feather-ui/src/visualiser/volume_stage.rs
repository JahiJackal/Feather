//! Unified real-world-scale white comparison stage renderer for `VisualizeMode::Volume`.
//!
//! Stacks each entry's containers into a neat bottom-up pyramid standing on the shared
//! ground line at true physical scale (`Cup → 1L Bottle → Milk Jug → Standard Barrel
//! → Olympic Pool → Ocean`), with fractional fill levels at the apex and a Metric/Imperial ruler.

use super::cards::{
    measure_stage_card, paint_stage_card, place_card_avoiding_overlaps, StageObstacle,
};
use super::stage::{format_short_imperial, format_short_metric, nice_grid_step_cm};
use super::ui_options::{StageColors, StageUiOptions};
use super::volume::{
    format_container_summary, format_count, format_short_volume_imperial,
    format_short_volume_metric, select_volume_unit, VolumeAmount, VolumeStageEntry, VolumeUnit,
};
use crate::fonts::bold_font_family;
use crate::svg_silhouettes::get_or_rasterize_silhouette;
use egui::{Color32, Pos2, Rect, Stroke, Vec2};

const ICON_GAP_X_PX: f32 = 4.0;
const ICON_GAP_Y_PX: f32 = 2.0;
const GROUP_GAP_PX: f32 = 36.0;
/// Maximum individual containers drawn in a single pyramid (6-row triangle: 6+5+4+3+2+1 = 21).
const MAX_PYRAMID_ICONS: usize = 21;

struct VolumeGroup {
    unit: VolumeUnit,
    fills: Vec<f32>,
    rows: Vec<usize>,
    extra_badge: Option<String>,
    unit_h_cm: f64,
    aspect: f32,
}

/// Partition `n` containers into bottom-up pyramid rows `[bottom, ..., apex]`.
/// Example: `8` -> `[4, 3, 1]`, `6` -> `[3, 2, 1]`, `3` -> `[2, 1]`.
pub(crate) fn pyramid_rows(n: usize) -> Vec<usize> {
    if n == 0 {
        return Vec::new();
    }
    let mut base = 1usize;
    while base * (base + 1) / 2 < n {
        base += 1;
    }
    let mut rows = Vec::new();
    let mut rem = n;
    let mut cap = base;
    while rem > 0 {
        let take = rem.min(cap);
        rows.push(take);
        rem -= take;
        cap = cap.saturating_sub(1).max(1);
    }
    rows
}

fn build_volume_group(amount: VolumeAmount) -> VolumeGroup {
    match amount {
        VolumeAmount::Zero => {
            let unit = VolumeUnit::Cup;
            VolumeGroup {
                unit,
                fills: vec![0.0],
                rows: vec![1],
                extra_badge: None,
                unit_h_cm: unit.height_cm(),
                aspect: unit.svg().aspect(),
            }
        }
        VolumeAmount::Infinite => {
            let unit = VolumeUnit::Ocean;
            VolumeGroup {
                unit,
                fills: vec![1.0],
                rows: vec![1],
                extra_badge: Some("× ∞".into()),
                unit_h_cm: unit.height_cm(),
                aspect: unit.svg().aspect(),
            }
        }
        VolumeAmount::Liters(liters) => {
            let (unit, count) = select_volume_unit(liters);
            let capped = count > (MAX_PYRAMID_ICONS as f64) + 0.005;
            let mut fills = if capped {
                // Draw a crisp 10-container (4-row) pyramid + multiplier badge for huge counts
                vec![1.0_f32; 10]
            } else {
                let full_count = (count.floor() as usize).min(MAX_PYRAMID_ICONS);
                let frac = (count - (full_count as f64)).clamp(0.0, 1.0);
                let mut v = vec![1.0_f32; full_count];
                if frac > 0.005 && v.len() < MAX_PYRAMID_ICONS {
                    v.push(frac as f32);
                }
                if v.is_empty() {
                    v.push(0.05);
                }
                v
            };
            if fills.is_empty() {
                fills.push(0.05);
            }
            let rows = pyramid_rows(fills.len());
            let extra_badge = if capped {
                Some(format!("× {}", format_count(count)))
            } else {
                None
            };
            VolumeGroup {
                unit,
                fills,
                rows,
                extra_badge,
                unit_h_cm: unit.height_cm(),
                aspect: unit.svg().aspect(),
            }
        }
    }
}

/// Paint the unified real-world-scale Volume comparison stage with pyramid-stacked containers.
pub fn paint_volume_stage(
    painter: &egui::Painter,
    stage_rect: Rect,
    entries: &[VolumeStageEntry],
    selected_idx: Option<usize>,
    ui_opts: &StageUiOptions,
    matte_override: Option<Color32>,
) -> Vec<Rect> {
    let colors = StageColors::resolve(ui_opts.background, matte_override);

    painter.rect(
        stage_rect,
        colors.corner_radius,
        colors.bg,
        colors
            .border
            .map(|b| Stroke::new(1.0_f32, b))
            .unwrap_or(Stroke::NONE),
        egui::StrokeKind::Inside,
    );

    let ruler_w = if ui_opts.show_ruler {
        108.0_f32
    } else {
        20.0_f32
    };
    let pad_top = 56.0_f32;
    let pad_right = 24.0_f32;
    let legend_h = 24.0_f32;
    let pad_bottom = 18.0_f32 + legend_h;

    let plot_left = stage_rect.min.x + ruler_w;
    let plot_right = stage_rect.max.x - pad_right;
    let plot_top = stage_rect.min.y + pad_top;
    let ground_y = stage_rect.max.y - pad_bottom;
    let plot_h = (ground_y - plot_top).max(80.0);
    let plot_w = (plot_right - plot_left).max(120.0);

    let groups: Vec<VolumeGroup> = entries
        .iter()
        .map(|e| build_volume_group(e.amount))
        .collect();

    // Real-world height of each pyramid stack = num_rows * unit_h_cm
    let max_stack_cm = groups
        .iter()
        .map(|g| (g.rows.len().max(1) as f64) * g.unit_h_cm)
        .fold(10.0_f64, f64::max);
    let mut scale_max_cm = (max_stack_cm * 1.18).max(1.0);
    let mut px_per_cm = (plot_h as f64) / scale_max_cm;

    let measure_total_w = |ppc: f64| -> f32 {
        let mut sum = 0.0_f32;
        for (i, g) in groups.iter().enumerate() {
            if i > 0 {
                sum += GROUP_GAP_PX;
            }
            let h = ((g.unit_h_cm * ppc) as f32).max(8.0);
            let w = (h * g.aspect).max(4.0);
            let base = g.rows.first().copied().unwrap_or(1) as f32;
            sum += base * w + (base - 1.0).max(0.0) * ICON_GAP_X_PX;
        }
        sum
    };

    for _ in 0..2 {
        let total_w = measure_total_w(px_per_cm);
        if total_w <= plot_w || total_w <= 0.0 {
            break;
        }
        let shrink = ((plot_w / total_w) * 0.96).clamp(0.05, 0.99) as f64;
        px_per_cm *= shrink;
        scale_max_cm = (plot_h as f64) / px_per_cm.max(1e-9);
    }

    // Horizontal Metric / Imperial scale grid lines + left ruler
    let step_cm = nice_grid_step_cm(scale_max_cm);
    let mut cur_cm = 0.0_f64;
    while cur_cm <= scale_max_cm + step_cm * 0.01 {
        let y = ground_y - (cur_cm * px_per_cm) as f32;
        if y >= plot_top - 4.0 && y <= ground_y + 1.0 {
            let is_ground = cur_cm <= 0.0001;
            let draw_line = if is_ground {
                ui_opts.show_ground_line
            } else {
                ui_opts.show_grid_lines
            };
            if draw_line {
                let x0 = if ui_opts.show_ruler {
                    plot_left - 6.0
                } else {
                    plot_left
                };
                painter.line_segment(
                    [Pos2::new(x0, y), Pos2::new(plot_right, y)],
                    Stroke::new(
                        if is_ground { 1.6_f32 } else { 1.0_f32 },
                        if is_ground { colors.ink } else { colors.grid },
                    ),
                );
            }
            if ui_opts.show_ruler {
                let tick_lbl = if is_ground {
                    "0".to_string()
                } else {
                    format!(
                        "{} / {}",
                        format_short_metric(cur_cm),
                        format_short_imperial(cur_cm)
                    )
                };
                let g = painter.layout_no_wrap(
                    tick_lbl,
                    egui::FontId::proportional(10.5),
                    if is_ground {
                        colors.ink
                    } else {
                        colors.sub_ink
                    },
                );
                painter.galley(
                    Pos2::new(
                        (plot_left - 10.0 - g.size().x).max(stage_rect.min.x + 6.0),
                        y - g.size().y * 0.5,
                    ),
                    g,
                    colors.sub_ink,
                );
            }
        }
        cur_cm += step_cm;
    }
    if ui_opts.show_ruler {
        painter.line_segment(
            [
                Pos2::new(plot_left, plot_top),
                Pos2::new(plot_left, ground_y),
            ],
            Stroke::new(1.0_f32, colors.axis),
        );
    }

    // Pass 1: paint all container pyramids standing side-by-side on ground_y
    let total_w = measure_total_w(px_per_cm);
    let mut cur_x = plot_left + ((plot_w - total_w).max(0.0) * 0.5);
    let mut group_bounds: Vec<(f32, f32, f32)> = Vec::with_capacity(groups.len());
    let mut active_units: Vec<VolumeUnit> = Vec::new();

    for (idx, (entry, grp)) in entries.iter().zip(groups.iter()).enumerate() {
        if idx > 0 {
            cur_x += GROUP_GAP_PX;
        }
        if !matches!(entry.amount, VolumeAmount::Zero) {
            active_units.push(grp.unit);
        }
        let draw_h = ((grp.unit_h_cm * px_per_cm) as f32).max(8.0);
        let draw_w = (draw_h * grp.aspect).max(4.0);
        let base_cols = grp.rows.first().copied().unwrap_or(1) as f32;
        let grp_w = base_cols * draw_w + (base_cols - 1.0).max(0.0) * ICON_GAP_X_PX;
        let grp_cx = cur_x + grp_w * 0.5;
        let art = super::artwork::Artwork::Silhouette(get_or_rasterize_silhouette(
            painter.ctx(),
            grp.unit.svg(),
        ));
        let fill_tint = if entry.is_target {
            colors.target_accent
        } else {
            colors.svg_tint
        };

        let mut fill_cursor = 0usize;
        let mut highest_y = ground_y;
        for (row_idx, &row_count) in grp.rows.iter().enumerate() {
            let row_w =
                (row_count as f32) * draw_w + (row_count.saturating_sub(1) as f32) * ICON_GAP_X_PX;
            let row_left = grp_cx - row_w * 0.5;
            let row_bot = ground_y - (row_idx as f32) * (draw_h + ICON_GAP_Y_PX);
            let row_top = row_bot - draw_h;
            highest_y = highest_y.min(row_top);

            for c in 0..row_count {
                let fill_ratio = grp.fills.get(fill_cursor).copied().unwrap_or(1.0);
                fill_cursor += 1;
                let x = row_left + (c as f32) * (draw_w + ICON_GAP_X_PX);
                let r = Rect::from_min_size(Pos2::new(x, row_top), Vec2::new(draw_w, draw_h));
                if fill_ratio <= 0.001 {
                    art.paint(painter, r, None, false, colors.ghost_tint);
                } else if fill_ratio < 0.995 {
                    art.paint(painter, r, None, false, colors.ghost_tint);
                    let fill_h = (draw_h * fill_ratio).max(2.0);
                    let clip = Rect::from_min_max(Pos2::new(r.min.x, r.max.y - fill_h), r.max)
                        .intersect(painter.clip_rect());
                    if clip.is_positive() {
                        art.paint(&painter.with_clip_rect(clip), r, None, false, fill_tint);
                    }
                } else {
                    art.paint(painter, r, None, false, fill_tint);
                }
            }
        }

        group_bounds.push((cur_x, cur_x + grp_w, highest_y));
        cur_x += grp_w;
    }

    // Pass 2: paint floating translucent measurement cards above each pyramid stack
    let card_bounds = Rect::from_min_max(
        Pos2::new(plot_left + 4.0, stage_rect.min.y + 44.0),
        Pos2::new(plot_right - 4.0, ground_y - 4.0),
    );
    let stack_rects: Vec<Rect> = group_bounds
        .iter()
        .map(|&(lx, rx, ty)| Rect::from_min_max(Pos2::new(lx, ty), Pos2::new(rx, ground_y)))
        .collect();
    let stack_obstacles: Vec<StageObstacle> = stack_rects
        .iter()
        .copied()
        .map(StageObstacle::solid)
        .collect();
    let mut placed_cards: Vec<Rect> = Vec::with_capacity(group_bounds.len());
    let mut hit_rects = Vec::with_capacity(group_bounds.len());
    for (idx, ((entry, grp), &(left_x, right_x, top_y))) in entries
        .iter()
        .zip(groups.iter())
        .zip(group_bounds.iter())
        .enumerate()
    {
        let stack_rect = stack_rects[idx];
        let mut hit = stack_rect;
        if ui_opts.show_cards {
            let cx = (left_x + right_x) * 0.5;
            let container_lbl = if let Some(ref mult) = grp.extra_badge {
                format!("{} ({mult})", format_container_summary(entry.amount))
            } else {
                format_container_summary(entry.amount)
            };
            let sub = format!(
                "{container_lbl}  •  {} ({})",
                format_short_volume_metric(entry.amount),
                format_short_volume_imperial(entry.amount),
            );
            let card = measure_stage_card(
                painter,
                &entry.title,
                &sub,
                entry.avatar,
                entry.is_target,
                ui_opts.avatar_only_cards,
                colors.dark,
            );
            let pref = Pos2::new(cx - card.size.x * 0.5, top_y - card.size.y - 8.0);
            let (card_rect, _) = place_card_avoiding_overlaps(
                pref,
                card.size,
                card_bounds,
                stack_rect,
                &placed_cards,
                &stack_obstacles,
            );
            placed_cards.push(card_rect);

            if card_rect.max.y + 2.0 < top_y {
                let anchor_x = cx.clamp(
                    card_rect.min.x + 8.0,
                    (card_rect.max.x - 8.0).max(card_rect.min.x + 8.0),
                );
                painter.line_segment(
                    [
                        Pos2::new(anchor_x, card_rect.max.y),
                        Pos2::new(cx, top_y - 2.0),
                    ],
                    Stroke::new(1.0_f32, colors.connector),
                );
            }
            paint_stage_card(painter, card_rect, card);
            hit = hit.union(card_rect);
        }

        if selected_idx == Some(idx) {
            painter.rect(
                stack_rect.expand(3.0),
                7.0,
                Color32::TRANSPARENT,
                Stroke::new(2.0_f32, colors.target_accent),
                egui::StrokeKind::Inside,
            );
        }
        hit_rects.push(hit.expand(2.0));
    }

    // Bottom container ladder legend
    let legend_y = stage_rect.max.y - legend_h + 4.0;
    let mut parts: Vec<(String, bool)> = Vec::new();
    for (i, &u) in VolumeUnit::ALL.iter().enumerate() {
        if i > 0 {
            parts.push(("  →  ".into(), false));
        }
        parts.push((u.plural().into(), active_units.contains(&u)));
    }
    let galleys: Vec<(std::sync::Arc<egui::Galley>, Color32)> = parts
        .into_iter()
        .map(|(txt, active)| {
            let col = if active {
                colors.target_accent
            } else {
                colors.sub_ink
            };
            let font = if active {
                egui::FontId::new(10.5, bold_font_family())
            } else {
                egui::FontId::proportional(10.5)
            };
            (painter.layout_no_wrap(txt, font, col), col)
        })
        .collect();
    let total_leg_w: f32 = galleys.iter().map(|(g, _)| g.size().x).sum();
    let mut lx = stage_rect.center().x - total_leg_w * 0.5;
    for (g, col) in galleys {
        let w = g.size().x;
        painter.galley(Pos2::new(lx, legend_y), g, col);
        lx += w;
    }

    hit_rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pyramid_rows_builds_balanced_bottom_up_stacks() {
        assert_eq!(pyramid_rows(1), vec![1]);
        assert_eq!(pyramid_rows(2), vec![2]);
        assert_eq!(pyramid_rows(3), vec![2, 1]);
        assert_eq!(pyramid_rows(6), vec![3, 2, 1]);
        assert_eq!(pyramid_rows(8), vec![4, 3, 1]);
        assert_eq!(pyramid_rows(10), vec![4, 3, 2, 1]);
        assert_eq!(pyramid_rows(21), vec![6, 5, 4, 3, 2, 1]);
    }
}
