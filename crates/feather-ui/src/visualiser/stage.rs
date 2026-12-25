//! White comparison stage renderer for the Measurement Visualiser.
//!
//! Guarantees that every SVG silhouette and custom/linked image preserves its exact natural
//! aspect ratio (`draw_w / draw_h == aspect`) while keeping all heights 100% proportional
//! to the dual Metric/Imperial ruler on the left.

use super::cards::{
    measure_stage_card, paint_stage_card, place_card_avoiding_overlaps, StageObstacle,
};
use super::outline::{get_texture_outline, OutlineProfile};
use super::packing::{
    compute_vertical_packed_layout_with_clearance, CONTOUR_CLEARANCE_PX,
};
use egui::{Color32, Pos2, Rect, Stroke, TextureHandle, TextureId};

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
    pub texture: TextureHandle,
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

pub fn format_short_metric(cm: f64) -> String {
    if cm >= 10_000.0 {
        format!("{:.0} m", cm / 100.0)
    } else if cm >= 100.0 {
        format!("{:.2} m", cm / 100.0)
    } else {
        format!("{:.1} cm", cm)
    }
}

pub fn format_short_imperial(cm: f64) -> String {
    let total_in = cm / 2.54;
    if total_in >= 1200.0 {
        format!("{:.0} ft", total_in / 12.0)
    } else if total_in >= 12.0 {
        let mut ft = (total_in / 12.0).floor() as u64;
        let mut rem = total_in - (ft as f64) * 12.0;
        if (rem * 10.0).round() >= 120.0 {
            ft += 1;
            rem = 0.0;
        }
        if rem < 0.05 {
            format!("{ft}'")
        } else {
            format!("{ft}'{rem:.1}\"")
        }
    } else {
        format!("{total_in:.1}\"")
    }
}

/// Format a weight (kg) compactly with metric units (`kg` → `t` → `kt` → `Mt`).
pub fn format_short_weight(kg: f64) -> String {
    if kg >= 1_000_000_000.0 {
        format!("{:.2} Mt", kg / 1_000_000_000.0)
    } else if kg >= 1_000_000.0 {
        format!("{:.2} kt", kg / 1_000_000.0)
    } else if kg >= 1_000.0 {
        format!("{:.2} t", kg / 1_000.0)
    } else if kg >= 100.0 {
        format!("{:.0} kg", kg)
    } else {
        format!("{:.1} kg", kg)
    }
}

/// Format a weight (kg) compactly with imperial units (`lb` → short `t`).
pub fn format_short_weight_imperial(kg: f64) -> String {
    let lb = kg * 2.204_622_6;
    if lb >= 2_000_000_000.0 {
        format!("{:.2} Mt", lb / 2_000_000_000.0)
    } else if lb >= 2_000_000.0 {
        format!("{:.2} kt", lb / 2_000_000.0)
    } else if lb >= 2_000.0 {
        format!("{:.2} t", lb / 2_000.0)
    } else if lb >= 100.0 {
        format!("{:.0} lb", lb)
    } else {
        format!("{:.1} lb", lb)
    }
}

