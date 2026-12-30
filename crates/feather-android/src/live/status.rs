use super::{widgets, Live, Screen};
use crate::{
    chat::{MUTED, NAVY, PANEL},
    input::{Field, Prompt},
    rich::{bold, AMBER, CORAL, SKY, TEXT},
};
use egui::{vec2, Color32, FontId, RichText, ScrollArea, Sense, Ui};
use fchat_core::{ChatSession, ConnectionStatus};
use fchat_protocol::{ClientCommand, Status};

const MAX_HISTORY: usize = 25;

#[derive(Clone, Default)]
pub(super) struct StatusEditor {
    pub status: Status,
    pub message: String,
}

pub(super) fn status_color(status: Status) -> Color32 {
    match status {
        Status::Online | Status::Looking | Status::Crown => widgets::MINT,
        Status::Away | Status::Idle | Status::Busy => AMBER,
        Status::Dnd => CORAL,
        Status::Offline => MUTED,
    }
}

pub(super) fn short_status(status: Status) -> &'static str {
    match status {
        Status::Dnd => "DND",
        other => other.display_name(),
    }
}

impl Live {
    pub(super) fn open_status(&mut self, chat: &ChatSession) {
        self.status_editor = StatusEditor {
            status: if chat.own_status == Status::Offline {
                Status::Online
            } else {
                chat.own_status
            },
            message: chat.own_status_msg.clone(),
        };
        if self.screen != Screen::Status {
            self.push_nav(chat);
        }
        self.new_pm = false;
        self.notice.clear();
        self.screen = Screen::Status;
    }

    pub(super) fn apply_status(&mut self, chat: &mut ChatSession) {
        let status = self.status_editor.status;
        let msg = self.status_editor.message.trim().to_owned();
        if chat.status == ConnectionStatus::Connected {
            chat.send_protocol(ClientCommand::Sta {
                status,
                statusmsg: msg.clone(),
            });
        }
        chat.own_status = status;
        chat.own_status_msg = msg.clone();
        if !msg.is_empty() {
            chat.record_eicons(&msg);
            let history = &mut chat.char_settings.status_history;
            history.retain(|s| s != &msg);
            history.insert(0, msg);
            history.truncate(MAX_HISTORY);
            chat.save_char_settings();
        }
        self.screen = Screen::Chats;
    }

    pub(super) fn toggle_status_pin(&mut self, chat: &mut ChatSession) {
        let msg = self.status_editor.message.trim().to_owned();
        if msg.is_empty() {
            return;
        }
        let pins = &mut chat.char_settings.status_pins;
        if pins.iter().any(|p| p == &msg) {
            pins.retain(|p| p != &msg);
        } else {
            pins.insert(0, msg);
        }
        chat.save_char_settings();
    }

    pub(super) fn status_screen(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &fchat_storage::GeneralSettings,
    ) -> Option<Field> {
        if widgets::title(ui, "Status", &chat.own_character, "Back") {
            let ctx = ui.ctx().clone();
            self.go_back(chat, &ctx);
            return None;
        }
        let mut save = false;
        let mut toggle_pin = false;
        let chosen = self.status_editor.status;
        ui.columns(3, |cols| {
            for (col, status) in
                cols.iter_mut()
                    .zip([Status::Online, Status::Looking, Status::Away])
            {
                if status_chip(col, status, chosen == status) {
                    self.status_editor.status = status;
                }
            }
        });
        ui.columns(2, |cols| {
            for (col, status) in cols.iter_mut().zip([Status::Busy, Status::Dnd]) {
                if status_chip(col, status, chosen == status) {
                    self.status_editor.status = status;
                }
            }
        });

        let mut field = Prompt::StatusMessage(self.status_editor.message.clone()).place(ui);
        crate::eicons::suggest(
            ui,
            &mut self.media,
            &chat.char_settings,
            settings,
            &mut field,
        );
        if let Some((text, _)) = &field.choice {
            self.status_editor.message = text.clone();
        }

        let trimmed = self.status_editor.message.trim();
        let is_pinned =
            !trimmed.is_empty() && chat.char_settings.status_pins.iter().any(|p| p == trimmed);
        ui.horizontal(|ui| {
            let pin_label = if is_pinned { "Unpin" } else { "Pin" };
            if ui
                .add_enabled(
                    !trimmed.is_empty(),
                    egui::Button::new(RichText::new(pin_label).font(bold(15.0)).color(SKY))
                        .min_size(vec2(78.0, 44.0))
                        .fill(PANEL)
                        .corner_radius(12),
                )
                .clicked()
            {
                toggle_pin = true;
            }
            if ui
                .add_sized(
                    [ui.available_width(), 44.0],
                    egui::Button::new(RichText::new("Update status").font(bold(15.0)).color(NAVY))
                        .fill(SKY)
                        .corner_radius(12),
                )
                .clicked()
            {
                save = true;
            }
        });

        let mut picked = None;
        ScrollArea::vertical()
            .id_salt("status-presets")
            .min_scrolled_height(1.0)
            .show(ui, |ui| {
                for (heading, items) in [
                    ("Pinned statuses", &chat.char_settings.status_pins),
                    ("Recent statuses", &chat.char_settings.status_history),
                ] {
                    if items.is_empty() {
                        continue;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(heading).font(bold(14.0)).color(MUTED));
                    for entry in items {
                        let preview = fchat_bbcode::strip_bbcode_for_notification(entry);
                        let (rect, resp) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                        if ui.is_rect_visible(rect) {
                            ui.painter().rect_filled(rect, 10, PANEL);
                            widgets::line(
                                ui,
                                rect.shrink2(vec2(12.0, 4.0)),
                                if preview.is_empty() { entry } else { &preview },
                                FontId::proportional(14.0),
                                TEXT,
                            );
                        }
                        if resp.clicked() {
                            picked = Some(entry.clone());
                        }
                    }
                }
            });
        if let Some(entry) = picked {
            self.status_editor.message = entry;
        }
        if toggle_pin {
            self.toggle_status_pin(chat);
        }
        if save {
            self.apply_status(chat);
            return None;
        }
        Some(field)
    }
}

fn status_chip(ui: &mut Ui, status: Status, selected: bool) -> bool {
    let dot = status_color(status);
    let fill = if selected {
        Color32::from_rgb(30, 67, 99)
    } else {
        PANEL
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let stroke = if selected {
            egui::Stroke::new(2.0_f32, SKY)
        } else {
            egui::Stroke::NONE
        };
        ui.painter()
            .rect(rect, 12, fill, stroke, egui::StrokeKind::Inside);
        ui.painter()
            .circle_filled(rect.left_center() + vec2(16.0, 0.0), 5.0, dot);
        widgets::line(
            ui,
            egui::Rect::from_min_max(rect.left_top() + vec2(28.0, 0.0), rect.right_bottom()),
            short_status(status),
            bold(14.0),
            TEXT,
        );
    }
    resp.clicked()
}
