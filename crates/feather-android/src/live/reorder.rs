use super::conv_menu::ConvMenu;
use crate::{
    chat::NAVY,
    rich::{bold, SKY, TEXT},
};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Stroke, Ui};
use std::time::{Duration, Instant};

const ARM_MS: u64 = 280;
const AUTO_MENU_MS: u64 = 450;
const MOVE_SLOP: f32 = 12.0;

pub(super) enum HoldOutcome {
    None,
    OpenMenu(ConvMenu),
    Reorder {
        is_private: bool,
        from_key: String,
        to_key: String,
        insert_after: bool,
    },
}

enum State {
    Idle,
    Pending {
        menu: ConvMenu,
        start: Pos2,
        since: Instant,
    },
    Armed {
        menu: ConvMenu,
        start: Pos2,
        armed_at: Instant,
    },
    Dragging {
        menu: ConvMenu,
        pointer: Pos2,
    },
}

pub(super) struct HoldTracker {
    state: State,
    pub suppress_click: bool,
    rows: Vec<(bool, String, Rect)>,
}

impl Default for HoldTracker {
    fn default() -> Self {
        Self {
            state: State::Idle,
            suppress_click: false,
            rows: Vec::new(),
        }
    }
}

impl HoldTracker {
    pub(super) fn begin_frame(&mut self) {
        self.rows.clear();
    }

    pub(super) fn is_scroll_locked(&self) -> bool {
        matches!(self.state, State::Armed { .. } | State::Dragging { .. })
    }

    pub(super) fn active_key(&self) -> Option<&str> {
        match &self.state {
            State::Armed { menu, .. } | State::Dragging { menu, .. } => Some(&menu.key),
            _ => None,
        }
    }

    pub(super) fn is_dragging(&self) -> bool {
        matches!(self.state, State::Dragging { .. })
    }

    pub(super) fn record_row(&mut self, is_private: bool, key: &str, rect: Rect) {
        self.rows.push((is_private, key.to_owned(), rect));
    }

    /// Observes a conversation row for right-click, hold-to-menu, or hold-and-drag reorder.
    pub(super) fn observe(
        &mut self,
        ui: &Ui,
        resp: &egui::Response,
        menu: ConvMenu,
    ) -> Option<ConvMenu> {
        if resp.secondary_clicked() {
            self.state = State::Idle;
            self.suppress_click = true;
            return Some(menu);
        }
        if resp.is_pointer_button_down_on() && matches!(self.state, State::Idle) {
            let pos = ui
                .input(|i| i.pointer.interact_pos())
                .unwrap_or(resp.rect.center());
            self.state = State::Pending {
                menu,
                start: pos,
                since: Instant::now(),
            };
            ui.ctx().request_repaint_after(Duration::from_millis(ARM_MS));
        }
        None
    }

    /// Advances the hold/drag state machine, paints drop indicator + ghost card, and returns
    /// any completed menu or reorder outcome on this frame.
    pub(super) fn finish_frame(&mut self, ui: &Ui, viewport: Rect) -> HoldOutcome {
        let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        let mut outcome = HoldOutcome::None;

        match std::mem::replace(&mut self.state, State::Idle) {
            State::Idle => {
                if !down {
                    self.suppress_click = false;
                }
            }
            State::Pending { menu, start, since } => {
                if !down {
                    // Quick tap released before arming: allow normal click to open conversation.
                } else if let Some(now_pos) = pos {
                    if now_pos.distance(start) > MOVE_SLOP {
                        // Immediate movement: let ScrollArea scroll normally.
                    } else if since.elapsed() >= Duration::from_millis(ARM_MS) {
                        self.suppress_click = true;
                        self.state = State::Armed {
                            menu,
                            start: now_pos,
                            armed_at: Instant::now(),
                        };
                        ui.ctx()
                            .request_repaint_after(Duration::from_millis(AUTO_MENU_MS));
                    } else {
                        let rem = Duration::from_millis(ARM_MS)
                            .saturating_sub(since.elapsed())
                            .max(Duration::from_millis(16));
                        ui.ctx().request_repaint_after(rem);
                        self.state = State::Pending { menu, start, since };
                    }
                } else {
                    self.state = State::Pending { menu, start, since };
                }
            }
            State::Armed {
                menu,
                start,
                armed_at,
            } => {
                self.suppress_click = true;
                if !down {
                    outcome = HoldOutcome::OpenMenu(menu);
                } else if let Some(now_pos) = pos {
                    if now_pos.distance(start) > MOVE_SLOP {
                        self.state = State::Dragging {
                            menu,
                            pointer: now_pos,
                        };
                        ui.ctx().request_repaint();
                    } else if armed_at.elapsed() >= Duration::from_millis(AUTO_MENU_MS) {
                        outcome = HoldOutcome::OpenMenu(menu);
                    } else {
                        let rem = Duration::from_millis(AUTO_MENU_MS)
                            .saturating_sub(armed_at.elapsed())
                            .max(Duration::from_millis(16));
                        ui.ctx().request_repaint_after(rem);
                        self.state = State::Armed {
                            menu,
                            start,
                            armed_at,
                        };
                    }
                } else {
                    self.state = State::Armed {
                        menu,
                        start,
                        armed_at,
                    };
                }
            }
            State::Dragging { menu, pointer } => {
                self.suppress_click = true;
                let current = pos.unwrap_or(pointer);
                let target = self.drop_target(menu.is_private, &menu.key, current.y);
                if down {
                    if let Some((_, rect, insert_after)) = &target {
                        paint_drop_indicator(ui, viewport, *rect, *insert_after);
                    }
                    paint_ghost_pill(ui, viewport, current, &menu.name);
                    self.state = State::Dragging {
                        menu,
                        pointer: current,
                    };
                } else if let Some((to_key, _, insert_after)) = target {
                    if to_key != menu.key {
                        outcome = HoldOutcome::Reorder {
                            is_private: menu.is_private,
                            from_key: menu.key,
                            to_key,
                            insert_after,
                        };
                    }
                }
            }
        }
        outcome
    }

