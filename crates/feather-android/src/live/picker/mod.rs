//! Full-screen picker. Keep the originating editor and its native UTF-16 range
//! while Android swaps the composer for the search box.
mod grid;
mod library;
mod manage;
#[path = "../../../../feather-ui/src/chat/eicon_picker/search.rs"]
mod search;
#[cfg(test)]
mod tests;

use super::{widgets, Live, Screen};
use crate::{
    chat::MUTED,
    input::{Field, Prompt},
    media::Media,
    rich::{CORAL, SKY},
};
use egui::{vec2, ScrollArea, Ui};
use fchat_bbcode::mosaic::Mosaic;
use fchat_core::ChatSession;
use fchat_protocol::EIconIndex;
use fchat_storage::{CharacterSettings, GeneralSettings};
pub(super) use library::{Library, SharedLibrary};
use std::ops::Range;

#[derive(Clone)]
enum Item {
    Icon(String),
    Mosaic(String),
}

impl Item {
    fn value(&self) -> &str {
        match self {
            Self::Icon(name) | Self::Mosaic(name) => name,
        }
    }
    fn mosaic(&self) -> bool {
        matches!(self, Self::Mosaic(_))
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    All,
    Favorites,
    Recent,
    Mosaics,
}

#[derive(Default)]
pub(super) struct Picker {
    key: Option<String>,
    original: String,
    range: Range<usize>,
    tab: Tab,
    query: String,
    category: Option<String>,
    organize: bool,
    search: search::Search,
    revision: u64,
    retry: bool,
    manage: Option<Item>,
    edit: Option<bool>, // true edits mosaic BBCode, false creates a category
    text: String,
    notice: String,
    confirm: bool,
    pending: Option<Item>,
    close: bool,
}

fn byte_at(text: &str, units: usize) -> Option<usize> {
    let mut count = 0;
    for (index, ch) in text.char_indices() {
        if count == units {
            return Some(index);
        }
        count += ch.len_utf16();
    }
    (count == units).then_some(text.len())
}

impl Picker {
    fn open(key: Option<String>, payload: &str) -> Option<Self> {
        let (range, draft) = payload.split_once('\n')?;
        let (start, end) = range.split_once(':')?;
        let start = byte_at(draft, start.parse().ok()?)?;
        let end = byte_at(draft, end.parse().ok()?)?;
        let selected = draft.get(start..end)?;
        let query = if fchat_protocol::is_valid_flist_name(selected) {
            selected.into()
        } else {
            String::new()
        };
        Some(Self {
            key,
            original: draft.into(),
            range: start..end,
            query,
            ..Default::default()
        })
    }

    fn insert(&self, item: &Item, draft: &mut String) -> Result<i32, &'static str> {
        if *draft != self.original {
            return Err("The draft changed. Reopen the picker to insert here.");
        }
        let mut next = draft.clone();
        let cursor = match item {
            Item::Icon(name) => {
                if !fchat_protocol::is_valid_flist_name(name) {
                    return Err("Invalid eicon name.");
                }
                let tag = format!("[eicon]{name}[/eicon]");
                next.replace_range(self.range.clone(), &tag);
                self.range.start + tag.len()
            }
            Item::Mosaic(code) => {
                let mosaic = Mosaic::parse(code).ok_or("Invalid mosaic.")?;
                if !next.ends_with('\n') {
                    next.push('\n');
                }
                next.push_str(&mosaic.bbcode());
                next.len()
            }
        };
        let limit = if self.key.is_some() { 2000 } else { 255 };
        if next.encode_utf16().count() > limit {
            return Err("That would exceed the editor limit.");
        }
        let caret = next[..cursor].encode_utf16().count() as i32;
        *draft = next;
        Ok(caret)
    }

    fn target_matches(&self, screen: Screen, chat: &ChatSession) -> bool {
        match &self.key {
            Some(key) => {
                screen == Screen::Feed
                    && chat.selected_key == *key
                    && chat.conversation(key).is_some()
            }
            None => screen == Screen::Status,
        }
    }

