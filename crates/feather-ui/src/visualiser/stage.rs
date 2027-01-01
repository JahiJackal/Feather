//! Comparison stage renderer for the Measurement Visualiser.
//!
//! Guarantees that every SVG silhouette and custom/linked image preserves its exact natural
//! aspect ratio (`draw_w / draw_h == aspect`) while keeping all heights 100% proportional
//! to the dual Metric/Imperial ruler on the left.

use super::artwork::Artwork;
use super::cards::{
    measure_stage_card, paint_stage_card, place_card_avoiding_overlaps, StageObstacle,
};
use super::outline::OutlineProfile;
use super::packing::{compute_vertical_packed_layout_with_clearance, CONTOUR_CLEARANCE_PX};
use super::ui_options::{StageColors, StageUiOptions};
use egui::{Color32, Pos2, Rect, Stroke, TextureId};

/// Comparison axis shown by the Visualiser stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualizeMode {
    Length,
    Weight,
    Volume,
}

impl VisualizeMode {
    pub const ALL: &'static [Self] = &[Self::Length, Self::Weight, Self::Volume];

    pub fn label(self) -> &'static str {
        match self {
            Self::Length => "Length",
            Self::Weight => "Weight",
            Self::Volume => "Volume",
        }
    }
}

/// Visual orientation layout for Penis comparison mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageLayoutMode {
    #[default]
    Vertical,
    /// Alternates left-to-right and right-to-left down the stage (left, right, left...).
    OppositeSides,
    /// All items start on the left and extend rightward, stacked top-to-bottom.
    LeftToRight,
}

impl StageLayoutMode {
    pub const ALL: &'static [Self] = &[Self::Vertical, Self::OppositeSides, Self::LeftToRight];

    pub fn label(self) -> &'static str {
        match self {
            Self::Vertical => "Vertical",
            Self::OppositeSides => "Opposite",
            Self::LeftToRight => "Left → Right",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Vertical => "Standing side-by-side from bottom to top",
            Self::OppositeSides => "Alternating from opposite sides (left, right, left...)",
            Self::LeftToRight => "Stacked top-to-bottom extending from left to right",
        }
    }
}

pub struct StageItem {
    pub title: String,
    pub subtitle: String,
    pub top_cap: Option<String>,
    pub height_cm: f64,
    pub(super) artwork: Artwork,
    pub aspect: f32,
    pub is_target: bool,
    /// When `true`, the source texture is oriented horizontally (left=base, right=tip, e.g. side-view).
    pub horizontal_source: bool,
    /// Optional character avatar shown on the left of the floating measurement card.
    pub avatar: Option<TextureId>,
}

#[derive(Debug, Clone, Copy)]
pub struct ComputedSlot {
    pub cx: f32,
    pub draw_w: f32,
    pub draw_h: f32,
}

#[derive(Debug, Clone)]
pub struct StageLayout {
    pub px_per_cm: f64,
    pub scale_max_cm: f64,
    pub slots: Vec<ComputedSlot>,
}

pub use super::measurements::*;
/// Pick a clean human-friendly ruler step in cm so the axis has ~5–9 tick lines.
pub(super) fn nice_grid_step_cm(max_cm: f64) -> f64 {
    // Round in the displayed unit so cosmic ticks land on whole AU or light-years.
    let scale = fchat_protocol::astronomical_unit(max_cm).map_or(1., |(scale, _)| scale);
    let target = max_cm.max(MIN_CM) / scale / 6.5;
    let decade = 10_f64.powf(target.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|n| n * decade)
        .find(|&step| step >= target)
        .unwrap_or(target)
        * scale
}