    fn drop_target(&self, is_private: bool, from_key: &str, y: f32) -> Option<(String, Rect, bool)> {
        let mut best: Option<(f32, String, Rect, bool)> = None;
        for (row_private, key, rect) in &self.rows {
            if *row_private != is_private || key == from_key {
                continue;
            }
            let dist = (y - rect.center().y).abs();
            let insert_after = y >= rect.center().y;
            if best.as_ref().is_none_or(|(d, _, _, _)| dist < *d) {
                best = Some((dist, key.clone(), *rect, insert_after));
            }
        }
        best.map(|(_, key, rect, after)| (key, rect, after))
    }

    #[cfg(test)]
    pub(super) fn force_drag_for_test(&mut self, menu: ConvMenu, pointer: Pos2) {
        self.suppress_click = true;
        self.state = State::Dragging { menu, pointer };
    }
}

fn paint_drop_indicator(ui: &Ui, viewport: Rect, rect: Rect, insert_after: bool) {
    let y = if insert_after {
        rect.bottom()
    } else {
        rect.top()
    }
    .clamp(viewport.top() + 2.0, viewport.bottom() - 2.0);
    let left = viewport.left() + 8.0;
    let right = viewport.right() - 8.0;
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("reorder-indicator"),
    ));
    painter.line_segment([pos2(left, y), pos2(right, y)], Stroke::new(2.5_f32, SKY));
    painter.circle_filled(pos2(left, y), 4.0, SKY);
    painter.circle_filled(pos2(right, y), 4.0, SKY);
}

fn paint_ghost_pill(ui: &Ui, viewport: Rect, pointer: Pos2, name: &str) {
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("reorder-ghost"),
    ));
    let w = (viewport.width() - 24.0).clamp(160.0, 320.0);
    let y = pointer
        .y
        .clamp(viewport.top() + 24.0, viewport.bottom() - 24.0);
    let pill = Rect::from_center_size(pos2(viewport.center().x, y), vec2(w, 42.0));
    painter.rect(
        pill,
        12,
        NAVY.gamma_multiply(0.92),
        Stroke::new(1.5_f32, SKY),
        egui::StrokeKind::Inside,
    );
    painter.text(
        pill.center(),
        Align2::CENTER_CENTER,
        name,
        bold(15.0),
        Color32::from_rgba_unmultiplied(TEXT.r(), TEXT.g(), TEXT.b(), 235),
    );
}

pub(super) fn paint_lifted_highlight(ui: &Ui, rect: Rect, dragging: bool) {
    let (fill, stroke) = if dragging {
        (
            Color32::from_rgba_unmultiplied(NAVY.r(), NAVY.g(), NAVY.b(), 145),
            Stroke::new(1.5_f32, SKY.gamma_multiply(0.65)),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(SKY.r(), SKY.g(), SKY.b(), 36),
            Stroke::new(2.0_f32, SKY),
        )
    };
    ui.painter()
        .rect(rect, 12, fill, stroke, egui::StrokeKind::Inside);
}
