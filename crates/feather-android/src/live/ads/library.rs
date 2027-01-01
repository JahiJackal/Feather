//! Ad Center Library: list, filter, duplication and deletion with preset/running warnings.
use super::{first_readable_line, muted_label, AdEditor};
use crate::{
    chat::{MUTED, PANEL},
    input::{Field, Prompt},
    live::{widgets, Live},
    rich::{bold, CORAL, SKY, TEXT},
};
use egui::{FontId, RichText, ScrollArea, Ui};
use fchat_core::ChatSession;
use fchat_storage::{AdEntry, GeneralSettings};
use uuid::Uuid;

impl Live {
    pub(super) fn ads_library(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &GeneralSettings,
    ) -> Option<Field> {
        if self.ads.editor.is_some() {
            return self.ads_editor(ui, chat, settings);
        }

        if let Some(del_id) = self.ads.delete_ad_id.clone() {
            return self.ads_delete_confirm(ui, chat, &del_id);
        }

        let total = chat.char_settings.ads.len();
        let enabled = chat
            .char_settings
            .ads
            .iter()
            .filter(|a| !a.disabled && !a.content.trim().is_empty())
            .count();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{enabled} enabled / {total} total"))
                    .font(bold(14.0))
                    .color(TEXT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::pill(ui, "+ New ad", true) {
                    self.ads.editor = Some(AdEditor::new_blank());
                    self.ads.clear_transient_notice();
                    ui.ctx().request_repaint();
                }
            });
        });

        let search_field = Prompt::AdSearch(self.ads.filter_query.clone()).place(ui);
        let q = self.ads.filter_query.trim().to_ascii_lowercase();

        let mut toggle_id: Option<String> = None;
        let mut edit_entry: Option<AdEntry> = None;
        let mut duplicate_entry: Option<AdEntry> = None;
        let mut request_delete: Option<String> = None;

        ScrollArea::vertical()
            .id_salt("ads-library-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let matching: Vec<AdEntry> = chat
                    .char_settings
                    .ads
                    .iter()
                    .filter(|a| {
                        q.is_empty()
                            || a.content.to_ascii_lowercase().contains(&q)
                            || a.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q))
                    })
                    .cloned()
                    .collect();

                if matching.is_empty() {
                    muted_label(
                        ui,
                        if total == 0 {
                            "No saved ads yet. Tap + New ad to create one."
                        } else {
                            "No saved ads match this filter."
                        },
                    );
                }

                for entry in matching {
                    egui::Frame::new()
                        .fill(PANEL)
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width()).max(1.0));
                            ui.label(
                                RichText::new(first_readable_line(&entry.content))
                                    .font(bold(14.0))
                                    .color(if entry.disabled { MUTED } else { TEXT }),
                            );
                            if !entry.tags.is_empty() {
                                ui.label(
                                    RichText::new(format!("Tags: {}", entry.tags.join(", ")))
                                        .font(FontId::proportional(12.5))
                                        .color(SKY),
                                );
                            }
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                let status_label = if entry.disabled {
                                    "Disabled"
                                } else {
                                    "Enabled"
                                };
                                if widgets::pill(ui, status_label, !entry.disabled) {
                                    toggle_id = Some(entry.id.clone());
                                }
                                if widgets::pill(ui, "Edit", false) {
                                    edit_entry = Some(entry.clone());
                                }
                                if widgets::pill(ui, "Duplicate", false) {
                                    duplicate_entry = Some(entry.clone());
                                }
                                if widgets::pill(ui, "Delete", false) {
                                    request_delete = Some(entry.id.clone());
                                }
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(id) = toggle_id {
            let prev = chat.char_settings.ads.clone();
            if let Some(entry) = chat.char_settings.ads.iter_mut().find(|a| a.id == id) {
                entry.disabled = !entry.disabled;
            }
            if let Err(err) = chat.try_save_char_settings() {
                chat.char_settings.ads = prev;
                self.ads.error = format!("Could not update ad: {err}");
            }
            ui.ctx().request_repaint();
        } else if let Some(entry) = edit_entry {
            self.ads.editor = Some(AdEditor::from_entry(&entry));
            self.ads.clear_transient_notice();
            ui.ctx().request_repaint();
            return None;
        } else if let Some(entry) = duplicate_entry {
            let prev = chat.char_settings.ads.clone();
            chat.char_settings.ads.push(AdEntry {
                id: Uuid::new_v4().to_string(),
                disabled: entry.disabled,
                tags: entry.tags,
                content: entry.content,
            });
            match chat.try_save_char_settings() {
                Ok(()) => self.ads.notice = "Duplicated ad with a new ID.".into(),
                Err(err) => {
                    chat.char_settings.ads = prev;
                    self.ads.error = format!("Could not duplicate ad: {err}");
                }
            }
            ui.ctx().request_repaint();
        } else if let Some(id) = request_delete {
            self.ads.delete_ad_id = Some(id);
            ui.ctx().request_repaint();
            return None;
        }

        Some(search_field)
    }

    fn ads_delete_confirm(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        del_id: &str,
    ) -> Option<Field> {
        let preset_refs = chat
            .char_settings
            .ad_campaigns
            .iter()
            .filter(|p| p.ad_ids.iter().any(|id| id == del_id))
            .count();
        let running_refs = chat.campaigns_referencing_ad_id(del_id);

        egui::Frame::new()
            .fill(PANEL)
            .corner_radius(10.0)
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Delete saved ad?")
                        .font(bold(16.0))
                        .color(TEXT),
                );
                if preset_refs > 0 {
                    ui.label(
                        RichText::new(format!(
                            "Referenced by {preset_refs} saved campaign preset(s). Missing references will stay visible for review."
                        ))
                        .font(FontId::proportional(13.0))
                        .color(CORAL),
                    );
                }
                if !running_refs.is_empty() {
                    let names: Vec<&str> = running_refs.iter().map(|(_, n)| n.as_str()).collect();
                    ui.label(
                        RichText::new(format!(
                            "Still included in running campaign snapshot(s): {}. Deleting from the library does not stop them.",
                            names.join(", ")
                        ))
                        .font(FontId::proportional(13.0))
                        .color(CORAL),
                    );
                    for (camp_id, camp_name) in &running_refs {
                        if widgets::pill(ui, &format!("Stop {camp_name}"), false) {
                            chat.stop_ad_campaign(camp_id);
                            self.ads.notice = format!("Stopped campaign {camp_name}.");
                            ui.ctx().request_repaint();
                        }
                    }
                }
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    if widgets::tab(&mut cols[0], "Confirm delete", true) {
                        let prev = chat.char_settings.ads.clone();
                        chat.char_settings.ads.retain(|a| a.id != del_id);
                        match chat.try_save_char_settings() {
                            Ok(()) => {
                                self.ads.delete_ad_id = None;
                                self.ads.notice = "Deleted saved ad.".into();
                            }
                            Err(err) => {
                                chat.char_settings.ads = prev;
                                self.ads.error = format!("Could not delete ad: {err}");
                            }
                        }
                        cols[0].ctx().request_repaint();
                    }
                    if widgets::tab(&mut cols[1], "Cancel", false) {
                        self.ads.delete_ad_id = None;
                        cols[1].ctx().request_repaint();
                    }
                });
            });
        None
    }
}
