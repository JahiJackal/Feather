//! Drag-and-drop reordering for pinned eicons in the EIcon Picker.

use crate::media::ImageCache;
use crate::theme::ThemePalette;
use egui::{Color32, Context, CursorIcon, Id, LayerId, Order, PointerButton, Rect, Stroke, Vec2};
use fchat_protocol::eicon_url;

const DRAG_STATE_ID: &str = "feather_eicon_pin_drag";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ReorderScope {
    CharPins,
    GlobalPins,
    Category(String),
}

impl ReorderScope {
    fn matches_view(&self, active_category: Option<&str>) -> bool {
        match (self, active_category) {
            (Self::CharPins | Self::GlobalPins, None) => true,
            (Self::Category(name), Some(active)) => name == active,
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct ActivePinDrag {
    pub(super) name: String,
    pub(super) scope: ReorderScope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PinReorder {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) insert_after: bool,
    pub(super) scope: ReorderScope,
}

pub(super) struct DragTracker {
    pub(super) active: Option<ActivePinDrag>,
    pub(super) drop_target: Option<(String, bool)>,
    started_this_frame: bool,
}

impl DragTracker {
    pub(super) fn begin(ctx: &Context, enabled: bool, active_category: Option<&str>) -> Self {
        let active = if enabled {
            let existing = ctx.data(|d| d.get_temp::<ActivePinDrag>(Id::new(DRAG_STATE_ID)));
            match existing {
                Some(drag) if drag.scope.matches_view(active_category) => Some(drag),
                Some(_) => {
                    ctx.data_mut(|d| d.remove::<ActivePinDrag>(Id::new(DRAG_STATE_ID)));
                    None
                }
                None => None,
            }
        } else {
            ctx.data_mut(|d| d.remove::<ActivePinDrag>(Id::new(DRAG_STATE_ID)));
            None
        };
        Self {
            active,
            drop_target: None,
            started_this_frame: false,
        }
    }

    pub(super) fn handle_tile(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        resp: &egui::Response,
        name: &str,
        scope: ReorderScope,
        palette: &ThemePalette,
    ) {
        if resp.drag_started_by(PointerButton::Primary) {
            let state = ActivePinDrag {
                name: name.to_string(),
                scope: scope.clone(),
            };
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new(DRAG_STATE_ID), state.clone()));
            self.active = Some(state);
            self.started_this_frame = true;
        }

        let Some(drag) = &self.active else {
            return;
        };

        if drag.scope == scope && drag.name.eq_ignore_ascii_case(name) {
            // Dim the source slot while it's being dragged.
            ui.painter()
                .rect_filled(rect, 2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 125));
            ui.painter().rect_stroke(
                rect,
                2.0,
                Stroke::new(1.5_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
            return;
        }

        if drag.scope != scope {
            return;
        }

        let pointer = ui.ctx().pointer_interact_pos();
        if let Some(pos) = pointer {
            // Expand horizontal hit slightly across the gap so hovering between tiles still snaps cleanly.
            let hit_rect = rect.expand2(Vec2::new(4.0, 3.0));
            if hit_rect.contains(pos) {
                let insert_after = pos.x >= rect.center().x;
                let bar_x = if insert_after {
                    rect.right() + 1.5
                } else {
                    rect.left() - 1.5
                };
                ui.painter().line_segment(
                    [egui::pos2(bar_x, rect.top()), egui::pos2(bar_x, rect.bottom())],
                    Stroke::new(3.0_f32, palette.accent),
                );
                self.drop_target = Some((name.to_string(), insert_after));
            }
        }
    }

    pub(super) fn finish(
        self,
        ctx: &Context,
        animated: bool,
        palette: &ThemePalette,
        images: &mut ImageCache,
    ) -> Option<PinReorder> {
        let drag = self.active?;
        let primary_down = ctx.input(|i| i.pointer.primary_down());

        if !primary_down && !self.started_this_frame {
            ctx.data_mut(|d| d.remove::<ActivePinDrag>(Id::new(DRAG_STATE_ID)));
            return self.drop_target.map(|(to, insert_after)| PinReorder {
                from: drag.name,
                to,
                insert_after,
                scope: drag.scope,
            });
        }

        ctx.set_cursor_icon(CursorIcon::Grabbing);
        if let Some(pos) = ctx.pointer_interact_pos() {
            let ghost = Rect::from_center_size(pos, Vec2::splat(46.0));
            let painter = ctx.layer_painter(LayerId::new(
                Order::Tooltip,
                Id::new("feather_eicon_pin_drag_ghost"),
            ));
            let url = eicon_url(&drag.name, animated);
            if let Some(tex) = images.get_or_load(ctx, &url) {
                painter.image(
                    tex.id(),
                    ghost,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                );
            } else {
                painter.rect_filled(ghost, 4.0, palette.sidebar_bg);
            }
            painter.rect_stroke(
                ghost,
                2.0,
                Stroke::new(2.0_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        None
    }
}

/// Move `from` before or after `to` in `list` (case-insensitive). Returns `true` if order changed.
pub(super) fn reorder_pin(
    list: &mut Vec<String>,
    from: &str,
    to: &str,
    insert_after: bool,
) -> bool {
    let Some(from_idx) = list.iter().position(|n| n.eq_ignore_ascii_case(from)) else {
        return false;
    };
    let Some(to_idx) = list.iter().position(|n| n.eq_ignore_ascii_case(to)) else {
        return false;
    };
    if from_idx == to_idx {
        return false;
    }
    let item = list.remove(from_idx);
    let Some(new_to_idx) = list.iter().position(|n| n.eq_ignore_ascii_case(to)) else {
        list.insert(from_idx.min(list.len()), item);
        return false;
    };
    let insert_idx = if insert_after {
        (new_to_idx + 1).min(list.len())
    } else {
        new_to_idx
    };
    list.insert(insert_idx, item);
    insert_idx != from_idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorder_pin_moves_before_and_after_and_ignores_noops() {
        let mut pins: Vec<String> = ["a", "b", "c", "d"].into_iter().map(String::from).collect();
        // Move "d" before "b" -> ["a", "d", "b", "c"]
        assert!(reorder_pin(&mut pins, "D", "b", false));
        assert_eq!(pins, vec!["a", "d", "b", "c"]);

        // Move "a" after "b" -> ["d", "b", "a", "c"]
        assert!(reorder_pin(&mut pins, "a", "B", true));
        assert_eq!(pins, vec!["d", "b", "a", "c"]);

        // Dropping "b" right after "d" is a no-op
        assert!(!reorder_pin(&mut pins, "b", "d", true));
        assert_eq!(pins, vec!["d", "b", "a", "c"]);

        // Dropping onto self is a no-op
        assert!(!reorder_pin(&mut pins, "a", "a", false));
    }

    #[test]
    fn dragging_pinned_tile_reorders_without_inserting() {
        use crate::chat::eicon_picker::show_eicon_picker;
        use crate::modals::{ActiveModal, ModalAction, ModalStates};
        use fchat_storage::{GeneralSettings, ThemeKind};

        let ctx = Context::default();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let dir = std::env::temp_dir().join(format!(
            "feather-eicon-reorder-{}",
            uuid::Uuid::new_v4()
        ));
        let mut images = ImageCache::new(
            reqwest::Client::new(),
            runtime.handle().clone(),
            dir.clone(),
        );
        let mut general = GeneralSettings::default();
        general.pinned_eicons = vec!["alpha".into(), "beta".into(), "gamma".into()];
        let mut modals = ModalStates::default();
        modals.active = ActiveModal::EIconPicker;
        modals.return_to_modal = Some(ActiveModal::StatusSwitcher);
        let mut actions = Vec::new();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 600.0));

        let mut run = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                show_eicon_picker(
                    ctx,
                    &mut modals,
                    None,
                    &mut general,
                    &palette,
                    &mut images,
                    &Default::default(),
                    false,
                    &mut actions,
                );
            })
        };

        // Warm up layout (2 frames so Window + ScrollArea settle), then locate tile rects.
        let _ = run(vec![]);
        let output = run(vec![]);
        fn collect_tiles(shape: &egui::Shape, out: &mut Vec<Rect>) {
            match shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - 50.0).abs() < 0.5
                        && (r.rect.height() - 50.0).abs() < 0.5 =>
                {
                    out.push(r.rect);
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        collect_tiles(s, out);
                    }
                }
                _ => {}
            }
        }
        let mut tile_rects = Vec::new();
        for s in &output.shapes {
            collect_tiles(&s.shape, &mut tile_rects);
        }
        tile_rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
        tile_rects.dedup_by(|a, b| (a.left() - b.left()).abs() < 1.0);
        assert_eq!(tile_rects.len(), 3, "expected 3 pinned tile rects");

        let from = tile_rects[0].center();
        let to = egui::pos2(tile_rects[2].right() - 8.0, tile_rects[2].center().y);

        // Press on tile 0, drag to right half of tile 2, and release.
        run(vec![
            egui::Event::PointerMoved(from),
            egui::Event::PointerButton {
                pos: from,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ]);
        run(vec![egui::Event::PointerMoved(to)]);
        run(vec![egui::Event::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }]);

        assert_eq!(general.pinned_eicons, vec!["beta", "gamma", "alpha"]);
        assert!(actions
            .iter()
            .any(|a| matches!(a, ModalAction::SaveGeneralSettings)));
        assert!(modals.status_msg_draft.is_empty());
        assert_eq!(modals.active, ActiveModal::EIconPicker);
        let _ = std::fs::remove_dir_all(dir);
    }
}
