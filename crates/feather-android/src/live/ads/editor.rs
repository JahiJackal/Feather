//! Ad Center editor: BBCode draft, tags, live preview, sync conflict handling and draft insertion.
use super::{muted_label, AdEditor};
use crate::{
    chat::{Message, MUTED, PANEL},
    input::{Field, Prompt},
    live::{widgets, Live},
    rich::{bold, CORAL},
};
use egui::{FontId, RichText, ScrollArea, Ui};
use fchat_bbcode::format_eicon_message;
use fchat_core::{count_eicons_in_text, is_command_like_ad, ChatSession, ConversationKind};
use fchat_storage::{AdEntry, GeneralSettings, LogMessageType};
use uuid::Uuid;

impl Live {
    pub(super) fn ads_editor(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &GeneralSettings,
    ) -> Option<Field> {
        let ed = self.ads.editor.clone()?;
        let formatted_bytes = format_eicon_message(&ed.body).len();
        let max_bytes = chat.vars.lfrp_max;
        let eicon_count = count_eicons_in_text(&ed.body);
        let command_like = is_command_like_ad(&ed.body);

        if ed.sync_conflict {
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("This ad changed via sync while you were editing. Your working copy was kept.")
                            .font(FontId::proportional(13.0))
                            .color(CORAL),
                    );
                    ui.columns(2, |cols| {
                        if widgets::tab(&mut cols[0], "Reload stored", false) {
                            if let Some(id) = &ed.id {
                                if let Some(stored) =
                                    chat.char_settings.ads.iter().find(|a| a.id == *id).cloned()
                                {
                                    self.ads.editor = Some(AdEditor::from_entry(&stored));
                                    self.ads.notice = "Reloaded synced ad.".into();
                                } else {
                                    self.ads.editor = None;
                                    self.ads.notice = "Stored ad was removed by sync.".into();
                                }
                            }
                            cols[0].ctx().request_repaint();
                        }
                        if widgets::tab(&mut cols[1], "Save as copy", true) {
                            if let Some(cur) = &mut self.ads.editor {
                                cur.id = None;
                                cur.sync_conflict = false;
                                self.ads.notice = "Will save as a new copy.".into();
                            }
                            cols[1].ctx().request_repaint();
                        }
                    });
                });
        }

        if ed.confirm_discard {
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Discard unsaved edits to this ad?")
                            .font(bold(14.0))
                            .color(CORAL),
                    );
                    ui.columns(2, |cols| {
                        if widgets::tab(&mut cols[0], "Discard", true) {
                            self.ads.editor = None;
                            cols[0].ctx().request_repaint();
                        }
                        if widgets::tab(&mut cols[1], "Keep editing", false) {
                            if let Some(cur) = &mut self.ads.editor {
                                cur.confirm_discard = false;
                            }
                            cols[1].ctx().request_repaint();
                        }
                    });
                });
            return None;
        }

        let active_channel_key = {
            let active = chat.active_conversation();
            (active.kind == ConversationKind::Channel).then(|| active.key.clone())
        };

        if ed.confirm_overwrite_draft {
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Overwrite the current channel's existing ad draft?")
                            .font(bold(14.0))
                            .color(CORAL),
                    );
                    ui.columns(2, |cols| {
                        if widgets::tab(&mut cols[0], "Overwrite draft", true) {
                            if let Some(key) = &active_channel_key {
                                if let Some(conv) = chat.conversation_mut(key) {
                                    conv.entered_ad = ed.body.clone();
                                    chat.flush_drafts();
                                    self.ads.notice = "Inserted into channel ad draft.".into();
                                }
                            }
                            if let Some(cur) = &mut self.ads.editor {
                                cur.confirm_overwrite_draft = false;
                            }
                            cols[0].ctx().request_repaint();
                        }
                        if widgets::tab(&mut cols[1], "Cancel", false) {
                            if let Some(cur) = &mut self.ads.editor {
                                cur.confirm_overwrite_draft = false;
                            }
                            cols[1].ctx().request_repaint();
                        }
                    });
                });
            return None;
        }

        let mut save_clicked = false;
        let mut cancel_clicked = false;
        let mut insert_draft_clicked = false;

        ui.columns(3, |cols| {
            if widgets::tab(&mut cols[0], "Body", !ed.editing_tags && !ed.preview) {
                if let Some(cur) = &mut self.ads.editor {
                    cur.editing_tags = false;
                    cur.preview = false;
                }
            }
            if widgets::tab(&mut cols[1], "Tags", ed.editing_tags && !ed.preview) {
                if let Some(cur) = &mut self.ads.editor {
                    cur.editing_tags = true;
                    cur.preview = false;
                }
            }
            if widgets::tab(&mut cols[2], "Preview", ed.preview) {
                if let Some(cur) = &mut self.ads.editor {
                    cur.preview = !cur.preview;
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            if widgets::pill(ui, "Save", true) {
                save_clicked = true;
            }
            if widgets::pill(ui, "Cancel", false) {
                cancel_clicked = true;
            }
            if active_channel_key.is_some() && widgets::pill(ui, "Use in room", false) {
                insert_draft_clicked = true;
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{formatted_bytes} / {max_bytes} B"))
                    .font(FontId::proportional(12.5))
                    .color(if formatted_bytes > max_bytes {
                        CORAL
                    } else {
                        MUTED
                    }),
            );
            if eicon_count > 5 {
                ui.label(
                    RichText::new(format!("· {eicon_count} eicons (5 recommended max)"))
                        .font(FontId::proportional(12.5))
                        .color(CORAL),
                );
            }
            if command_like {
                ui.label(
                    RichText::new("· Starts with '/' (cannot be posted as an ad)")
                        .font(FontId::proportional(12.5))
                        .color(CORAL),
                );
            }
        });

        let wide = ui.available_width() >= 640.0 && ui.available_height() >= 300.0;
        let field = if wide {
            let mut out_field = None;
            ui.columns(2, |cols| {
                out_field = Some(if ed.editing_tags {
                    Prompt::AdTags(ed.tags_input.clone()).place(&mut cols[0])
                } else {
                    Prompt::AdBody(ed.body.clone()).place(&mut cols[0])
                });
                cols[1].label(RichText::new("Preview (no post)").font(bold(13.0)).color(MUTED));
                ScrollArea::vertical()
                    .id_salt("ads-editor-preview-wide")
                    .show(&mut cols[1], |ui| {
                        let embeds = crate::media::embeds::allowed(chat, settings);
                        let mut preview = Message::live(
                            &chat.own_character,
                            &format!("{}   ·   Ad", chat.own_character),
                            &ed.body,
                            "Preview".into(),
                            LogMessageType::Ad,
                            false,
                            true,
                        );
                        preview.show(ui, Some(&mut self.media), Some((chat, embeds)));
                    });
            });
            out_field
        } else if ed.preview {
            muted_label(ui, "Preview only — nothing is posted.");
            ScrollArea::vertical()
                .id_salt("ads-editor-preview")
                .show(ui, |ui| {
                    let embeds = crate::media::embeds::allowed(chat, settings);
                    let mut preview = Message::live(
                        &chat.own_character,
                        &format!("{}   ·   Ad", chat.own_character),
                        &ed.body,
                        "Preview".into(),
                        LogMessageType::Ad,
                        false,
                        true,
                    );
                    preview.show(ui, Some(&mut self.media), Some((chat, embeds)));
                });
            None
        } else if ed.editing_tags {
            Some(Prompt::AdTags(ed.tags_input.clone()).place(ui))
        } else {
            Some(Prompt::AdBody(ed.body.clone()).place(ui))
        };

        if insert_draft_clicked {
            if let Some(key) = &active_channel_key {
                let has_existing = chat
                    .conversation(key)
                    .is_some_and(|c| !c.entered_ad.trim().is_empty());
                if has_existing {
                    if let Some(cur) = &mut self.ads.editor {
                        cur.confirm_overwrite_draft = true;
                    }
                } else if let Some(conv) = chat.conversation_mut(key) {
                    conv.entered_ad = ed.body.clone();
                    chat.flush_drafts();
                    self.ads.notice = "Inserted into channel ad draft.".into();
                }
                ui.ctx().request_repaint();
            }
        } else if cancel_clicked {
            if ed.is_dirty() {
                if let Some(cur) = &mut self.ads.editor {
                    cur.confirm_discard = true;
                }
            } else {
                self.ads.editor = None;
            }
            ui.ctx().request_repaint();
            return None;
        } else if save_clicked {
            let prev = chat.char_settings.ads.clone();
            let tags = ed.parsed_tags();
            let entry = AdEntry {
                id: ed.id.clone().unwrap_or_else(|| Uuid::new_v4().to_string()),
                disabled: ed.disabled,
                tags,
                content: ed.body.clone(),
            };
            if let Some(existing) = chat.char_settings.ads.iter_mut().find(|a| a.id == entry.id) {
                *existing = entry;
            } else {
                chat.char_settings.ads.push(entry);
            }
            match chat.try_save_char_settings() {
                Ok(()) => {
                    self.ads.editor = None;
                    self.ads.error.clear();
                    self.ads.notice = "Saved ad to library.".into();
                }
                Err(err) => {
                    chat.char_settings.ads = prev;
                    self.ads.error = format!("Save failed (working copy kept): {err}");
                }
            }
            ui.ctx().request_repaint();
            return None;
        }

        field
    }
}
