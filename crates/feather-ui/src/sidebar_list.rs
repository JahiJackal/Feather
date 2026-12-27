//! Sidebar conversation list cards (Private Messages & Channels) with drag-and-drop reordering.

mod awaiting_reply;
mod channel;
mod private;
mod style;

pub use channel::{render_channel_row, ChannelRowEvent};
pub use private::{render_pm_card, PmRowEvent};
pub(crate) use style::{notification_badge, RowStyle};

use crate::theme::ThemePalette;
use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};

const DRAG_STATE_ID: &str = "fchat_rs_sidebar_drag_state";
const DRAG_ACTIVATE_DIST: f32 = 5.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarDragKind {
    /// `None` = ungrouped PMs, `Some(group_id)` = PMs inside that folder.
    Private(Option<String>),
    /// Reordering PM folders themselves.
    PrivateFolder,
    /// `None` = ungrouped channels, `Some(group_id)` = channels inside that folder.
    Channel(Option<String>),
    /// Reordering channel folders themselves.
    ChannelFolder,
}

#[derive(Debug, Clone)]
struct SidebarDragState {
    kind: SidebarDragKind,
    source_key: String,
    label: String,
    origin: Pos2,
    active: bool,
}

#[derive(Debug, Clone)]
pub enum SidebarReorderOp {
    Reorder {
        kind: SidebarDragKind,
        from_key: String,
        to_key: String,
        insert_after: bool,
        target_group: Option<String>,
    },
    MoveIntoFolder {
        is_pm: bool,
        from_key: String,
        folder_id: String,
    },
}

#[derive(Debug, Clone)]
enum HoveredDrop {
    Reorder {
        to_key: String,
        insert_after: bool,
        target_group: Option<String>,
    },
    IntoFolder {
        folder_id: String,
    },
}

/// Frame-scoped drag-and-drop tracker for the left sidebar's PM and Channel lists.
pub struct SidebarDragTracker {
    state: Option<SidebarDragState>,
    hovered_drop: Option<HoveredDrop>,
    pointer_pos: Option<Pos2>,
    primary_down: bool,
    escape_pressed: bool,
}

impl SidebarDragTracker {
    pub fn begin(ctx: &egui::Context) -> Self {
        let mut state: Option<SidebarDragState> =
            ctx.data(|d| d.get_temp::<SidebarDragState>(egui::Id::new(DRAG_STATE_ID)));
        let (pointer_pos, primary_down, escape_pressed) = ctx.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if escape_pressed {
            state = None;
        }
        if let (Some(st), Some(pos)) = (state.as_mut(), pointer_pos) {
            if !st.active && pos.distance(st.origin) >= DRAG_ACTIVATE_DIST {
                st.active = true;
            }
        }
        Self {
            state,
            hovered_drop: None,
            pointer_pos,
            primary_down,
            escape_pressed,
        }
    }

    pub fn is_dragging(&self) -> bool {
        self.state.as_ref().is_some_and(|s| s.active)
    }

    pub fn is_dragging_source(&self, kind: &SidebarDragKind, key: &str) -> bool {
        self.state
            .as_ref()
            .is_some_and(|s| s.active && &s.kind == kind && s.source_key == key)
    }

    /// Observe a row's pointer interaction & rect. Returns `Some(insert_after)` if this row is the
    /// active drop target right now (so the caller can paint the insertion indicator).
    pub fn track_row(
        &mut self,
        kind: SidebarDragKind,
        key: &str,
        label: &str,
        row_rect: Rect,
        row_resp: &egui::Response,
        sub_button_down: bool,
    ) -> Option<bool> {
        // Start tracking a potential drag when the user presses & begins dragging the row body
        if self.state.is_none()
            && !sub_button_down
            && row_resp.drag_started_by(egui::PointerButton::Primary)
        {
            if let Some(pos) = self.pointer_pos {
                self.state = Some(SidebarDragState {
                    kind: kind.clone(),
                    source_key: key.to_string(),
                    label: label.to_string(),
                    origin: pos,
                    active: false,
                });
            }
        }

        let Some(st) = &self.state else {
            return None;
        };
        if !st.active || st.source_key == key {
            return None;
        }
        let compatible = matches!(
            (&st.kind, &kind),
            (SidebarDragKind::Private(_), SidebarDragKind::Private(_))
                | (SidebarDragKind::PrivateFolder, SidebarDragKind::PrivateFolder)
                | (SidebarDragKind::Channel(_), SidebarDragKind::Channel(_))
                | (SidebarDragKind::ChannelFolder, SidebarDragKind::ChannelFolder)
        );
        if !compatible {
            return None;
        }
        let target_group = match &kind {
            SidebarDragKind::Private(g) | SidebarDragKind::Channel(g) => g.clone(),
            SidebarDragKind::PrivateFolder | SidebarDragKind::ChannelFolder => None,
        };
        let pos = self.pointer_pos?;
        // Slightly expanded vertical hit zone (covers the 3px gap between cards cleanly)
        let hit_rect = row_rect.expand2(Vec2::new(2.0, 2.5));
        if hit_rect.contains(pos) {
            let insert_after = pos.y >= row_rect.center().y;
            self.hovered_drop = Some(HoveredDrop::Reorder {
                to_key: key.to_string(),
                insert_after,
                target_group,
            });
            return Some(insert_after);
        }
        None
    }