/// Paint the white comparison canvas, Metric/Imperial ruler, dashed target height guide,
/// and all aspect-ratio-preserved silhouettes with captions.
/// Returns one interactive hit-rect per item (covering its silhouette + caption), in item order.
#[allow(clippy::too_many_arguments)]
pub fn paint_comparison_stage(
    painter: &egui::Painter,
    stage_rect: Rect,
    target_value: f64,
    items: &[StageItem],
    mode: VisualizeMode,
    layout_mode: StageLayoutMode,
    selected_idx: Option<usize>,
    ui_opts: &StageUiOptions,
    matte_override: Option<Color32>,
) -> Vec<Rect> {
    if mode == VisualizeMode::Length && layout_mode != StageLayoutMode::Vertical {
        return super::horizontal::paint_horizontal_stage(
            painter,
            stage_rect,
            target_value,
            items,
            layout_mode,
            selected_idx,
            ui_opts,
            matte_override,
        );
    }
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

    let ruler_w = if ui_opts.show_ruler && mode == VisualizeMode::Length {
        108.0_f32
    } else {
        20.0_f32
    };
    // A compact comparison without floating labels can give the figures
    // the space normally reserved for the header and ground labels.
    let trim = if ui_opts.show_cards {
        0.
    } else {
        (138. - stage_rect.height()).clamp(0., 68.)
    };
    let pad_top = 56. - trim * 0.75;
    let pad_right = 20.0_f32;
    let pad_bottom = 22. - trim * 0.25;

    let plot_left = stage_rect.min.x + ruler_w;
    let plot_right = stage_rect.max.x - pad_right;
    let plot_top = stage_rect.min.y + pad_top;
    let ground_y = stage_rect.max.y - pad_bottom;
    let plot_h = (ground_y - plot_top).max(if ui_opts.show_cards { 60. } else { 1. });
    let plot_w = (plot_right - plot_left).max(80.0);

    let specs: Vec<(f64, f32, bool)> = items
        .iter()
        .map(|i| (i.height_cm, i.aspect, i.horizontal_source))
        .collect();
    let outlines: Vec<OutlineProfile> = items
        .iter()
        .map(|i| i.artwork.outline(painter.ctx()))
        .collect();

    // Pre-measure cards so if tight 4px contour packing leaves no room within MAX_CARD_DIST_PX
    // for a card, we automatically widen figure clearance until every card fits cleanly nearby.
    let measured_cards: Vec<_> = if ui_opts.show_cards {
        items
            .iter()
            .map(|item| {
                let card_sub = if mode == VisualizeMode::Weight {
                    if let Some(ref cap) = item.top_cap {
                        format!("{cap}  •  {}", item.subtitle.replace('\n', " / "))
                    } else {
                        item.subtitle.clone()
                    }
                } else {
                    item.subtitle.clone()
                };
                measure_stage_card(
                    painter,
                    &item.title,
                    &card_sub,
                    item.avatar,
                    item.is_target,
                    ui_opts.avatar_only_cards,
                    colors.dark,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let card_bounds = Rect::from_min_max(
        Pos2::new(plot_left + 4.0, stage_rect.min.y + 44.0),
        Pos2::new(plot_right - 4.0, ground_y - 4.0),
    );

    let clearances: &[f32] = if ui_opts.show_cards {
        &[CONTOUR_CLEARANCE_PX, 28.0_f32, 64.0_f32, 110.0_f32]
    } else {
        &[CONTOUR_CLEARANCE_PX]
    };
    let mut chosen = None;
    for &clearance in clearances {
        let cand_layout = compute_vertical_packed_layout_with_clearance(
            &specs, &outlines, plot_left, plot_w, plot_h, clearance,
        );
        let cand_rects: Vec<Rect> = cand_layout
            .slots
            .iter()
            .map(|slot| {
                Rect::from_min_max(
                    Pos2::new(slot.cx - slot.draw_w * 0.5, ground_y - slot.draw_h),
                    Pos2::new(slot.cx + slot.draw_w * 0.5, ground_y),
                )
            })
            .collect();
        let cand_obs: Vec<StageObstacle> = cand_rects
            .iter()
            .zip(items.iter())
            .zip(outlines.iter())
            .map(|((&rect, item), &outline)| StageObstacle {
                rect,
                outline,
                horizontal_source: item.horizontal_source,
                from_right: false,
                vertical_stage: true,
            })
            .collect();
        let mut cand_cards: Vec<Rect> = Vec::with_capacity(measured_cards.len());
        let mut cand_anchors: Vec<Pos2> = Vec::with_capacity(measured_cards.len());
        let mut all_clean = true;
        for (idx, card) in measured_cards.iter().enumerate() {
            let img_rect = cand_rects[idx];
            let top_anchor = cand_obs[idx].opaque_top_anchor();
            let pref = Pos2::new(
                top_anchor.x - card.size.x * 0.5,
                top_anchor.y - card.size.y - 8.0,
            );
            let (card_rect, ok) = place_card_avoiding_overlaps(
                pref,
                card.size,
                card_bounds,
                img_rect,
                &cand_cards,
                &cand_obs,
            );
            cand_cards.push(card_rect);
            cand_anchors.push(top_anchor);
            if !ok {
                all_clean = false;
            }
        }
        chosen = Some((cand_layout, cand_rects, cand_cards, cand_anchors));
        if all_clean {
            break;
        }
    }
    let (layout, img_rects, placed_cards, top_anchors) = chosen.unwrap();
    let px_per_cm = layout.px_per_cm;
    let scale_max_cm = layout.scale_max_cm;

    // Horizontal scale markings (Metric + Imperial) — Length mode only.
    if mode == VisualizeMode::Length {
        let step_cm = nice_grid_step_cm(scale_max_cm);
        let mut cur_cm = 0.0_f64;
        while cur_cm <= scale_max_cm + step_cm * 0.01 {
            let y = ground_y - (cur_cm * px_per_cm) as f32;
            if y >= plot_top - 4.0 && y <= ground_y + 1.0 {
                let is_ground = cur_cm == 0.0;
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
                    let tick_lbl = ruler_label(cur_cm, scale_max_cm, false);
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

        // Vertical ruler spine
        if ui_opts.show_ruler {
            painter.line_segment(
                [
                    Pos2::new(plot_left, plot_top),
                    Pos2::new(plot_left, ground_y),
                ],
                Stroke::new(1.0_f32, colors.axis),
            );
        }
    }

    // Horizontal dashed guide line at the target measurement's exact top height
    if ui_opts.show_target_line {
        let target_h_px = ((target_value * px_per_cm) as f32).max(2.0);
        let target_top_y = ground_y - target_h_px;
        let mut dx = plot_left;
        while dx < plot_right {
            let seg_end = (dx + 6.0).min(plot_right);
            painter.line_segment(
                [
                    Pos2::new(dx, target_top_y),
                    Pos2::new(seg_end, target_top_y),
                ],
                Stroke::new(1.2_f32, colors.target_accent),
            );
            dx += 11.0;
        }
    }

    let n_slots = layout.slots.len();
    for (item, &img_rect) in items.iter().zip(img_rects.iter()) {
        item.artwork.paint(
            painter,
            img_rect,
            None,
            item.horizontal_source,
            colors.svg_tint,
        );
    }

    // Paint selection highlights and pre-solved floating translucent cards in a second pass.
    let mut hit_rects = Vec::with_capacity(n_slots);
    if ui_opts.show_cards {
        for (idx, ((&top_anchor, card), (&img_rect, &card_rect))) in top_anchors
            .iter()
            .zip(measured_cards.into_iter())
            .zip(img_rects.iter().zip(placed_cards.iter()))
            .enumerate()
        {
            if card_rect.max.y + 2.0 < top_anchor.y {
                let anchor_x = top_anchor.x.clamp(
                    card_rect.min.x + 8.0,
                    (card_rect.max.x - 8.0).max(card_rect.min.x + 8.0),
                );
                painter.line_segment(
                    [
                        Pos2::new(anchor_x, card_rect.max.y),
                        Pos2::new(top_anchor.x, top_anchor.y - 2.0),
                    ],
                    Stroke::new(1.0_f32, colors.connector),
                );
            }
            paint_stage_card(painter, card_rect, card);

            let hit_rect = img_rect.union(card_rect).expand(2.0);
            if selected_idx == Some(idx) {
                painter.rect(
                    img_rect.expand(3.0),
                    7.0,
                    Color32::TRANSPARENT,
                    Stroke::new(2.0_f32, colors.target_accent),
                    egui::StrokeKind::Inside,
                );
            }
            hit_rects.push(hit_rect);
        }
    } else {
        for (idx, &img_rect) in img_rects.iter().enumerate() {
            if selected_idx == Some(idx) {
                painter.rect(
                    img_rect.expand(3.0),
                    7.0,
                    Color32::TRANSPARENT,
                    Stroke::new(2.0_f32, colors.target_accent),
                    egui::StrokeKind::Inside,
                );
            }
            hit_rects.push(img_rect.expand(2.0));
        }
    }
    hit_rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stage_layout_preserves_exact_aspect_ratio_even_for_wide_items() {
        // Wide landscape image (3.2:1) alongside a tall human (0.35:1) and a sedan (2.6:1)
        let specs = [
            (180.0, 3.2, false),
            (177.0, 0.35, false),
            (145.0, 2.6, false),
        ];
        let outlines = [OutlineProfile::full(); 3];
        let layout = crate::visualiser::packing::compute_vertical_packed_layout(
            &specs, &outlines, 100.0, 700.0, 450.0,
        );
        assert_eq!(layout.slots.len(), 3);

        for ((_, expected_aspect, _), slot) in specs.iter().zip(layout.slots.iter()) {
            let actual_aspect = slot.draw_w / slot.draw_h;
            assert!(
                (actual_aspect - expected_aspect).abs() < 1e-3,
                "aspect ratio distorted: expected {expected_aspect}, got {actual_aspect}"
            );
        }

        // All items must stay within [100.0, 800.0] with zero horizontal overlap
        for i in 0..layout.slots.len() {
            let left = layout.slots[i].cx - layout.slots[i].draw_w * 0.5;
            let right = layout.slots[i].cx + layout.slots[i].draw_w * 0.5;
            assert!(left >= 99.5, "clipped left edge: {left}");
            assert!(right <= 800.5, "clipped right edge: {right}");
            if i + 1 < layout.slots.len() {
                let next_left = layout.slots[i + 1].cx - layout.slots[i + 1].draw_w * 0.5;
                assert!(
                    right <= next_left + 0.1,
                    "items {i} and {} overlapped",
                    i + 1
                );
            }
        }
    }
}
