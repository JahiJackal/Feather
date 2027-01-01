use super::super::outgoing::classify_outgoing_text;
use super::super::ChatSession;
use crate::conversation::{
    channel_conv_key, matches_highlight_words, ChatMessage, ConversationKind, CONSOLE_KEY,
};
use crate::SoundId;
use fchat_protocol::{ChannelMode, ClientCommand, RllPayload, TypingStatus};
use fchat_storage::{GeneralSettings, LogMessageType, TriState};

impl ChatSession {
    pub(super) fn handle_msg(
        &mut self,
        character: String,
        message: String,
        channel: String,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        if self.is_ignored(&character) {
            return;
        }
        let conv_key = channel_conv_key(&channel);
        let can_warn = self.is_op_in_channel(&channel, &character);
        let (msg_type, display_text) = classify_outgoing_text(&message, can_warn);
        let id = self.alloc_msg_id();
        let mut msg =
            ChatMessage::new(id, msg_type, character.clone(), display_text.clone(), false);

        // Highlight / Mention check (Horizon priority cascade)
        let (is_highlight, always_notify, notify_disabled, muted, view_mode, conv_name) = {
            let cset = self.char_settings.conversation_settings.get(&conv_key);
            let mut words = Vec::new();
            let use_defaults = cset.map(|s| s.default_highlights).unwrap_or(true);
            if let Some(s) = cset {
                words.extend(s.highlight_words.clone());
            }
            if use_defaults {
                words.extend(general.highlight_words.clone());
                words.extend(self.char_settings.highlight_words.clone());
            }
            let hl_self = cset
                .map(|s| match s.highlight {
                    TriState::True => true,
                    TriState::False => false,
                    TriState::Default => general.highlight_self,
                })
                .unwrap_or(general.highlight_self);
            if hl_self {
                words.push(self.own_character.clone());
            }

            let word_hit = matches_highlight_words(&display_text, &words);
            let user_hit = general
                .highlight_users
                .iter()
                .chain(self.char_settings.highlight_users.iter())
                .chain(cset.iter().flat_map(|s| s.highlight_users.iter()))
                .any(|u| u.eq_ignore_ascii_case(&character));
            let notify_always = cset.map(|s| s.notify == TriState::True).unwrap_or(false);
            let notify_never = cset.map(|s| s.notify == TriState::False).unwrap_or(false);
            let muted = cset.map(|s| s.muted).unwrap_or(false);
            let (vm, cname) = self
                .conversation(&conv_key)
                .map(|c| (c.view_mode, c.name.clone()))
                .unwrap_or((ChannelMode::Both, channel.clone()));
            (
                word_hit || user_hit,
                notify_always,
                notify_never,
                muted,
                vm,
                cname,
            )
        };

        msg.is_highlight = is_highlight;

        let unfocused = self.selected_key != conv_key || !window_focused;
        if let Some(conv) = self.conversation_mut(&conv_key) {
            conv.push_message(msg.clone());
            if !muted && unfocused {
                if is_highlight || always_notify {
                    conv.mark_activity(!notify_disabled, is_highlight);
                } else if view_mode != ChannelMode::Ads {
                    conv.mark_unread(false);
                }
            }
        }
        self.maybe_log(
            &conv_key,
            &conv_name,
            ConversationKind::Channel,
            &msg,
            general,
        );

        if !muted && !notify_disabled && (is_highlight || always_notify) {
            if is_highlight {
                self.add_console_event(
                    format!(
                        "[user]{character}[/user] mentioned you in [session={conv_name}]{channel}[/session]: {display_text}"
                    ),
                    false,
                    general,
                );
            }
            self.push_notification(
                format!("{character} in {conv_name}"),
                display_text,
                SoundId::Attention,
                conv_key,
                true,
                general,
                window_focused,
            );
        }
    }

    pub(super) fn handle_lrp(
        &mut self,
        character: String,
        message: String,
        channel: String,
        general: &GeneralSettings,
    ) {
        if self.is_ignored(&character)
            || general.is_vanished(&character)
            || self
                .char_settings
                .hidden_users
                .iter()
                .any(|u| u.eq_ignore_ascii_case(&character))
        {
            return;
        }
        let conv_key = channel_conv_key(&channel);
        let id = self.alloc_msg_id();
        let msg = ChatMessage::new(
            id,
            LogMessageType::Ad,
            character.clone(),
            message.clone(),
            false,
        );
        let mut conv_name = channel.clone();
        if let Some(conv) = self.conversation_mut(&conv_key) {
            conv_name = conv.name.clone();
            conv.push_message(msg.clone());
        }
        self.record_user_ad(&character, &channel, &conv_name, msg.time, &message);
        self.maybe_log(
            &conv_key,
            &conv_name,
            ConversationKind::Channel,
            &msg,
            general,
        );
    }

