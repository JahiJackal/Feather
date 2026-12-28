//! Stage hover highlight and one-click remove (`×`) interaction for the Measurement Visualiser.

use super::stage::VisualizeMode;
use super::{ItemRef, VisualizeState};
use crate::theme::ThemePalette;
use egui::{Color32, CursorIcon, Painter, Pos2, Rect, Response, Stroke, Vec2};

const REMOVE_BTN_RADIUS: f32 = 10.0;
const TOP_BAR_CLEARANCE: f32 = 44.0;

/// Pick the topmost/most specific stage item containing `pos`.
/// When hit-rects overlap (e.g. a small object beside a large one), prefer the smaller rect.
pub(crate) fn hit_test_stage(hit_rects: &[Rect], pos: Pos2) -> Option<usize> {
    hit_rects
        .iter()
        .enumerate()
        .filter(|(_, r)| r.contains(pos))
        .min_by(|(_, a), (_, b)| a.area().total_cmp(&b.area()))
        .map(|(idx, _)| idx)
}

/// Compute the circular `×` button rect anchored to the top-right of `item_rect`,
/// clamped within the interactive area of `stage_rect` (below the top toolbar).
pub(crate) fn remove_button_rect(item_rect: Rect, stage_rect: Rect) -> Rect {
    let min_x = stage_rect.min.x + 8.0 + REMOVE_BTN_RADIUS;
    let max_x = (stage_rect.max.x - 8.0 - REMOVE_BTN_RADIUS).max(min_x);
    let min_y = stage_rect.min.y + TOP_BAR_CLEARANCE + REMOVE_BTN_RADIUS;
    let max_y = (stage_rect.max.y - 8.0 - REMOVE_BTN_RADIUS).max(min_y);

    let visible = item_rect.intersect(stage_rect);
    let anchor = if visible.is_positive() {
        visible
    } else {
        item_rect
    };

    let pref_x = if anchor.width() >= REMOVE_BTN_RADIUS * 2.0 + 4.0 {
        anchor.max.x - REMOVE_BTN_RADIUS - 2.0
    } else {
        anchor.center().x
    };
    let pref_y = if anchor.height() >= REMOVE_BTN_RADIUS * 2.0 + 4.0 {
        anchor.min.y + REMOVE_BTN_RADIUS + 2.0
    } else {
        anchor.center().y
    };
    let cx = pref_x.clamp(min_x, max_x);
    let cy = pref_y.clamp(min_y, max_y);
    Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(REMOVE_BTN_RADIUS * 2.0))
}

#[derive(Clone)]
enum RemovableTarget {
    StageItem(ItemRef),
    VolumeInput(usize),
}

fn removable_for_index(
    vis: &VisualizeState,
    ids: &[ItemRef],
    idx: usize,
) -> Option<RemovableTarget> {
    if vis.mode == VisualizeMode::Volume {
        if idx > 0 && idx - 1 < vis.volume_inputs.len() {
            Some(RemovableTarget::VolumeInput(idx - 1))
        } else {
            None
        }
    } else {
        match ids.get(idx) {
            Some(item) if !matches!(item, ItemRef::Target) => {
                Some(RemovableTarget::StageItem(item.clone()))
            }
            _ => None,
        }
    }
}

