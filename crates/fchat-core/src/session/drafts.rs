use super::{ChatSession, Conversation};
use fchat_storage::drafts::Drafts;
use std::time::{Duration, Instant};

const SAVE_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct SessionDrafts {
    data: Option<Drafts>,
    checked: Option<Instant>,
}

impl SessionDrafts {
    pub(super) fn restore(&mut self, conv: &mut Conversation) {
        if let Some(data) = &mut self.data {
            data.restore(
                &conv.key,
                &conv.name,
                &mut conv.entered_chat,
                &mut conv.entered_ad,
            );
        }
    }
}

impl ChatSession {
    /// Called at character login and after importing a backup. Never replace
    /// text being edited, including input typed while a restore was running.
    pub fn reload_drafts(&mut self) {
        let store = &self.settings_store;
        let name = &self.own_character;
        if !self.char_settings.imported_drafts.is_empty() {
            match store.import_pending_drafts(name, &self.char_settings.imported_drafts) {
                Ok(_) => {
                    self.char_settings.imported_drafts.clear();
                    self.save_char_settings();
                }
                Err(err) => tracing::warn!("Cannot migrate pending drafts: {err}"),
            }
        }
        if !store.load_general().save_drafts {
            self.drafts = SessionDrafts::default();
            return;
        }
        match store.load_drafts(name) {
            Ok(data) => self.drafts.data = Some(data),
            Err(err) => {
                tracing::warn!("Cannot load drafts: {err}");
                return;
            }
        }
        self.drafts.restore(&mut self.console);
        for conv in self.private_convs.iter_mut().chain(&mut self.channel_convs) {
            self.drafts.restore(conv);
        }
    }

    /// Follow remote edits and removals only while the composer still matches
    /// the last local save. Chat and ad inputs can be edited independently.
    pub fn refresh_synced_drafts(&mut self) {
        let Some(previous) = &self.drafts.data else {
            return;
        };
        let store = &self.settings_store;
        if !store
            .try_load_general()
            .is_ok_and(|general| general.save_drafts)
        {
            return;
        }
        let next = match store.load_drafts(&self.own_character) {
            Ok(next) => next,
            Err(err) => {
                tracing::warn!("Cannot refresh synced drafts: {err}");
                return;
            }
        };
        for conv in std::iter::once(&mut self.console)
            .chain(&mut self.private_convs)
            .chain(&mut self.channel_convs)
        {
            let (old_chat, old_ad) = previous.input(&conv.key);
            let (chat, ad) = next.input(&conv.key);
            if conv.entered_chat == old_chat {
                chat.clone_into(&mut conv.entered_chat);
            }
            if conv.entered_ad == old_ad {
                ad.clone_into(&mut conv.entered_ad);
            }
        }
        self.drafts.data = Some(next);
    }

    pub(super) fn autosave_drafts(&mut self) {
        if self
            .drafts
            .checked
            .is_none_or(|t| t.elapsed() >= SAVE_INTERVAL)
        {
            self.flush_drafts();
        }
    }

    pub(super) fn recover_pending(&mut self, pending: super::PendingSend) {
        if let Some(conv) = self.conversation_mut(&pending.conv_key) {
            let input = if pending.is_ad {
                &mut conv.entered_ad
            } else {
                &mut conv.entered_chat
            };
            if input.is_empty() {
                *input = pending.raw_text;
            }
        }
    }

    pub fn flush_drafts(&mut self) {
        self.drafts.checked = Some(Instant::now());
        let Some(data) = &mut self.drafts.data else {
            return;
        };
        for conv in std::iter::once(&self.console)
            .chain(&self.private_convs)
            .chain(&self.channel_convs)
        {
            data.update(&conv.key, &conv.entered_chat, &conv.entered_ad);
        }
        if let Err(err) = self.settings_store.save_drafts(&self.own_character, data) {
            tracing::warn!("Cannot save drafts: {err}");
        }
    }
}

impl Drop for ChatSession {
    fn drop(&mut self) {
        self.flush_drafts();
    }
}
