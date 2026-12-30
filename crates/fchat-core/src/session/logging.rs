use super::ChatSession;
use crate::conversation::{ChatMessage, ConversationKind, CONSOLE_KEY};
use crate::{NotificationEvent, SoundId};
use fchat_bbcode::strip_bbcode_for_notification;
use fchat_protocol::Status;
use fchat_storage::{GeneralSettings, LogMessageType, LogRecord, TriState};

impl ChatSession {
    pub fn set_log_store(&mut self, store: fchat_storage::LogStore) {
        self.log_store = store;
    }

    /// Push an in-memory-only (never saved to disk logs) status/login/logout event into an open
    /// PM conversation with `partner`, respecting per-conversation and global default settings.
    pub(super) fn push_pm_status_event(
        &mut self,
        partner: &str,
        text: String,
        general: &GeneralSettings,
    ) {
        let pm_key = partner.to_lowercase();
        let enabled = self
            .char_settings
            .conversation_settings
            .get(&pm_key)
            .map(|cs| cs.status_messages.resolve(general.pm_status_messages))
            .unwrap_or(general.pm_status_messages);
        if !enabled {
            return;
        }
        if let Some(pm) = self.private_convs.iter().find(|c| c.key == pm_key) {
            if pm
                .visible_messages()
                .back()
                .is_some_and(|m| m.msg_type == LogMessageType::Event && m.text == text)
            {
                return;
            }
        } else {
            return;
        }
        let id = self.alloc_msg_id();
        let msg = ChatMessage::new(id, LogMessageType::Event, "", text, false);
        if let Some(pm) = self.private_convs.iter_mut().find(|c| c.key == pm_key) {
            pm.push_message(msg);
        }
    }

    pub fn push_console_event(
        &mut self,
        text: impl Into<String>,
        mirror_to_active: bool,
        general: &GeneralSettings,
    ) {
        self.add_console_event(text, mirror_to_active, general);
    }

    pub(super) fn add_console_event(
        &mut self,
        text: impl Into<String>,
        mirror_to_active: bool,
        general: &GeneralSettings,
    ) {
        let text = text.into();
        let id = self.alloc_msg_id();
        let msg = ChatMessage::new(id, LogMessageType::Event, "", text.clone(), false);
        self.console.push_message(msg.clone());
        if self.selected_key != CONSOLE_KEY {
            self.console.mark_unread(false);
            if mirror_to_active && general.event_messages_in_active_tab {
                let id2 = self.alloc_msg_id();
                let mirror = ChatMessage::new(id2, LogMessageType::Event, "", text, false);
                if let Some(active) = self.conversation_mut(&self.selected_key.clone()) {
                    active.push_message(mirror);
                }
            }
        }
        self.maybe_log(
            CONSOLE_KEY,
            "Console",
            ConversationKind::Console,
            &msg,
            general,
        );
    }

    pub(super) fn maybe_log(
        &mut self,
        conv_key: &str,
        conv_name: &str,
        kind: ConversationKind,
        msg: &ChatMessage,
        general: &GeneralSettings,
    ) {
        let conv_log = self
            .char_settings
            .conversation_settings
            .get(conv_key)
            .map(|s| s.log_messages)
            .unwrap_or(TriState::Default);

        if conv_log == TriState::False {
            return;
        }
        let should_log = if msg.msg_type == LogMessageType::Ad {
            general.log_ads
        } else {
            match conv_log {
                TriState::True => true,
                TriState::False => false,
                TriState::Default => match kind {
                    ConversationKind::Channel => general.log_channels,
                    ConversationKind::Private | ConversationKind::Console => general.log_messages,
                },
            }
        };
        if !should_log {
            return;
        }
        let result = self.log_store.append_with_offset(
            &self.own_character,
            conv_key,
            conv_name,
            &LogRecord {
                time: msg.time,
                msg_type: msg.msg_type,
                sender: msg.sender.clone(),
                text: msg.text.clone(),
            },
        );
        if let (Ok(end), Some(conv)) = (result, self.conversation_mut(conv_key)) {
            for queue in [
                &mut conv.both_messages,
                &mut conv.chat_messages,
                &mut conv.ad_messages,
            ] {
                if let Some(last) = queue.back_mut().filter(|m| m.id == msg.id) {
                    last.log_end = Some(end);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_notification(
        &mut self,
        title: String,
        body: String,
        sound: SoundId,
        conv_key: String,
        is_urgent: bool,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        if self.own_status == Status::Dnd {
            return;
        }
        let in_background = !window_focused || self.selected_key != conv_key;
        if in_background || general.always_notify {
            self.pending_notifications.push(NotificationEvent {
                title,
                body: strip_bbcode_for_notification(&body),
                sound,
                conversation_key: conv_key,
                character_name: self.own_character.clone(),
                is_urgent,
            });
        }
    }
}
