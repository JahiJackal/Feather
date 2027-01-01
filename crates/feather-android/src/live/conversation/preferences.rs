use super::{widgets, Field, Live, Panel, Prompt, Tools};
use crate::{
    chat::{MUTED, PANEL},
    rich::{bold, CORAL, SKY, TEXT},
};
use egui::{vec2, RichText, ScrollArea, Ui};
use fchat_core::ChatSession;
use fchat_storage::{ConversationSettings, TriState};

impl Tools {
    pub(in crate::live) fn finish(&mut self, chat: &mut ChatSession, prompt: &Prompt, value: &str) {
        if self.key != chat.active_conversation().key {
            return;
        }
        match (self.panel, prompt) {
            (Panel::Chat, Prompt::Members { key, .. })
                if key == &self.key && self.drawer.visible() =>
            {
                if let Some(query) = value.strip_prefix('S') {
                    query.clone_into(&mut self.drawer.query);
                }
            }
            (
                Panel::Highlights { users },
                Prompt::Highlights {
                    key, users: target, ..
                },
            ) if key == &self.key && *target == users => {
                if let Some(text) = value.strip_prefix('D') {
                    text.clone_into(&mut self.highlights);
                } else if let Some(text) = value.strip_prefix('S') {
                    let preferences = chat
                        .char_settings
                        .conversation_settings
                        .entry(self.key.clone())
                        .or_default();
                    let list = if users {
                        &mut preferences.highlight_users
                    } else {
                        &mut preferences.highlight_words
                    };
                    *list = text
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect();
                    chat.save_char_settings();
                    self.panel = Panel::Settings;
                }
            }
            _ => {}
        }
    }

    fn edit(&mut self, users: bool, values: &[String]) {
        self.highlights = values.join(", ");
        self.panel = Panel::Highlights { users };
    }
}

fn choice(ui: &mut Ui, title: &str, current: &mut TriState, on: &str, off: &str) -> bool {
    let before = *current;
    ui.add_space(5.);
    ui.label(RichText::new(title).font(bold(15.)).color(TEXT));
    ui.columns(3, |cols| {
        for (col, (label, value)) in cols.iter_mut().zip([
            ("Default", TriState::Default),
            (on, TriState::True),
            (off, TriState::False),
        ]) {
            if widgets::tab(col, label, *current == value) {
                *current = value;
            }
        }
    });
    before != *current
}

fn toggle(ui: &mut Ui, label: &str, current: &mut bool) -> bool {
    let (rect, tap) = ui.allocate_exact_size(vec2(ui.available_width(), 48.), egui::Sense::click());
    if tap.clicked() {
        *current = !*current;
    }
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let center = rect.right_center() - vec2(33., 0.);
    p.rect_filled(
        egui::Rect::from_center_size(center, vec2(42., 24.)),
        12,
        if *current { SKY } else { MUTED },
    );
    p.circle_filled(
        center + vec2(if *current { 9. } else { -9. }, 0.),
        9.,
        crate::chat::NAVY,
    );
    let mut text = rect.shrink(11.);
    text.max.x -= 54.;
    widgets::line(ui, text, label, bold(15.), TEXT);
    tap.clicked()
}

