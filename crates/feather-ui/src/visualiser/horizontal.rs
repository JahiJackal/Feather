//! Horizontal & opposite-sides stage renderers for Penis mode in the Measurement Visualiser.
//!
//! Uses GPU-rotated textured `egui::Mesh` quads so upright silhouette/preset textures rotate
//! cleanly 90° clockwise (Left → Right) or 90° counter-clockwise (Right → Left) with zero
//! extra texture allocations and exact aspect-ratio preservation.

use super::cards::{
    measure_stage_card, paint_stage_card, place_card_avoiding_overlaps, StageObstacle,
};
use super::outline::{get_texture_outline, OutlineProfile};
use super::packing::{
    compute_horizontal_packed_layout_with_clearance, CONTOUR_CLEARANCE_PX,
};
use super::stage::{
    format_short_imperial, format_short_metric, nice_grid_step_cm, StageItem, StageLayoutMode,
};
use egui::{Color32, Mesh, Pos2, Rect, Stroke, TextureId, Vec2};

#[derive(Debug, Clone, Copy)]
pub struct HorizontalSlot {
    pub cy: f32,
    pub draw_len: f32,
    pub draw_thick: f32,
    pub from_right: bool,
}

#[derive(Debug, Clone)]
pub struct HorizontalStageLayout {
    pub px_per_cm: f64,
    pub scale_max_cm: f64,
    pub slots: Vec<HorizontalSlot>,
}

