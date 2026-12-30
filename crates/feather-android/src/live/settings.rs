use super::{widgets, Live};
use crate::{
    chat::{MUTED, PANEL},
    rich::{bold, CORAL, SKY, TEXT},
};
use egui::{vec2, Align2, FontId, RichText, ScrollArea, Sense, Ui};
use fchat_core::{ChatSession, ConnectionStatus};

impl Live {
    pub(super) fn settings_screen(
        &mut self,
        ui: &mut Ui,
        chat: &ChatSession,
        settings: &mut fchat_storage::GeneralSettings,
    ) {
        if widgets::title(ui, "Settings", &chat.own_character, "Sign out") {
            self.logout = true;
            return;
        }
        ScrollArea::vertical()
            .id_salt("android-settings")
            .min_scrolled_height(1.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(RichText::new("Data & Sync").font(bold(14.0)).color(MUTED));
                let sync_detail = self
                    .activity
                    .as_deref()
                    .unwrap_or("Pair devices and merge chat logs over local Wi-Fi");
                let sync_badge = if self.activity.is_some() {
                    "Active"
                } else {
                    "›"
                };
                if setting_card(ui, "Syncing", sync_detail, sync_badge, SKY) {
                    self.sync_requested = true;
                }

                ui.add_space(10.0);
                ui.label(
                    RichText::new("Chat image previews")
                        .font(bold(14.))
                        .color(MUTED),
                );
                for policy in fchat_storage::MediaEmbedPolicy::ALL {
                    if widgets::tab(ui, policy.label(), settings.media_embed_policy == policy)
                        && !self
                            .library
                            .edit(settings, |s| s.media_embed_policy = policy)
                    {
                        self.notice = "Could not save preview preferences.".into();
                    }
                }
                if !self.notice.is_empty() {
                    ui.colored_label(CORAL, &self.notice);
                }
                ui.add_space(8.);
                ui.label(RichText::new("Account").font(bold(14.0)).color(MUTED));
                let conn = match &chat.status {
                    ConnectionStatus::Connected => {
                        format!("Connected · {} online", chat.online_count)
                    }
                    ConnectionStatus::Connecting => "Connecting…".into(),
                    ConnectionStatus::Reconnecting { .. } => {
                        format!("Reconnecting in {}s", chat.reconnect_remaining_secs())
                    }
                    ConnectionStatus::Disconnected => "Disconnected".into(),
                    ConnectionStatus::FatalError(_) => "Connection failed".into(),
                };
                setting_card(ui, &chat.own_character, &conn, "", MUTED);

                ui.add_space(8.0);
                if self.character_count > 1
                    && ui
                        .add_sized(
                            [ui.available_width(), 48.0],
                            egui::Button::new(
                                RichText::new(format!("Disconnect {}", chat.own_character))
                                    .font(bold(15.0))
                                    .color(SKY),
                            )
                            .fill(PANEL)
                            .corner_radius(12),
                        )
                        .clicked()
                {
                    self.disconnect_character = true;
                }
                if ui
                    .add_sized(
                        [ui.available_width(), 48.0],
                        egui::Button::new(
                            RichText::new(if self.character_count > 1 {
                                "Sign out all characters"
                            } else {
                                "Sign out"
                            })
                            .font(bold(15.0))
                            .color(CORAL),
                        )
                        .fill(PANEL)
                        .corner_radius(12),
                    )
                    .clicked()
                {
                    self.logout = true;
                }
            });
    }
}

fn setting_card(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    trailing: &str,
    accent: egui::Color32,
) -> bool {
    let sense = if trailing.is_empty() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, 14, PANEL);
        let right_edge = if trailing.is_empty() {
            rect.right() - 14.0
        } else {
            let badge = p.text(
                rect.right_center() - vec2(14.0, 0.0),
                Align2::RIGHT_CENTER,
                trailing,
                bold(16.0),
                accent,
            );
            badge.left() - 10.0
        };
        let width = (right_edge - rect.left() - 14.0).max(1.0);
        let left = rect.left() + 14.0;
        widgets::line(
            ui,
            egui::Rect::from_min_size(egui::pos2(left, rect.top() + 10.0), vec2(width, 22.0)),
            title,
            bold(16.0),
            TEXT,
        );
        widgets::line(
            ui,
            egui::Rect::from_min_size(egui::pos2(left, rect.top() + 34.0), vec2(width, 20.0)),
            subtitle,
            FontId::proportional(13.0),
            MUTED,
        );
    }
    !trailing.is_empty() && resp.clicked()
}