impl Live {
    pub(super) fn preferences(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        channel: bool,
    ) -> Option<Field> {
        let tools = &mut self.tools;
        let name = &chat.active_conversation().name;
        if let Panel::Highlights { users } = tools.panel {
            let title = if users {
                "Highlight users"
            } else {
                "Highlight words"
            };
            if widgets::title(ui, title, name, "Cancel") {
                tools.panel = Panel::Settings;
                ui.ctx().request_repaint();
                return None;
            }
            let field = Prompt::Highlights {
                key: tools.key.clone(),
                users,
                text: tools.highlights.clone(),
            }
            .place(ui);
            ui.colored_label(
                MUTED,
                "Separate entries with commas. Save an empty list to clear it.",
            );
            return Some(field);
        }
        if widgets::title(ui, "Chat settings", name, "Done") {
            tools.panel = Panel::Chat;
            ui.ctx().request_repaint();
            return None;
        }

        // Read the current values each frame so incoming sync changes are not
        // overwritten by a stale copy when the user changes another field.
        let mut cur = chat
            .char_settings
            .conversation_settings
            .get(&tools.key)
            .cloned()
            .unwrap_or_default();
        let mut dirty = false;
        ScrollArea::vertical()
            .min_scrolled_height(1.)
            .id_salt(("preferences", &tools.key))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                dirty |= toggle(ui, "Mute conversation", &mut cur.muted);
                ui.colored_label(MUTED, "Mute silences alerts and unread indicators.");
                if channel {
                    let perm = super::super::feed_ads::room_mode(chat, &tools.key);
                    ui.add_space(5.);
                    ui.label(RichText::new("Viewing mode").font(bold(15.)).color(TEXT));
                    match perm {
                        fchat_protocol::ChannelMode::Both => {
                            let current_view = chat
                                .conversation(&tools.key)
                                .map(|c| c.view_mode)
                                .unwrap_or(fchat_protocol::ChannelMode::Both);
                            let mut next_view = current_view;
                            ui.columns(3, |cols| {
                                for (col, (label, mode)) in cols.iter_mut().zip([
                                    ("Both", fchat_protocol::ChannelMode::Both),
                                    ("Chat", fchat_protocol::ChannelMode::Chat),
                                    ("Ads", fchat_protocol::ChannelMode::Ads),
                                ]) {
                                    if widgets::tab(col, label, current_view == mode) {
                                        next_view = mode;
                                    }
                                }
                            });
                            if next_view != current_view {
                                if let Some(c) = chat.conversation_mut(&tools.key) {
                                    c.view_mode = next_view;
                                    match next_view {
                                        fchat_protocol::ChannelMode::Chat => {
                                            c.is_sending_ads = false;
                                        }
                                        fchat_protocol::ChannelMode::Ads => {
                                            c.is_sending_ads = true;
                                        }
                                        fchat_protocol::ChannelMode::Both => {}
                                    }
                                }
                                chat.char_settings
                                    .channel_modes
                                    .insert(tools.key.clone(), next_view);
                                chat.save_char_settings();
                                self.preserve_scroll = None;
                                ui.ctx().request_repaint();
                            }
                        }
                        fchat_protocol::ChannelMode::Chat => {
                            ui.colored_label(MUTED, "This channel only allows chat messages.");
                        }
                        fchat_protocol::ChannelMode::Ads => {
                            ui.colored_label(MUTED, "This channel only allows RP ads.");
                        }
                    }
                }
                dirty |= choice(ui, "Notifications", &mut cur.notify, "Always", "Never");
                if channel {
                    dirty |= choice(
                        ui,
                        "Join and leave messages",
                        &mut cur.join_messages,
                        "Show",
                        "Hide",
                    );
                    dirty |= choice(ui, "Highlight my name", &mut cur.highlight, "Yes", "No");
                    dirty |= toggle(
                        ui,
                        "Use global highlight words",
                        &mut cur.default_highlights,
                    );
                    for (users, label, values) in [
                        (false, "Highlight words", &cur.highlight_words),
                        (true, "Highlight users", &cur.highlight_users),
                    ] {
                        if widgets::tab(ui, &format!("{label} ({})", values.len()), false) {
                            tools.edit(users, values);
                            ui.ctx().request_repaint();
                        }
                    }
                } else {
                    dirty |= choice(
                        ui,
                        "Status and login messages",
                        &mut cur.status_messages,
                        "Show",
                        "Hide",
                    );
                }
                dirty |= choice(
                    ui,
                    "Log messages in this chat",
                    &mut cur.log_messages,
                    "Always",
                    "Never",
                );
                dirty |= choice(
                    ui,
                    "Inline image previews",
                    &mut cur.media_embeds,
                    "Enable",
                    "Disable",
                );
                ui.add_space(10.);
                if ui
                    .add_sized(
                        [ui.available_width(), 46.],
                        egui::Button::new(
                            RichText::new("Reset to defaults")
                                .font(bold(15.))
                                .color(CORAL),
                        )
                        .corner_radius(12)
                        .fill(PANEL),
                    )
                    .clicked()
                {
                    cur = ConversationSettings {
                        ad_settings: std::mem::take(&mut cur.ad_settings),
                        ..Default::default()
                    };
                    dirty = true;
                }
            });
        if dirty {
            if cur.muted || cur.notify == TriState::False {
                (self.bg.cancel)(&crate::live::notification_key(
                    &chat.own_character,
                    &tools.key,
                ));
            }
            chat.char_settings
                .conversation_settings
                .insert(tools.key.clone(), cur);
            chat.save_char_settings();
            ui.ctx().request_repaint();
        }
        None
    }
}