/// Pick a clean human-friendly ruler step in cm so the axis has ~5–9 tick lines.
pub(super) fn nice_grid_step_cm(max_cm: f64) -> f64 {
    const STEPS: &[f64] = &[
        1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1_000.0, 2_000.0,
        5_000.0, 10_000.0, 20_000.0, 25_000.0, 50_000.0, 100_000.0,
    ];
    let target_step = max_cm / 6.5;
    for &s in STEPS {
        if s >= target_step {
            return s;
        }
    }
    (max_cm / 6.0).max(1.0)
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
    avatar_only_cards: bool,
) -> Vec<Rect> {
    if mode == VisualizeMode::Length && layout_mode != StageLayoutMode::Vertical {
        return super::horizontal::paint_horizontal_stage(
            painter,
            stage_rect,
            target_value,
            items,
            layout_mode,
            selected_idx,
            avatar_only_cards,
        );
    }
    let white_bg = Color32::from_rgb(252, 252, 253);
    let grid_col = Color32::from_rgb(224, 228, 235);
    let axis_col = Color32::from_rgb(130, 138, 150);
    let ink_col = Color32::from_rgb(18, 20, 26);
    let sub_ink = Color32::from_rgb(82, 90, 104);
    let target_accent = Color32::from_rgb(38, 118, 232);

    painter.rect(
        stage_rect,
        8.0,
        white_bg,
        Stroke::new(1.0_f32, Color32::from_rgb(200, 205, 214)),
        egui::StrokeKind::Inside,
    );

    let ruler_w = 108.0_f32;
    let pad_top = 56.0_f32;
    let pad_right = 20.0_f32;
    let pad_bottom = 22.0_f32;

    let plot_left = stage_rect.min.x + ruler_w;
    let plot_right = stage_rect.max.x - pad_right;
    let plot_top = stage_rect.min.y + pad_top;
    let ground_y = stage_rect.max.y - pad_bottom;
    let plot_h = (ground_y - plot_top).max(60.0);
    let plot_w = (plot_right - plot_left).max(80.0);

    let specs: Vec<(f64, f32, bool)> = items
        .iter()
        .map(|i| (i.height_cm, i.aspect, i.horizontal_source))
        .collect();
    let outlines: Vec<OutlineProfile> = items
        .iter()
        .map(|i| {
            get_texture_outline(painter.ctx(), i.texture.id())
                .unwrap_or_else(OutlineProfile::full)
        })
        .collect();

    // Pre-measure cards so if tight 4px contour packing leaves no room within MAX_CARD_DIST_PX
    // for a card, we automatically widen figure clearance until every card fits cleanly nearby.
    let measured_cards: Vec<_> = items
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
                avatar_only_cards,
            )
        })
        .collect();
    let card_bounds = Rect::from_min_max(
        Pos2::new(plot_left + 4.0, stage_rect.min.y + 44.0),
        Pos2::new(plot_right - 4.0, ground_y - 4.0),
    );

    let mut chosen = None;
    for clearance in [CONTOUR_CLEARANCE_PX, 28.0_f32, 64.0_f32, 110.0_f32] {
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
        let mut cand_cards: Vec<Rect> = Vec::with_capacity(cand_rects.len());
        let mut cand_anchors: Vec<Pos2> = Vec::with_capacity(cand_rects.len());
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
                let is_ground = cur_cm <= 0.0001;
                painter.line_segment(
                    [Pos2::new(plot_left - 6.0, y), Pos2::new(plot_right, y)],
                    Stroke::new(
                        if is_ground { 1.6_f32 } else { 1.0_f32 },
                        if is_ground { ink_col } else { grid_col },
                    ),
                );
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
                    if is_ground { ink_col } else { sub_ink },
                );
                painter.galley(
                    Pos2::new(
                        (plot_left - 10.0 - g.size().x).max(stage_rect.min.x + 6.0),
                        y - g.size().y * 0.5,
                    ),
                    g,
                    sub_ink,
                );
            }
            cur_cm += step_cm;
        }

        // Vertical ruler spine
        painter.line_segment(
            [Pos2::new(plot_left, plot_top), Pos2::new(plot_left, ground_y)],
            Stroke::new(1.0_f32, axis_col),
        );
    }

    // Horizontal dashed guide line at the target measurement's exact top height
    let target_h_px = ((target_value * px_per_cm) as f32).max(2.0);
    let target_top_y = ground_y - target_h_px;
    let mut dx = plot_left;
    while dx < plot_right {
        let seg_end = (dx + 6.0).min(plot_right);
        painter.line_segment(
            [Pos2::new(dx, target_top_y), Pos2::new(seg_end, target_top_y)],
            Stroke::new(1.2_f32, target_accent),
        );
        dx += 11.0;
    }

    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let n_slots = layout.slots.len();
    for (item, &img_rect) in items.iter().zip(img_rects.iter()) {
        if item.horizontal_source {
            // Spin horizontal side-view source -90° (90° CCW) so base rests on ground_y and tip points up.
            let mut mesh = egui::Mesh::with_texture(item.texture.id());
            for (pos, uv_p) in [
                (img_rect.left_top(), Pos2::new(1.0, 0.0)),
                (img_rect.right_top(), Pos2::new(1.0, 1.0)),
                (img_rect.right_bottom(), Pos2::new(0.0, 1.0)),
                (img_rect.left_bottom(), Pos2::new(0.0, 0.0)),
            ] {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv: uv_p,
                    color: Color32::WHITE,
                });
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(mesh));
        } else {
            painter.image(item.texture.id(), img_rect, uv, Color32::WHITE);
        }
    }

    // Paint selection highlights and pre-solved floating translucent cards in a second pass.
    let mut hit_rects = Vec::with_capacity(n_slots);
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
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(150, 160, 176, 130),
                ),
            );
        }
        paint_stage_card(painter, card_rect, card);

        let hit_rect = img_rect.union(card_rect).expand(2.0);
        if selected_idx == Some(idx) {
            painter.rect(
                img_rect.expand(3.0),
                7.0,
                Color32::TRANSPARENT,
                Stroke::new(2.0_f32, target_accent),
                egui::StrokeKind::Inside,
            );
        }
        hit_rects.push(hit_rect);
    }
    hit_rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stage_layout_preserves_exact_aspect_ratio_even_for_wide_items() {
        // Wide landscape image (3.2:1) alongside a tall human (0.35:1) and a sedan (2.6:1)
        let specs = [(180.0, 3.2, false), (177.0, 0.35, false), (145.0, 2.6, false)];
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
                assert!(right <= next_left + 0.1, "items {i} and {} overlapped", i + 1);
            }
        }
    }
}