/// Paint a texture horizontally:
/// - Upright sources (`horizontal_source == false`): rotated 90° CW (`from_right == false`) or 90° CCW (`from_right == true`).
/// - Horizontal side-view sources (`horizontal_source == true`): shown as-is on the left, mirrored horizontally on the right.
fn paint_rotated_image(
    painter: &egui::Painter,
    tex_id: TextureId,
    rect: Rect,
    from_right: bool,
    horizontal_source: bool,
) {
    let mut mesh = Mesh::with_texture(tex_id);
    let (uv_lt, uv_rt, uv_rb, uv_lb) = if horizontal_source {
        if from_right {
            (
                Pos2::new(1.0, 0.0),
                Pos2::new(0.0, 0.0),
                Pos2::new(0.0, 1.0),
                Pos2::new(1.0, 1.0),
            )
        } else {
            (
                Pos2::new(0.0, 0.0),
                Pos2::new(1.0, 0.0),
                Pos2::new(1.0, 1.0),
                Pos2::new(0.0, 1.0),
            )
        }
    } else if from_right {
        (
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
            Pos2::new(0.0, 0.0),
        )
    } else {
        (
            Pos2::new(0.0, 1.0),
            Pos2::new(0.0, 0.0),
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
        )
    };
    for (pos, uv) in [
        (rect.left_top(), uv_lt),
        (rect.right_top(), uv_rt),
        (rect.right_bottom(), uv_rb),
        (rect.left_bottom(), uv_lb),
    ] {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv,
            color: Color32::WHITE,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_horizontal_stage(
    painter: &egui::Painter,
    stage_rect: Rect,
    target_value: f64,
    items: &[StageItem],
    layout_mode: StageLayoutMode,
    selected_idx: Option<usize>,
    avatar_only_cards: bool,
) -> Vec<Rect> {
    let white_bg = Color32::from_rgb(252, 252, 253);
    let grid_col = Color32::from_rgb(224, 228, 235);
    let axis_col = Color32::from_rgb(130, 138, 150);
    let ink_col = Color32::from_rgb(18, 20, 26);
    let sub_ink = Color32::from_rgb(82, 90, 104);
    let target_accent = Color32::from_rgb(38, 118, 232);
    let opposite_sides = layout_mode == StageLayoutMode::OppositeSides;

    painter.rect(
        stage_rect,
        8.0,
        white_bg,
        Stroke::new(1.0_f32, Color32::from_rgb(200, 205, 214)),
        egui::StrokeKind::Inside,
    );

    let pad_top = 48.0_f32;
    let pad_bottom = 48.0_f32;
    let pad_x = 24.0_f32;

    let plot_left = stage_rect.min.x + pad_x;
    let plot_right = stage_rect.max.x - pad_x;
    let plot_top = stage_rect.min.y + pad_top;
    let plot_bottom = stage_rect.max.y - pad_bottom;
    let plot_w = (plot_right - plot_left).max(120.0);
    let plot_h = (plot_bottom - plot_top).max(100.0);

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
    let measured_cards: Vec<_> = items
        .iter()
        .map(|item| {
            measure_stage_card(
                painter,
                &item.title,
                &item.subtitle,
                item.avatar,
                item.is_target,
                avatar_only_cards,
            )
        })
        .collect();
    let card_bounds = Rect::from_min_max(
        Pos2::new(plot_left + 4.0, plot_top + 2.0),
        Pos2::new(plot_right - 4.0, plot_bottom - 4.0),
    );

    let mut chosen = None;
    for clearance in [CONTOUR_CLEARANCE_PX, 24.0_f32, 52.0_f32] {
        let cand_layout = compute_horizontal_packed_layout_with_clearance(
            &specs,
            &outlines,
            plot_top,
            plot_w,
            plot_h,
            opposite_sides,
            clearance,
        );
        let cand_rects: Vec<Rect> = cand_layout
            .slots
            .iter()
            .map(|slot| {
                let top_y = slot.cy - slot.draw_thick * 0.5;
                let bot_y = slot.cy + slot.draw_thick * 0.5;
                let (x_min, x_max) = if slot.from_right {
                    (plot_right - slot.draw_len, plot_right)
                } else {
                    (plot_left, plot_left + slot.draw_len)
                };
                Rect::from_min_max(Pos2::new(x_min, top_y), Pos2::new(x_max, bot_y))
            })
            .collect();
        let cand_obs: Vec<StageObstacle> = cand_rects
            .iter()
            .zip(items.iter())
            .zip(cand_layout.slots.iter())
            .zip(outlines.iter())
            .map(|(((&rect, item), slot), &outline)| StageObstacle {
                rect,
                outline,
                horizontal_source: item.horizontal_source,
                from_right: slot.from_right,
                vertical_stage: false,
            })
            .collect();
        let mut cand_cards: Vec<Rect> = Vec::with_capacity(cand_rects.len());
        let mut cand_tips: Vec<Pos2> = Vec::with_capacity(cand_rects.len());
        let mut all_clean = true;
        for (idx, (slot, card)) in cand_layout
            .slots
            .iter()
            .zip(measured_cards.iter())
            .enumerate()
        {
            let img_rect = cand_rects[idx];
            let tip = cand_obs[idx].opaque_tip_anchor();
            let pref_x = if slot.from_right {
                if tip.x - plot_left >= card.size.x + 14.0 {
                    tip.x - card.size.x - 10.0
                } else {
                    plot_right - card.size.x - 10.0
                }
            } else if plot_right - tip.x >= card.size.x + 14.0 {
                tip.x + 10.0
            } else {
                plot_left + 10.0
            };
            let pref = Pos2::new(pref_x, tip.y - card.size.y * 0.5);
            let (card_rect, ok) = place_card_avoiding_overlaps(
                pref,
                card.size,
                card_bounds,
                img_rect,
                &cand_cards,
                &cand_obs,
            );
            cand_cards.push(card_rect);
            cand_tips.push(tip);
            if !ok {
                all_clean = false;
            }
        }
        chosen = Some((cand_layout, cand_rects, cand_cards, cand_tips));
        if all_clean {
            break;
        }
    }
    let (layout, img_rects, placed_cards, tip_anchors) = chosen.unwrap();
    let px_per_cm = layout.px_per_cm;
    let scale_max_cm = layout.scale_max_cm;

    // Vertical scale grid lines & horizontal bottom ruler (Metric + Imperial)
    let step_cm = nice_grid_step_cm(scale_max_cm);
    let mut cur_cm = 0.0_f64;
    while cur_cm <= scale_max_cm + step_cm * 0.01 {
        let x = plot_left + (cur_cm * px_per_cm) as f32;
        if x >= plot_left - 1.0 && x <= plot_right + 2.0 {
            let is_origin = cur_cm <= 0.0001;
            painter.line_segment(
                [Pos2::new(x, plot_top), Pos2::new(x, plot_bottom + 5.0)],
                Stroke::new(
                    if is_origin { 1.6_f32 } else { 1.0_f32 },
                    if is_origin { ink_col } else { grid_col },
                ),
            );
            let tick_lbl = if is_origin {
                "0".to_string()
            } else {
                format!(
                    "{}\n{}",
                    format_short_metric(cur_cm),
                    format_short_imperial(cur_cm)
                )
            };
            let g = painter.layout(
                tick_lbl,
                egui::FontId::proportional(10.0),
                if is_origin { ink_col } else { sub_ink },
                90.0,
            );
            let lx = (x - g.size().x * 0.5).clamp(stage_rect.min.x + 6.0, stage_rect.max.x - g.size().x - 6.0);
            painter.galley(Pos2::new(lx, plot_bottom + 8.0), g, sub_ink);
        }
        cur_cm += step_cm;
    }

    // Horizontal ruler spine along bottom
    painter.line_segment(
        [Pos2::new(plot_left, plot_bottom), Pos2::new(plot_right, plot_bottom)],
        Stroke::new(1.0_f32, axis_col),
    );
    // In Opposite Sides mode, draw the right-edge baseline spine too
    if opposite_sides {
        painter.line_segment(
            [Pos2::new(plot_right, plot_top), Pos2::new(plot_right, plot_bottom)],
            Stroke::new(1.6_f32, ink_col),
        );
    }

    // Vertical dashed guide line for the target length (from left edge)
    let target_x = plot_left + ((target_value * px_per_cm) as f32).max(2.0);
    if target_x <= plot_right {
        let mut dy = plot_top;
        while dy < plot_bottom {
            let seg_end = (dy + 6.0).min(plot_bottom);
            painter.line_segment(
                [Pos2::new(target_x, dy), Pos2::new(target_x, seg_end)],
                Stroke::new(1.2_f32, target_accent),
            );
            dy += 11.0;
        }
    }

    let mut hit_rects = Vec::with_capacity(layout.slots.len());
    for (idx, ((item, slot), &img_rect)) in items
        .iter()
        .zip(layout.slots.iter())
        .zip(img_rects.iter())
        .enumerate()
    {
        paint_rotated_image(
            painter,
            item.texture.id(),
            img_rect,
            slot.from_right,
            item.horizontal_source,
        );
        if selected_idx == Some(idx) {
            let sel_rect = img_rect.expand(4.0);
            painter.rect_filled(
                sel_rect,
                6.0,
                Color32::from_rgba_unmultiplied(38, 118, 232, 24),
            );
            painter.rect_stroke(
                sel_rect,
                6.0,
                Stroke::new(2.0_f32, target_accent),
                egui::StrokeKind::Outside,
            );
        }
    }

    for ((card, &tip), (&img_rect, &card_rect)) in measured_cards
        .into_iter()
        .zip(tip_anchors.iter())
        .zip(img_rects.iter().zip(placed_cards.iter()))
    {
        // Subtle connector hairline from card edge to opaque tip when card sits off the tip
        let anchor_y = tip.y.clamp(
            card_rect.min.y + 8.0,
            (card_rect.max.y - 8.0).max(card_rect.min.y + 8.0),
        );
        if card_rect.min.x > tip.x + 2.0 {
            painter.line_segment(
                [Pos2::new(tip.x + 2.0, tip.y), Pos2::new(card_rect.min.x, anchor_y)],
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(150, 160, 176, 130),
                ),
            );
        } else if card_rect.max.x + 2.0 < tip.x {
            painter.line_segment(
                [Pos2::new(card_rect.max.x, anchor_y), Pos2::new(tip.x - 2.0, tip.y)],
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(150, 160, 176, 130),
                ),
            );
        }
        paint_stage_card(painter, card_rect, card);
        hit_rects.push(img_rect.union(card_rect).expand2(Vec2::new(2.0, 2.0)));
    }

    hit_rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_sides_alternates_left_right_left_and_preserves_aspect() {
        let specs = vec![(18.0, 0.25, false), (22.0, 0.22, false), (15.0, 0.28, false)];
        let outlines = vec![OutlineProfile::full(); specs.len()];
        let layout = crate::visualiser::packing::compute_horizontal_packed_layout(
            &specs, &outlines, 48.0, 900.0, 500.0, true,
        );
        assert_eq!(layout.slots.len(), 3);
        assert!(!layout.slots[0].from_right);
        assert!(layout.slots[1].from_right);
        assert!(!layout.slots[2].from_right);
        assert!(layout.slots[0].cy < layout.slots[1].cy);
        assert!(layout.slots[1].cy < layout.slots[2].cy);
        for (slot, &(cm, aspect, _)) in layout.slots.iter().zip(specs.iter()) {
            let ratio = slot.draw_thick / slot.draw_len;
            assert!((ratio - aspect).abs() < 0.01, "aspect drifted for {cm}cm");
        }
    }

    #[test]
    fn left_to_right_keeps_all_items_on_left_and_scales_to_fit() {
        let specs = vec![(20.0, 0.30, false); 8];
        let outlines = vec![OutlineProfile::full(); specs.len()];
        let layout = crate::visualiser::packing::compute_horizontal_packed_layout(
            &specs, &outlines, 40.0, 800.0, 360.0, false,
        );
        assert_eq!(layout.slots.len(), 8);
        assert!(layout.slots.iter().all(|s| !s.from_right));
        let last = layout.slots.last().unwrap();
        assert!(last.cy + last.draw_thick * 0.5 <= 40.0 + 360.0 + 2.0);
    }
}
