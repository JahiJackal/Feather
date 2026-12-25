use crate::modals::{show_centered_modal, ActiveModal, ModalStates};
use crate::theme::ThemePalette;
use egui::RichText;
use fchat_core::{ChatSession, ConversationKind};
use fchat_storage::{ConversationSettings, TriState};

pub(super) fn show_conversation_settings(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
) {
    let conv_key = sess.selected_key.clone();
    let conv_name = sess.active_conversation().name.clone();
    let is_channel = sess.active_conversation().kind == ConversationKind::Channel;

    let mut cur = sess
        .char_settings
        .conversation_settings
        .get(&conv_key)
        .cloned()
        .unwrap_or_default();

    if modals.conv_settings_key != conv_key {
        modals.conv_settings_key = conv_key.clone();
        modals.conv_settings_hl_words = cur.highlight_words.join(", ");
        modals.conv_settings_hl_users = cur.highlight_users.join(", ");
    }

    let mut open = true;
    let mut dirty = false;
    let mut done_clicked = false;
    let mut reset_clicked = false;

    show_centered_modal(
        ctx,
        "conversation_settings",
        format!("Conversation Settings — {conv_name}"),
        [500.0, if is_channel { 540.0 } else { 420.0 }],
        palette,
        &mut open,
        |ui| {
            // Mute
            ui.horizontal(|ui| {
                if ui
                    .checkbox(&mut cur.muted, RichText::new("Mute conversation").strong())
                    .changed()
                {
                    dirty = true;
                }
            });
            ui.label(
                RichText::new("Silence notifications and unread indicators for this conversation.")
                    .small()
                    .color(palette.text_muted),
            );
            ui.add_space(6.0);

            // Logging override
            dirty |= override_row(
                ui,
                "Log messages:",
                &mut cur.log_messages,
                "Always",
                "Never",
            );
            ui.label(
                RichText::new("Override global logging settings for this conversation.")
                    .small()
                    .color(palette.text_muted),
            );
            ui.add_space(6.0);

            if !is_channel {
                // PM status / sign-in / sign-out inline messages override
                dirty |= override_row(
                    ui,
                    "Status / login messages:",
                    &mut cur.status_messages,
                    "Always",
                    "Never",
                );
                ui.label(
                    RichText::new(
                        "Show status changes, sign-ins, and sign-outs in this DM (never saved to logs).",
                    )
                    .small()
                    .color(palette.text_muted),
                );
                ui.add_space(6.0);
            }

            // Notification override
            dirty |= override_row(ui, "Notifications:", &mut cur.notify, "Always", "Never");
            ui.label(
                RichText::new(if is_channel {
                    "Always: notify on every message. Never: disable notifications even on mentions."
                } else {
                    "Override desktop & sound notification behavior for this DM."
                })
                .small()
                .color(palette.text_muted),
            );
            ui.add_space(6.0);

            // Inline media embeds override
            dirty |= override_row(
                ui,
                "Inline media embeds:",
                &mut cur.media_embeds,
                "Enable",
                "Disable",
            );
            ui.label(
                RichText::new(
                    "Default: follows your global media embed setting (Settings → Chat & BBCode).",
                )
                .small()
                .color(palette.text_muted),
            );

            if is_channel {
                ui.separator();
                dirty |= override_row(
                    ui,
                    "Join / leave messages:",
                    &mut cur.join_messages,
                    "Show",
                    "Hide",
                );
                ui.add_space(4.0);

                dirty |= override_row(ui, "Highlight own name:", &mut cur.highlight, "Yes", "No");
                ui.add_space(4.0);

                if ui
                    .checkbox(&mut cur.default_highlights, "Use global highlight words")
                    .changed()
                {
                    dirty = true;
                }
                ui.add_space(4.0);

                ui.label("Channel highlight words (comma-separated):");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut modals.conv_settings_hl_words)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    cur.highlight_words = modals
                        .conv_settings_hl_words
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    dirty = true;
                }

                ui.label("Channel highlight users (comma-separated):");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut modals.conv_settings_hl_users)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    cur.highlight_users = modals
                        .conv_settings_hl_users
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    dirty = true;
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("✓ Done").clicked() {
                    done_clicked = true;
                }
                if ui.button("Reset to Defaults").clicked() {
                    reset_clicked = true;
                }
            });
        },
    );

    if reset_clicked {
        let mut defaults = ConversationSettings::default();
        defaults.ad_settings = cur.ad_settings;
        cur = defaults;
        modals.conv_settings_hl_words.clear();
        modals.conv_settings_hl_users.clear();
        dirty = true;
    }

    if dirty {
        sess.char_settings
            .conversation_settings
            .insert(conv_key, cur);
        sess.save_char_settings();
    }

    if !open || done_clicked {
        modals.active = ActiveModal::None;
    }
}

fn override_row(
    ui: &mut egui::Ui,
    label: &str,
    setting: &mut TriState,
    yes: &str,
    no: &str,
) -> bool {
    let previous = *setting;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).strong());
        for (value, text) in [
            (TriState::Default, "Default"),
            (TriState::True, yes),
            (TriState::False, no),
        ] {
            ui.selectable_value(setting, value, text);
        }
    });
    previous != *setting
}