    pub(super) fn input(
        &mut self,
        prompt: &Prompt,
        value: &str,
        library: &mut Library,
        general: &mut GeneralSettings,
    ) {
        match prompt {
            Prompt::IconSearch(_)
                if self.edit.is_none() && self.manage.is_none() && !self.organize =>
            {
                if let Some(query) = value.strip_prefix('S') {
                    query.clone_into(&mut self.query);
                }
            }
            Prompt::IconEdit { mosaic, .. } if self.edit == Some(*mosaic) => {
                if let Some(text) = value.strip_prefix(['D', 'S']) {
                    text.clone_into(&mut self.text);
                    if value.starts_with('S') {
                        self.save_text(library, general);
                    }
                }
            }
            _ => {}
        }
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        media: &mut Media,
        chat: &mut ChatSession,
        general: &mut GeneralSettings,
        library: &mut Library,
    ) -> Option<Field> {
        if let Some(mosaic) = self.edit {
            if widgets::title(
                ui,
                if mosaic {
                    "New mosaic"
                } else if self.organize {
                    "Rename category"
                } else {
                    "New category"
                },
                "Save to share across characters",
                "Cancel",
            ) {
                self.edit = None;
                self.notice.clear();
                ui.ctx().request_repaint();
                return None;
            }
            let field = Prompt::IconEdit {
                mosaic,
                text: self.text.clone(),
            }
            .place(ui);
            if !self.notice.is_empty() {
                ui.colored_label(CORAL, &self.notice);
            }
            if mosaic {
                if let Some(parsed) = Mosaic::parse(&self.text) {
                    crate::eicons::preview(ui, media, &parsed, 180.);
                } else {
                    ui.colored_label(
                        MUTED,
                        "Paste at least two complete [eicon] tags. Start a new line for each row.",
                    );
                }
            }
            return Some(field);
        }
        if self.organize {
            self.manage_category(ui, general, library);
            return None;
        }
        if let Some(item) = self.manage.clone() {
            self.manage_item(ui, media, chat, general, library, &item);
            return None;
        }
        let (index, revision, loading, failed) =
            library.index(ui, media, std::mem::take(&mut self.retry));
        if revision != self.revision {
            self.search = search::Search::default();
            self.revision = revision;
        }
        let subtitle = if loading {
            "Updating index…".into()
        } else if failed {
            "Offline index".into()
        } else {
            format!("{} indexed", index.len())
        };
        if widgets::title(ui, "Eicons", &subtitle, "Close") {
            self.close = true;
            return None;
        }
        let field = Prompt::IconSearch(self.query.clone()).place(ui);
        if failed && ui.button("Retry index download").clicked() {
            self.retry = true;
        }
        if !self.notice.is_empty() {
            ui.colored_label(CORAL, &self.notice);
        }
        let had_query = !self.query.is_empty();
        self.browse(ui, media, &chat.char_settings, general, &index);
        if self.manage.is_some()
            || self.edit.is_some()
            || self.organize
            || (had_query && self.query.is_empty())
        {
            ui.ctx().request_repaint();
            None
        } else {
            Some(field)
        }
    }
}

impl Live {
    pub(super) fn manage_eicon(&mut self, chat: &ChatSession, value: String, mosaic: bool) {
        let conv = chat.active_conversation();
        if self.screen != Screen::Feed || conv.key == fchat_core::CONSOLE_KEY {
            return;
        }
        let end = conv.entered_chat.len();
        self.picker = Some(Picker {
            key: Some(conv.key.clone()),
            original: conv.entered_chat.clone(),
            range: end..end,
            manage: Some(if mosaic {
                Item::Mosaic(value)
            } else {
                Item::Icon(value)
            }),
            tab: if mosaic { Tab::Mosaics } else { Tab::All },
            ..Default::default()
        });
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    pub(super) fn start_picker(&mut self, chat: &mut ChatSession, prompt: &Prompt, payload: &str) {
        let key = match prompt {
            Prompt::Message { key, .. }
                if self.screen == Screen::Feed
                    && self.tools.chat_visible()
                    && self.upload.is_none() =>
            {
                Some(key.clone())
            }
            Prompt::StatusMessage(_) if self.screen == Screen::Status => None,
            _ => return,
        };
        let Some(picker) = Picker::open(key, payload) else {
            return;
        };
        if !picker.target_matches(self.screen, chat) {
            return;
        }
        if let Some(key) = &picker.key {
            if let Some(conv) = chat.conversation_mut(key) {
                conv.entered_chat = picker.original.clone();
            }
        } else {
            self.status_editor.message = picker.original.clone();
        }
        self.picker = Some(picker);
    }

    pub(super) fn picker_view(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &mut GeneralSettings,
    ) -> Option<Field> {
        let mut picker = self.picker.take()?;
        if !picker.target_matches(self.screen, chat) {
            ui.ctx().request_repaint();
            return None;
        }
        let field = picker.draw(ui, &mut self.media, chat, settings, &mut self.library);
        if let Some(item) = picker.pending.take() {
            let draft = if let Some(key) = &picker.key {
                &mut chat.conversation_mut(key)?.entered_chat
            } else {
                &mut self.status_editor.message
            };
            match picker.insert(&item, draft) {
                Ok(cursor) => {
                    self.resume_cursor = Some(cursor);
                    if let Item::Icon(name) = item {
                        let recent = &mut chat.char_settings.recent_eicons;
                        recent.retain(|n| !n.eq_ignore_ascii_case(&name));
                        recent.insert(0, name);
                        recent.truncate(30);
                        chat.save_char_settings();
                    }
                    if picker.key.is_some() {
                        chat.flush_drafts();
                    }
                    picker.close = true;
                }
                Err(reason) => picker.notice = reason.into(),
            }
        }
        if picker.close {
            ui.ctx().request_repaint();
            return None;
        }
        self.picker = Some(picker);
        field
    }
}

impl Picker {
    pub(super) fn back(&mut self) -> bool {
        self.notice.clear();
        self.edit.take().is_some()
            || std::mem::take(&mut self.organize)
            || self.manage.take().is_some()
    }
}
