use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::RichText;
use fchat_storage::{ChatLayoutMode, GeneralSettings, MediaEmbedPolicy};

pub(crate) fn render_chat_bbcode_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    ui.strong("Composer");
    ui.checkbox(
        &mut general.enter_send,
        "Press Enter to send (Shift+Enter for newline)",
    )
    .on_hover_text(
        "When off, Enter inserts a newline and Shift+Enter or Ctrl+Enter sends the message.",
    );
    ui.checkbox(
        &mut general.show_send_button,
        "Show Send button in chat composer",
    )
    .on_hover_text(
        "Display a clickable Send button in the chat toolbar for sending messages with the mouse.",
    );
    ui.checkbox(
        &mut general.save_drafts,
        "Save and restore unfinished messages on this computer",
    )
    .on_hover_text("Local saving changes at next sign-in. Drafts are stored in plain text for each character and chat. Paired computers sync drafts only when both have saving enabled. Sending or erasing the text clears its draft.");
    ui.checkbox(
        &mut general.keep_chat_focus_in_eicon_picker,
        "Keep chat input focused when opening the eicon picker",
    )
    .on_hover_text("Use the arrow keys to move the insertion point in your message. Click the search box to search for eicons.");
    ui.checkbox(
        &mut general.spellcheck_enabled,
        "Enable spellcheck & red underlines in text inputs",
    );

    if general.spellcheck_enabled {
        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .stroke(egui::Stroke::new(1.0_f32, palette.border))
            .corner_radius(6.0)
            .inner_margin(crate::theme::density_margin(
                ui.ctx(),
                egui::Margin::symmetric(10, 8),
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Spellcheck Languages")
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(2.0);
                ui.checkbox(
                    &mut general.spellcheck_en_us_enabled,
                    "English (US) — Built-in",
                );

                let mut remove_idx: Option<usize> = None;
                for (idx, lang) in general.spellcheck_languages.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut lang.enabled, &lang.code);
                        if ui
                            .small_button("×")
                            .on_hover_text("Remove dictionary")
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    let removed = general.spellcheck_languages.remove(idx);
                    modals.spellcheck_status = Some((
                        format!("Removed dictionary '{}'.", removed.code),
                        false,
                    ));
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("+ Add Dictionary (.dic / .aff)...")
                        .on_hover_text(
                            "Select a downloaded Hunspell .dic or .aff file (its matching pair must be in the same folder)",
                        )
                        .clicked()
                    {
                        actions.push(ModalAction::PickSpellcheckDict);
                    }
                    if ui
                        .link(
                            RichText::new("Download more languages ↗")
                                .color(palette.accent_hover),
                        )
                        .on_hover_text(crate::spellcheck::DICTIONARIES_DOWNLOAD_URL)
                        .clicked()
                    {
                        actions.push(ModalAction::OpenUrl(
                            crate::spellcheck::DICTIONARIES_DOWNLOAD_URL.to_string(),
                        ));
                    }
                });
                ui.label(
                    RichText::new(
                        "Download both the .dic and .aff files for a language into the same folder, then select either file.",
                    )
                    .small()
                    .color(palette.text_muted),
                );
                if let Some((msg, is_err)) = &modals.spellcheck_status {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(msg)
                            .small()
                            .color(if *is_err {
                                palette.danger
                            } else {
                                palette.success
                            }),
                    );
                }
            });
        ui.add_space(4.0);
    }
    ui.separator();
    ui.strong("Media and BBCode");
    ui.horizontal(|ui| {
        ui.label("Inline media embeds:");
        egui::ComboBox::from_id_salt("media_embed_policy_combo")
            .selected_text(general.media_embed_policy.label())
            .width(230.0)
            .show_ui(ui, |ui| {
                for policy in MediaEmbedPolicy::ALL {
                    ui.selectable_value(&mut general.media_embed_policy, policy, policy.label());
                }
            });
    });
    ui.label(
        RichText::new(
            "Controls when image & GIF links auto-embed in chat. Can still be overridden per conversation.",
        )
        .small()
        .color(palette.text_muted),
    );
    ui.add_space(6.0);
    ui.label("Disallowed BBCode tags (comma-separated, e.g. eicon,color):");
    ui.add(
        egui::TextEdit::singleline(&mut modals.disallowed_tags_buf).desired_width(f32::INFINITY),
    );
}

pub(crate) fn render_chat_display_tab(ui: &mut egui::Ui, general: &mut GeneralSettings) {
    ui.strong("Messages");
    ui.horizontal(|ui| {
        ui.label("Message Layout:");
        ui.selectable_value(&mut general.layout_mode, ChatLayoutMode::Modern, "Modern");
        ui.selectable_value(&mut general.layout_mode, ChatLayoutMode::Classic, "Classic");
    });
    ui.checkbox(
        &mut general.message_grouping,
        "Group consecutive messages (Modern layout)",
    );
    ui.checkbox(
        &mut general.show_user_message_dividers,
        "Show dividers between messages from different users",
    );
    if general.is_compact_ui() {
        let mut included = true;
        ui.add_enabled(
            false,
            egui::Checkbox::new(
                &mut included,
                "Compact chat line break spacing (included in Compact mode)",
            ),
        );
    } else {
        ui.checkbox(
            &mut general.compact_chat_line_breaks,
            "Compact chat line break spacing (tighter spacing between lines and messages)",
        );
    }
    ui.separator();
    ui.strong("Timestamps");
    ui.checkbox(&mut general.use_12_hour_time, "Use 12-hour clock");
    ui.checkbox(&mut general.show_seconds, "Show seconds in timestamps");
    ui.separator();
    ui.strong("System messages");
    ui.checkbox(
        &mut general.event_messages_in_active_tab,
        "Mirror Console events to active conversation",
    );
    ui.checkbox(
        &mut general.show_signin_notifications,
        "Show friend/bookmark sign-in & status updates on Console",
    );
    ui.checkbox(
        &mut general.pm_status_messages,
        "Show status, sign-in & sign-out messages in PM conversations (not logged)",
    );
    ui.checkbox(
        &mut general.show_join_messages,
        "Show channel join/leave messages",
    );
    ui.separator();
    ui.strong("Conversation list");
    ui.checkbox(
        &mut general.mark_awaiting_reply,
        "Mark private conversations awaiting your reply (last message sent by the other person)",
    );
}