/// Paint hover highlight + one-click `×` remove badge on the stage and handle stage clicks.
#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_stage_hover_and_click(
    ctx: &egui::Context,
    painter: &Painter,
    stage_rect: Rect,
    stage_resp: &Response,
    hit_rects: &[Rect],
    ids: &[ItemRef],
    vis: &mut VisualizeState,
    palette: &ThemePalette,
) {
    let hover_pos = if stage_resp.hovered() && !stage_resp.dragged() {
        ctx.input(|i| i.pointer.hover_pos())
    } else {
        None
    };

    let hovered_idx = hover_pos.and_then(|pos| hit_test_stage(hit_rects, pos));
    let mut hovered_remove: Option<(Rect, RemovableTarget)> = None;

    if let (Some(idx), Some(pos)) = (hovered_idx, hover_pos) {
        let hit_rect = hit_rects[idx];
        let is_selected = ids
            .get(idx)
            .is_some_and(|id| vis.selected.as_ref() == Some(id));

        let highlight_rect = hit_rect.intersect(stage_rect.shrink(2.0));
        if highlight_rect.is_positive() {
            let accent = palette.accent;
            let fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 16);
            let stroke = if is_selected {
                Stroke::NONE
            } else {
                Stroke::new(
                    1.5_f32,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
                )
            };
            painter.rect(
                highlight_rect,
                7.0,
                fill,
                stroke,
                egui::StrokeKind::Inside,
            );
        }

        if let Some(target) = removable_for_index(vis, ids, idx) {
            let btn_rect = remove_button_rect(hit_rect, stage_rect);
            let btn_hovered = btn_rect.contains(pos);
            let center = btn_rect.center();

            painter.circle_filled(
                center + Vec2::new(0.0, 1.0),
                REMOVE_BTN_RADIUS,
                Color32::from_black_alpha(65),
            );
            let bg = if btn_hovered {
                Color32::from_rgb(220, 72, 72)
            } else {
                Color32::from_rgba_unmultiplied(28, 32, 40, 215)
            };
            let border = Color32::from_white_alpha(if btn_hovered { 180 } else { 90 });
            painter.circle(
                center,
                REMOVE_BTN_RADIUS,
                bg,
                Stroke::new(1.0_f32, border),
            );

            let arm = 3.8_f32;
            let x_stroke = Stroke::new(1.75_f32, Color32::WHITE);
            painter.line_segment(
                [center + Vec2::new(-arm, -arm), center + Vec2::new(arm, arm)],
                x_stroke,
            );
            painter.line_segment(
                [center + Vec2::new(arm, -arm), center + Vec2::new(-arm, arm)],
                x_stroke,
            );

            if btn_hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            hovered_remove = Some((btn_rect, target));
        }
    }

    if stage_resp.clicked() {
        if let Some(click_pos) = stage_resp.interact_pointer_pos() {
            if let Some((btn_rect, target)) = hovered_remove {
                if btn_rect.contains(click_pos) {
                    match target {
                        RemovableTarget::StageItem(item) => vis.remove_item(&item),
                        RemovableTarget::VolumeInput(vidx) => {
                            if vidx < vis.volume_inputs.len() {
                                vis.volume_inputs.remove(vidx);
                            }
                        }
                    }
                    return;
                }
            }
            let hit = hit_test_stage(hit_rects, click_pos);
            vis.selected = hit.and_then(|i| ids.get(i).cloned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_prefers_smaller_overlapping_rect() {
        let big = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(200.0, 200.0));
        let small = Rect::from_min_max(Pos2::new(50.0, 50.0), Pos2::new(90.0, 120.0));
        assert_eq!(hit_test_stage(&[big, small], Pos2::new(60.0, 80.0)), Some(1));
        assert_eq!(hit_test_stage(&[big, small], Pos2::new(10.0, 10.0)), Some(0));
        assert_eq!(hit_test_stage(&[big, small], Pos2::new(300.0, 300.0)), None);
    }

    #[test]
    fn remove_button_clamps_inside_stage_below_top_bar() {
        let stage = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 600.0));
        // Item extends above the top bar and off the right edge (e.g. when zoomed).
        let item = Rect::from_min_max(Pos2::new(700.0, -50.0), Pos2::new(950.0, 500.0));
        let btn = remove_button_rect(item, stage);
        assert!(btn.min.y >= stage.min.y + TOP_BAR_CLEARANCE);
        assert!(btn.max.x <= stage.max.x - 8.0 + 0.01);
        assert!(btn.min.x >= stage.min.x + 8.0 - 0.01);
        assert!(btn.max.y <= stage.max.y - 8.0 + 0.01);
    }
}