    /// Check if an actively dragged conversation (PM or Channel) is hovering over a compatible
    /// folder header. Returns `true` when the folder header should highlight as a drop target.
    pub fn track_folder_drop(&mut self, is_pm: bool, folder_id: &str, row_rect: Rect) -> bool {
        let Some(st) = &self.state else {
            return false;
        };
        if !st.active {
            return false;
        }
        let already_in_folder = match (&st.kind, is_pm) {
            (SidebarDragKind::Private(src_grp), true) => src_grp.as_deref() == Some(folder_id),
            (SidebarDragKind::Channel(src_grp), false) => src_grp.as_deref() == Some(folder_id),
            _ => return false,
        };
        if already_in_folder {
            return false;
        }
        let Some(pos) = self.pointer_pos else {
            return false;
        };
        let hit_rect = row_rect.expand2(Vec2::new(2.0, 2.0));
        if hit_rect.contains(pos) {
            self.hovered_drop = Some(HoveredDrop::IntoFolder {
                folder_id: folder_id.to_string(),
            });
            return true;
        }
        false
    }

    /// Finish the frame: paint the floating drag ghost pill, persist or clear drag state, and
    /// return a `SidebarReorderOp` if the user just released on a valid drop target.
    pub fn finish(self, ctx: &egui::Context, palette: &ThemePalette) -> Option<SidebarReorderOp> {
        let mut op = None;
        if let Some(st) = self.state {
            if self.escape_pressed {
                ctx.data_mut(|d| d.remove::<SidebarDragState>(egui::Id::new(DRAG_STATE_ID)));
                return None;
            }
            if !self.primary_down {
                if st.active {
                    match self.hovered_drop {
                        Some(HoveredDrop::Reorder {
                            to_key,
                            insert_after,
                            target_group,
                        }) if to_key != st.source_key => {
                            op = Some(SidebarReorderOp::Reorder {
                                kind: st.kind,
                                from_key: st.source_key,
                                to_key,
                                insert_after,
                                target_group,
                            });
                        }
                        Some(HoveredDrop::IntoFolder { folder_id }) => {
                            let is_pm = matches!(st.kind, SidebarDragKind::Private(_));
                            op = Some(SidebarReorderOp::MoveIntoFolder {
                                is_pm,
                                from_key: st.source_key,
                                folder_id,
                            });
                        }
                        _ => {}
                    }
                }
                ctx.data_mut(|d| d.remove::<SidebarDragState>(egui::Id::new(DRAG_STATE_ID)));
            } else {
                if st.active {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    if let Some(pos) = self.pointer_pos {
                        egui::Area::new(egui::Id::new("fchat_rs_sidebar_drag_ghost"))
                            .order(egui::Order::Tooltip)
                            .interactable(false)
                            .fixed_pos(pos + Vec2::new(14.0, 10.0))
                            .show(ctx, |ui| {
                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(
                                        palette.panel_bg.r(),
                                        palette.panel_bg.g(),
                                        palette.panel_bg.b(),
                                        235,
                                    ))
                                    .stroke(Stroke::new(1.2_f32, palette.accent))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(format!("↕ {}", st.label))
                                                .small()
                                                .strong()
                                                .color(palette.text_primary),
                                        );
                                    });
                            });
                    }
                }
                ctx.data_mut(|d| d.insert_temp(egui::Id::new(DRAG_STATE_ID), st));
            }
        }
        op
    }
}

pub(crate) fn paint_drop_indicator(painter: &egui::Painter, row_rect: Rect, insert_after: bool, col: Color32) {
    let y = if insert_after {
        row_rect.max.y + 1.5
    } else {
        row_rect.min.y - 1.5
    };
    let left = egui::pos2(row_rect.min.x + 2.0, y);
    let right = egui::pos2(row_rect.max.x - 2.0, y);
    painter.line_segment([left, right], Stroke::new(2.5_f32, col));
    painter.circle_filled(left, 3.2, col);
    painter.circle_filled(right, 3.2, col);
}

pub(crate) fn cancel_drag(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<SidebarDragState>(egui::Id::new(DRAG_STATE_ID)));
}
