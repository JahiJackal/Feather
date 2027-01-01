use super::{ChatSession, ConnectionStatus, POST_THROTTLE_MS};
use crate::{
    shared_visualiser::{Sharing, WINDOW},
    ChatMessage, ConversationKind,
};
use fchat_protocol::{ClientCommand, Status};
use fchat_storage::{GeneralSettings, LogMessageType};
use std::time::{Duration, Instant};

impl ChatSession {
    pub(super) fn pause_visualisers(&mut self) {
        for dm in &mut self.private_convs {
            if let Some(state) = dm.sharing.as_mut() {
                state.paused = Some("Disconnected");
            }
        }
    }

    pub fn visualiser_due(&self, key: &str) -> Option<Instant> {
        let due = self.conversation(key)?.sharing.as_ref()?.due()?;
        Some(due.max(*self.visualiser_cooldowns.get(key).unwrap_or(&due)))
    }

    /// Automatic actions share the post throttle but never enter the user's
    /// draft recovery queue or mutate typing state, history recall or the editor.
    pub(super) fn send_visualiser(&mut self, general: &GeneralSettings, now: Instant) -> bool {
        self.visualiser_cooldowns
            .retain(|_, deadline| *deadline > now);
        if self.status != ConnectionStatus::Connected
            || !self.pending_sends.is_empty()
            || self.last_post_at.is_some_and(|t| {
                now.saturating_duration_since(t) < Duration::from_millis(POST_THROTTLE_MS)
            })
        {
            return false;
        }
        let Some((index, _)) = self
            .private_convs
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let s = c.sharing.as_ref()?;
                let due = s.due()?;
                (s.paused.is_none()
                    && due <= now
                    && !self.visualiser_cooldowns.contains_key(&c.key))
                .then_some((i, due))
            })
            .min_by_key(|(_, due)| *due)
        else {
            return false;
        };
        let dm = &self.private_convs[index];
        let key = dm.key.clone();
        let partner = dm.name.clone();
        let Some((message, text)) = dm.sharing.as_ref().and_then(|s| s.outgoing(&partner)) else {
            return false;
        };
        let error = if self.is_ignored(&partner)
            || self
                .with_character(&partner, |c| c.is_ignored || c.status == Status::Offline)
                .unwrap_or(false)
        {
            Some("Partner unavailable")
        } else if message.len() > self.vars.priv_max {
            Some("Action exceeds the DM byte limit")
        } else if !self.try_send_protocol(ClientCommand::Pri {
            recipient: partner.clone(),
            message: message.clone(),
        }) {
            Some("Unable to send")
        } else {
            None
        };
        if let Some(reason) = error {
            if let Some(s) = self.private_convs[index].sharing.as_mut() {
                s.paused = Some(reason);
            }
            return true;
        }
        self.last_post_at = Some(now);
        self.visualiser_cooldowns.insert(key.clone(), now + WINDOW);
        let mut msg = ChatMessage::new(
            self.alloc_msg_id(),
            LogMessageType::Action,
            self.own_character.clone(),
            text,
            true,
        );
        let dm = &mut self.private_convs[index];
        Sharing::sent(&mut dm.sharing);
        dm.push_message(msg.clone());
        msg.text = message.trim_start_matches("/me ").to_owned();
        self.maybe_log(&key, &partner, ConversationKind::Private, &msg, general);
        true
    }
}