    pub(super) fn handle_pri(
        &mut self,
        character: String,
        message: String,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        if self.is_ignored(&character) {
            self.send_protocol(ClientCommand::IgnNotify {
                character: character.clone(),
            });
            return;
        }
        let conv_key = self.ensure_private_conversation(&character);
        let mut accepted = false;
        let visible = if let Some((visible, packet)) =
            fchat_protocol::shared_visualiser::Packet::extract(&message)
        {
            if let Some(conv) = self.conversation_mut(&conv_key) {
                accepted = crate::shared_visualiser::Sharing::receive(&mut conv.sharing, packet);
            }
            visible
        } else {
            &message
        };
        let (msg_type, display_text) = classify_outgoing_text(visible, false);
        let id = self.alloc_msg_id();
        let mut msg =
            ChatMessage::new(id, msg_type, character.clone(), display_text.clone(), false);
        let (muted, notify_disabled) = self
            .char_settings
            .conversation_settings
            .get(&conv_key)
            .map(|s| (s.muted, s.notify == TriState::False))
            .unwrap_or((false, false));

        let unfocused = self.selected_key != conv_key || !window_focused;
        if let Some(conv) = self.conversation_mut(&conv_key) {
            conv.typing_status = TypingStatus::Clear;
            conv.push_message(msg.clone());
            if !muted && unfocused {
                conv.mark_unread(!notify_disabled);
            }
        }
        if accepted {
            msg.text.push_str(&message[visible.len()..]);
        }
        self.maybe_log(
            &conv_key,
            &character,
            ConversationKind::Private,
            &msg,
            general,
        );
        if !muted && !notify_disabled {
            self.push_notification(
                character,
                display_text,
                SoundId::Attention,
                conv_key,
                true,
                general,
                window_focused,
            );
        }
    }

    pub(super) fn handle_rll(
        &mut self,
        payload: RllPayload,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        match payload {
            RllPayload::Dice {
                channel,
                recipient,
                character,
                message,
                ..
            } => {
                if self.is_ignored(&character) {
                    return;
                }
                let (conv_key, kind, conv_name) =
                    self.resolve_rll_target(channel, recipient, &character);
                let id = self.alloc_msg_id();
                let is_own = character.eq_ignore_ascii_case(&self.own_character);
                let msg = ChatMessage::new(id, LogMessageType::Roll, character, message, is_own);
                if let Some(conv) = self.conversation_mut(&conv_key) {
                    conv.push_message(msg.clone());
                }
                self.maybe_log(&conv_key, &conv_name, kind, &msg, general);
            }
            RllPayload::Bottle {
                channel,
                recipient,
                character,
                target,
                message,
            } => {
                if self.is_ignored(&character) {
                    return;
                }
                let is_target_self = target.eq_ignore_ascii_case(&self.own_character);
                let (conv_key, kind, conv_name) =
                    self.resolve_rll_target(channel, recipient, &character);
                let id = self.alloc_msg_id();
                let is_own = character.eq_ignore_ascii_case(&self.own_character);
                let mut msg = ChatMessage::new(
                    id,
                    LogMessageType::Roll,
                    character.clone(),
                    message.clone(),
                    is_own,
                );
                msg.is_highlight = is_target_self;
                let unfocused = self.selected_key != conv_key || !window_focused;
                if let Some(conv) = self.conversation_mut(&conv_key) {
                    conv.push_message(msg.clone());
                    if is_target_self && unfocused {
                        conv.mark_unread(true);
                    }
                }
                self.maybe_log(&conv_key, &conv_name, kind, &msg, general);
                if is_target_self {
                    self.push_notification(
                        format!("Bottle spin in {conv_name}"),
                        message,
                        SoundId::Attention,
                        conv_key,
                        true,
                        general,
                        window_focused,
                    );
                }
            }
        }
    }

    fn resolve_rll_target(
        &mut self,
        channel: Option<String>,
        recipient: Option<String>,
        character: &str,
    ) -> (String, ConversationKind, String) {
        if let Some(ch) = channel {
            let k = channel_conv_key(&ch);
            let n = self.conversation(&k).map(|c| c.name.clone()).unwrap_or(ch);
            (k, ConversationKind::Channel, n)
        } else if let Some(recip) = recipient {
            let partner = if character.eq_ignore_ascii_case(&self.own_character) {
                recip
            } else {
                character.to_string()
            };
            let k = self.ensure_private_conversation(&partner);
            (k, ConversationKind::Private, partner)
        } else {
            (
                CONSOLE_KEY.to_string(),
                ConversationKind::Console,
                "Console".into(),
            )
        }
    }
}
