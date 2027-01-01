//! Android Ad Center: Library, Launcher (with presets and frozen review) and Running controls.
mod editor;
mod launcher;
mod library;
mod review;
mod running;
#[cfg(test)]
mod tests;

use super::{widgets, Live};
use crate::{
    chat::MUTED,
    input::Field,
    rich::{CORAL, SKY},
};
use egui::{FontId, RichText, Ui};
use fchat_core::{AdSnapshotItem, ChatSession};
use fchat_storage::{AdEntry, GeneralSettings};
use std::collections::HashSet;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdsTab {
    #[default]
    Library,
    Launcher,
    Running,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum StopScope {
    Channel { key: String, title: String },
    Campaign { id: String, name: String },
    AllForCharacter,
}

#[derive(Clone)]
pub(super) struct AdEditor {
    pub(super) id: Option<String>,
    pub(super) stored_content: String,
    pub(super) stored_tags: Vec<String>,
    pub(super) body: String,
    pub(super) tags_input: String,
    pub(super) disabled: bool,
    pub(super) editing_tags: bool,
    pub(super) preview: bool,
    pub(super) sync_conflict: bool,
    pub(super) confirm_discard: bool,
    pub(super) confirm_overwrite_draft: bool,
}

impl AdEditor {
    pub(super) fn new_blank() -> Self {
        Self {
            id: None,
            stored_content: String::new(),
            stored_tags: Vec::new(),
            body: String::new(),
            tags_input: String::new(),
            disabled: false,
            editing_tags: false,
            preview: false,
            sync_conflict: false,
            confirm_discard: false,
            confirm_overwrite_draft: false,
        }
    }

    pub(super) fn from_entry(entry: &AdEntry) -> Self {
        Self {
            id: Some(entry.id.clone()),
            stored_content: entry.content.clone(),
            stored_tags: entry.tags.clone(),
            body: entry.content.clone(),
            tags_input: entry.tags.join(", "),
            disabled: entry.disabled,
            editing_tags: false,
            preview: false,
            sync_conflict: false,
            confirm_discard: false,
            confirm_overwrite_draft: false,
        }
    }

    pub(super) fn parsed_tags(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for part in self.tags_input.split(',') {
            let trimmed = part.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_ascii_lowercase()) {
                out.push(trimmed.to_string());
            }
        }
        out
    }

    pub(super) fn is_dirty(&self) -> bool {
        self.body != self.stored_content || self.parsed_tags() != self.stored_tags
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ReviewSnapshot {
    pub(super) name: String,
    pub(super) preset_id: Option<String>,
    pub(super) use_specific_ads: bool,
    pub(super) selected_tags: Vec<String>,
    pub(super) selected_ad_ids: Vec<String>,
    pub(super) items: Vec<AdSnapshotItem>,
    pub(super) channel_ids: Vec<String>,
    pub(super) random_order: bool,
    pub(super) timeout_mins: u64,
    pub(super) interval_mins: u64,
    pub(super) diff_warning: Option<String>,
    pub(super) launching: bool,
}

pub(crate) struct AdsState {
    pub(crate) tab: AdsTab,
    pub(crate) filter_query: String,
    pub(super) editor: Option<AdEditor>,
    pub(super) delete_ad_id: Option<String>,
    pub(super) delete_preset_id: Option<String>,
    pub(super) preset_id: Option<String>,
    pub(super) campaign_name: String,
    pub(super) editing_name: bool,
    pub(super) use_specific_ads: bool,
    pub(super) selected_tags: Vec<String>,
    pub(super) selected_ad_ids: Vec<String>,
    pub(super) selected_channels: Vec<String>,
    pub(super) random_order: bool,
    pub(super) timeout_mins: u64,
    pub(super) interval_mins: u64,
    pub(super) review: Option<ReviewSnapshot>,
    pub(super) stop_confirm: Option<StopScope>,
    pub(super) notice: String,
    pub(super) error: String,
}

impl Default for AdsState {
    fn default() -> Self {
        Self {
            tab: AdsTab::Library,
            filter_query: String::new(),
            editor: None,
            delete_ad_id: None,
            delete_preset_id: None,
            preset_id: None,
            campaign_name: String::new(),
            editing_name: false,
            use_specific_ads: false,
            selected_tags: Vec::new(),
            selected_ad_ids: Vec::new(),
            selected_channels: Vec::new(),
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
            review: None,
            stop_confirm: None,
            notice: String::new(),
            error: String::new(),
        }
    }
}

impl AdsState {
    pub(crate) fn clear_transient_notice(&mut self) {
        self.notice.clear();
        self.error.clear();
    }

    pub(crate) fn set_editor_body(&mut self, body: String) {
        if let Some(ed) = &mut self.editor {
            ed.body = body;
            ed.confirm_discard = false;
        }
    }

    pub(crate) fn editor_body_mut(&mut self) -> Option<&mut String> {
        self.editor.as_mut().map(|ed| &mut ed.body)
    }

    pub(crate) fn set_editor_tags(&mut self, tags: String) {
        if let Some(ed) = &mut self.editor {
            ed.tags_input = tags;
            ed.confirm_discard = false;
        }
    }

    pub(crate) fn set_campaign_name(&mut self, name: String) {
        self.campaign_name = name;
    }

    /// Detect when a sync update modified the currently edited library entry on disk.
    pub(crate) fn note_sync_update(&mut self, chat: &ChatSession) {
        if let Some(ed) = &mut self.editor {
            if let Some(id) = &ed.id {
                let changed = match chat.char_settings.ads.iter().find(|a| a.id == *id) {
                    Some(stored) => {
                        stored.content != ed.stored_content || stored.tags != ed.stored_tags
                    }
                    None => true,
                };
                if changed {
                    ed.sync_conflict = true;
                }
            }
        }
    }

    /// Consume one back layer inside Ad Center. Returns true if consumed.
    pub(crate) fn back(&mut self) -> bool {
        if self.stop_confirm.take().is_some() {
            return true;
        }
        if self.delete_ad_id.take().is_some() || self.delete_preset_id.take().is_some() {
            return true;
        }
        if self.review.take().is_some() {
            return true;
        }
        if let Some(ed) = &mut self.editor {
            if ed.confirm_overwrite_draft {
                ed.confirm_overwrite_draft = false;
                return true;
            }
            if ed.is_dirty() && !ed.confirm_discard {
                ed.confirm_discard = true;
                return true;
            }
            self.editor = None;
            return true;
        }
        if self.editing_name {
            self.editing_name = false;
            return true;
        }
        false
    }
}

impl Live {
    pub(super) fn ads_view(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &GeneralSettings,
    ) -> Option<Field> {
        let own = chat.own_character.clone();
        if widgets::title(ui, "Ads", &format!("As {own}"), "Back") {
            if !self.ads.back() {
                let ctx = ui.ctx().clone();
                self.go_back(chat, &ctx);
            }
            ui.ctx().request_repaint();
            return None;
        }

        let running_count = chat.active_ad_campaign_count();
        let running_label = if running_count > 0 {
            format!("Running ({running_count})")
        } else {
            "Running".into()
        };
        if self.ads.editor.is_none() && self.ads.review.is_none() {
            ui.columns(3, |cols| {
                for (i, (tab, label)) in [
                    (AdsTab::Library, "Library"),
                    (AdsTab::Launcher, "Launcher"),
                    (AdsTab::Running, running_label.as_str()),
                ]
                .into_iter()
                .enumerate()
                {
                    if widgets::tab(&mut cols[i], label, self.ads.tab == tab)
                        && self.ads.tab != tab
                    {
                        self.ads.tab = tab;
                        self.ads.editing_name = false;
                        self.ads.clear_transient_notice();
                        cols[i].ctx().request_repaint();
                    }
                }
            });
            ui.add_space(4.0);
        }

        if !self.ads.error.is_empty() {
            ui.label(
                RichText::new(&self.ads.error)
                    .font(FontId::proportional(13.0))
                    .color(CORAL),
            );
        }
        if !self.ads.notice.is_empty() {
            ui.label(
                RichText::new(&self.ads.notice)
                    .font(FontId::proportional(13.0))
                    .color(SKY),
            );
        }
        if chat.character_save_failed() {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Character settings save failed.")
                        .font(FontId::proportional(13.0))
                        .color(CORAL),
                );
                if widgets::pill(ui, "Retry save", false) {
                    match chat.try_save_char_settings() {
                        Ok(()) => {
                            self.ads.error.clear();
                            self.ads.notice = "Saved character settings.".into();
                        }
                        Err(e) => {
                            self.ads.error = format!("Save failed: {e}");
                        }
                    }
                }
            });
        }

        match self.ads.tab {
            AdsTab::Library => self.ads_library(ui, chat, settings),
            AdsTab::Launcher => self.ads_launcher(ui, chat),
            AdsTab::Running => {
                self.ads_running(ui, chat);
                None
            }
        }
    }
}

pub(super) fn first_readable_line(bbcode: &str) -> String {
    let stripped = fchat_bbcode::strip_bbcode_for_notification(bbcode);
    let line = stripped
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("(empty ad)");
    if line.chars().count() > 80 {
        let mut s: String = line.chars().take(79).collect();
        s.push('…');
        s
    } else {
        line.to_string()
    }
}

pub(super) fn muted_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(FontId::proportional(13.0)).color(MUTED));
}
