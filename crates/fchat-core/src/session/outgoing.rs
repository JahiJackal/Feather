use super::{AdPostOutcome, ChatSession, ConnectionStatus, PendingSend, POST_THROTTLE_MS};
use crate::commands::{
    indented_command_name, is_action_text, is_slash_command, is_warn_text, parse_slash_command,
    CommandContext, ParsedCommandAction,
};
use crate::conversation::{ChatMessage, ConversationKind};
use fchat_bbcode::format_eicon_message;
use fchat_protocol::{ChannelMode, ClientCommand, Status, TypingStatus};
use fchat_storage::{GeneralSettings, LogMessageType};
use std::time::{Duration, Instant};

impl ChatSession {
    /// Update local typing indicator when the user types in a PM conversation.
    pub fn notify_pm_input_changed(&mut self, conv_key: &str) {
        let mut to_send: Option<(String, TypingStatus)> = None;
        if let Some(conv) = self.private_convs.iter_mut().find(|c| c.key == conv_key) {
            let has_text = !conv.entered_chat.is_empty();
            if has_text {
                if conv.own_typing_status != TypingStatus::Typing {
                    conv.own_typing_status = TypingStatus::Typing;
                    if let Some(p) = &conv.partner {
                        to_send = Some((p.clone(), TypingStatus::Typing));
                    }
                }
                conv.own_typing_updated_at = Some(Instant::now());
            } else if conv.own_typing_status != TypingStatus::Clear {
                conv.own_typing_status = TypingStatus::Clear;
                conv.own_typing_updated_at = None;
                if let Some(p) = &conv.partner {
                    to_send = Some((p.clone(), TypingStatus::Clear));
                }
            }
        }
        if let Some((character, status)) = to_send {
            self.send_protocol(ClientCommand::Tpn { character, status });
        }
    }

    /// Send the current input text from the specified conversation (handles slash commands, `/me`, `/warn`, ads, throttling).
    pub fn send_input(&mut self, conv_key: &str, general: &GeneralSettings) {
        let is_channel_ad = self
            .conversation(conv_key)
            .is_some_and(|c| c.kind == ConversationKind::Channel && c.is_sending_ads);
        if is_channel_ad {
            let _ = self.post_ad(conv_key, general);
            return;
        }
        self.submit_input(conv_key, general);
        self.flush_drafts();
    }

    /// Dedicated submission path for manual RP ads. Never interprets ad text as a
    /// slash command; rejects leading slashes with the draft intact.
    pub fn post_ad(&mut self, conv_key: &str, general: &GeneralSettings) -> AdPostOutcome {
        let (raw_text, membership_id, active_runner, cooldown_rem) = {
            let Some(conv) = self.conversation(conv_key) else {
                return AdPostOutcome::Blocked("Channel is closed.".into());
            };
            if conv.kind != ConversationKind::Channel {
                return AdPostOutcome::Blocked("RP ads can only be posted in channels.".into());
            }
            (
                conv.entered_ad.clone(),
                conv.membership_id,
                conv.ad_runner.active,
                conv.ad_runner.remaining_manual_cooldown_secs(),
            )
        };

        if let Some(conv) = self.conversation_mut(conv_key) {
            conv.indented_warning_text = None;
            conv.error_text = None;
            conv.info_text = None;
        }

        let formatted = match self.validate_ad_body(&raw_text) {
            Ok(f) => f,
            Err(err) => {
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv.error_text = Some(err.clone());
                }
                return AdPostOutcome::Blocked(err);
            }
        };

        let cid = match self.channel_allows_ads_now(conv_key) {
            Ok(cid) => cid,
            Err(err) => {
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv.error_text = Some(err.clone());
                }
                return AdPostOutcome::Blocked(err);
            }
        };

        if active_runner {
            let err = "Stop auto-posting ads before manually posting an ad.".to_string();
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.error_text = Some(err.clone());
            }
            return AdPostOutcome::Blocked(err);
        }
        if cooldown_rem > 0 {
            let err = format!(
                "Please wait {cooldown_rem}s before posting another ad in this channel."
            );
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.error_text = Some(err.clone());
            }
            return AdPostOutcome::Blocked(err);
        }

        let should_queue = !self.pending_sends.is_empty()
            || self
                .last_post_at
                .map(|last| last.elapsed() < Duration::from_millis(POST_THROTTLE_MS))
                .unwrap_or(false);
        if should_queue {
            self.pending_sends.push_back(PendingSend {
                conv_key: conv_key.to_string(),
                kind: ConversationKind::Channel,
                channel_id: Some(cid),
                partner: None,
                raw_text,
                formatted,
                is_ad: true,
                socket: self.socket,
                membership_id,
            });
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.entered_ad.clear();
                conv.info_text = Some("Ad queued for delivery.".into());
            }
            self.flush_drafts();
            return AdPostOutcome::Queued;
        }

        if self.send_formatted_message(
            conv_key,
            ConversationKind::Channel,
            Some(&cid),
            None,
            &raw_text,
            &formatted,
            true,
            general,
        ) {
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.entered_ad.clear();
            }
            self.flush_drafts();
            AdPostOutcome::Sent
        } else {
            let err = self
                .conversation(conv_key)
                .and_then(|c| c.error_text.clone())
                .unwrap_or_else(|| "Could not send ad.".into());
            AdPostOutcome::Uncertain(err)
        }
    }

    /// Explicit slash-command execution path (usable even in ads-only rooms without posting an ad).
    pub fn run_channel_command(
        &mut self,
        conv_key: &str,
        raw_cmd: &str,
        _general: &GeneralSettings,
    ) -> Result<(), String> {
        let trimmed = raw_cmd.trim();
        if !is_slash_command(trimmed) {
            return Err("Commands must start with '/'.".into());
        }
        let (kind, channel_id, partner) = {
            let Some(conv) = self.conversation(conv_key) else {
                return Err("Conversation is closed.".into());
            };
            (conv.kind, conv.channel_id.clone(), conv.partner.clone())
        };
        let ctx = match kind {
            ConversationKind::Console => CommandContext::Console,
            ConversationKind::Channel => CommandContext::Channel,
            ConversationKind::Private => CommandContext::Private,
        };
        let action =
            parse_slash_command(trimmed, ctx, channel_id.as_deref(), partner.as_deref());
        match action {
            ParsedCommandAction::SendProtocol(cmd) => {
                if !self.send_from_composer(conv_key, cmd) {
                    return Err("Not connected to F-Chat.".into());
                }
                Ok(())
            }
            ParsedCommandAction::OpenPrivate(target) => {
                let key = self.ensure_private_conversation(&target);
                self.select_conversation(&key);
                Ok(())
            }
            ParsedCommandAction::CloseCurrent => {
                self.close_conversation(conv_key);
                Ok(())
            }
            ParsedCommandAction::ClearCurrent => {
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv.clear();
                }
                Ok(())
            }
            ParsedCommandAction::ShowIgnoreList => {
                let text = if self.ignore_list.is_empty() {
                    "Your ignore list is empty.".to_string()
                } else {
                    format!("Ignored characters: {}", self.ignore_list.join(", "))
                };
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv.info_text = Some(text);
                }
                Ok(())
            }
            ParsedCommandAction::ShowChannelCode => {
                if let Some(cid) = channel_id {
                    let title = self
                        .conversation(conv_key)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| cid.clone());
                    let code = format!("[session={title}]{cid}[/session]");
                    self.pending_clipboard = Some(code.clone());
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.info_text = Some(format!("Copied channel code: {code}"));
                    }
                }
                Ok(())
            }
            ParsedCommandAction::Info(msg) => {
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv.info_text = Some(msg);
                }
                Ok(())
            }
            ParsedCommandAction::Error(err) => {
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv.error_text = Some(err.clone());
                }
                Err(err)
            }
        }
    }

    fn submit_input(&mut self, conv_key: &str, general: &GeneralSettings) {
        let (kind, channel_id, partner, is_sending_ads, raw_text, prev_indented_warn) = {
            let Some(conv) = self.conversation(conv_key) else {
                return;
            };
            (
                conv.kind,
                conv.channel_id.clone(),
                conv.partner.clone(),
                conv.is_sending_ads,
                conv.entered_text().to_string(),
                conv.indented_warning_text.clone(),
            )
        };

        if raw_text.trim().is_empty() {
            return;
        }

        // Check Horizon's indented command guard (e.g. ` /me hi`)
        if let Some(cmd_name) = indented_command_name(&raw_text) {
            if prev_indented_warn.as_deref() != Some(raw_text.as_str()) {
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv.indented_warning_text = Some(raw_text.clone());
                    conv.info_text = Some(format!(
                        "Warning: Leading spaces before '{cmd_name}'. Press Enter again to send literally, or remove the spaces."
                    ));
                }
                return;
            }
        }
        if let Some(conv) = self.conversation_mut(conv_key) {
            conv.indented_warning_text = None;
            conv.error_text = None;
            conv.info_text = None;
        }

        // Slash command dispatch
        if is_slash_command(&raw_text) {
            let ctx = match kind {
                ConversationKind::Console => CommandContext::Console,
                ConversationKind::Channel => CommandContext::Channel,
                ConversationKind::Private => CommandContext::Private,
            };
            let action =
                parse_slash_command(&raw_text, ctx, channel_id.as_deref(), partner.as_deref());
            match action {
                ParsedCommandAction::SendProtocol(cmd) => {
                    if !self.send_from_composer(conv_key, cmd) {
                        return;
                    }
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.last_sent = raw_text;
                        conv.entered_text_mut().clear();
                    }
                }
                ParsedCommandAction::OpenPrivate(target) => {
                    let key = self.ensure_private_conversation(&target);
                    self.select_conversation(&key);
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.entered_text_mut().clear();
                    }
                }
                ParsedCommandAction::CloseCurrent => {
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.entered_text_mut().clear();
                    }
                    self.close_conversation(conv_key);
                }
                ParsedCommandAction::ClearCurrent => {
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.clear();
                        conv.entered_text_mut().clear();
                    }
                }
                ParsedCommandAction::ShowIgnoreList => {
                    let text = if self.ignore_list.is_empty() {
                        "Your ignore list is empty.".to_string()
                    } else {
                        format!("Ignored characters: {}", self.ignore_list.join(", "))
                    };
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.info_text = Some(text);
                        conv.entered_text_mut().clear();
                    }
                }
                ParsedCommandAction::ShowChannelCode => {
                    if let Some(cid) = channel_id {
                        let title = self
                            .conversation(conv_key)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| cid.clone());
                        let code = format!("[session={title}]{cid}[/session]");
                        self.pending_clipboard = Some(code.clone());
                        if let Some(conv) = self.conversation_mut(conv_key) {
                            conv.info_text = Some(format!("Copied channel code: {code}"));
                            conv.entered_text_mut().clear();
                        }
                    }
                }
                ParsedCommandAction::Info(msg) => {
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.info_text = Some(msg);
                        conv.entered_text_mut().clear();
                    }
                }
                ParsedCommandAction::Error(err) => {
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv.error_text = Some(err);
                    }
                }
            }
            return;
        }

        // Regular chat / ad sending
        if kind == ConversationKind::Console {
            self.console.error_text =
                Some("You cannot send chat messages in the Console tab. Use a /command.".into());
            return;
        }

        if self.status != ConnectionStatus::Connected {
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.error_text = Some("Not connected to F-Chat.".into());
            }
            return;
        }

        let formatted = format_eicon_message(&raw_text);
        let max_bytes = match kind {
            ConversationKind::Channel if is_sending_ads => self.vars.lfrp_max,
            ConversationKind::Channel => self.vars.chat_max,
            ConversationKind::Private => self.vars.priv_max,
            ConversationKind::Console => 0,
        };
        if formatted.len() > max_bytes {
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.error_text = Some(format!(
                    "Message exceeds server limit ({} / {} bytes).",
                    formatted.len(),
                    max_bytes
                ));
            }
            return;
        }

        // Post throttle (1250ms): queue the message for background delivery instead of
        // rejecting it with a "please wait" warning. Messages stay in order by queueing
        // whenever other sends are already pending.
        let should_queue = !self.pending_sends.is_empty()
            || self
                .last_post_at
                .map(|last| last.elapsed() < Duration::from_millis(POST_THROTTLE_MS))
                .unwrap_or(false);
        if should_queue {
            let membership_id = self
                .conversation(conv_key)
                .map(|c| c.membership_id)
                .unwrap_or(0);
            self.pending_sends.push_back(PendingSend {
                conv_key: conv_key.to_string(),
                kind,
                channel_id,
                partner,
                raw_text,
                formatted,
                is_ad: is_sending_ads,
                socket: self.socket,
                membership_id,
            });
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.entered_text_mut().clear();
            }
            return;
        }

        if self.send_formatted_message(
            conv_key,
            kind,
            channel_id.as_deref(),
            partner.as_deref(),
            &raw_text,
            &formatted,
            is_sending_ads,
            general,
        ) {
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.entered_text_mut().clear();
            }
        }
    }

    fn send_from_composer(&mut self, conv_key: &str, cmd: ClientCommand) -> bool {
        if self.status == ConnectionStatus::Connected && self.try_send_protocol(cmd) {
            return true;
        }
        if let Some(conv) = self.conversation_mut(conv_key) {
            conv.error_text = Some("Not connected to F-Chat.".into());
        }
        false
    }

    /// Send a formatted message (private/channel/ad) to the server and record it as an
    /// outgoing message. Sets `conv.error_text` and returns when validation fails.
    #[allow(clippy::too_many_arguments)]
    fn send_formatted_message(
        &mut self,
        conv_key: &str,
        kind: ConversationKind,
        channel_id: Option<&str>,
        partner: Option<&str>,
        raw_text: &str,
        formatted: &str,
        is_ad: bool,
        general: &GeneralSettings,
    ) -> bool {
        match kind {
            ConversationKind::Private => {
                let Some(recipient) = partner else {
                    return false;
                };
                let char_check = self.with_character(recipient, |ch| (ch.status, ch.is_ignored));
                if let Some((st, is_ignored)) = char_check {
                    if st == Status::Offline {
                        if let Some(conv) = self.conversation_mut(conv_key) {
                            conv.error_text = Some(format!("{recipient} is offline."));
                        }
                        return false;
                    }
                    if is_ignored {
                        if let Some(conv) = self.conversation_mut(conv_key) {
                            conv.error_text = Some(format!("You are ignoring {recipient}."));
                        }
                        return false;
                    }
                }

                if !self.send_from_composer(
                    conv_key,
                    ClientCommand::Pri {
                        recipient: recipient.to_string(),
                        message: formatted.to_string(),
                    },
                ) {
                    return false;
                }
                self.last_post_at = Some(Instant::now());

                let (msg_type, display_text) = classify_outgoing_text(formatted, false);
                let msg_id = self.alloc_msg_id();
                let msg = ChatMessage::new(
                    msg_id,
                    msg_type,
                    self.own_character.clone(),
                    display_text,
                    true,
                );
                let mut conv_name = recipient.to_string();
                if let Some(conv) = self.conversation_mut(conv_key) {
                    conv_name = conv.name.clone();
                    conv.last_sent = raw_text.to_string();
                    conv.own_typing_status = TypingStatus::Clear;
                    conv.own_typing_updated_at = None;
                    conv.push_message(msg.clone());
                }
                self.maybe_log(
                    conv_key,
                    &conv_name,
                    ConversationKind::Private,
                    &msg,
                    general,
                );
            }
            ConversationKind::Channel => {
                let Some(cid) = channel_id else { return false };
                if is_ad {
                    if let Err(err) = self.channel_allows_ads_now(conv_key) {
                        if let Some(conv) = self.conversation_mut(conv_key) {
                            conv.error_text = Some(err);
                        }
                        return false;
                    }
                    if let Err(err) = self.validate_ad_body(raw_text) {
                        if let Some(conv) = self.conversation_mut(conv_key) {
                            conv.error_text = Some(err);
                        }
                        return false;
                    }
                    // Enforce manual ad cooldown & block while auto-ads active
                    let (active, rem) = self
                        .conversation(conv_key)
                        .map(|c| {
                            (
                                c.ad_runner.active,
                                c.ad_runner.remaining_manual_cooldown_secs(),
                            )
                        })
                        .unwrap_or((false, 0));
                    if active {
                        if let Some(conv) = self.conversation_mut(conv_key) {
                            conv.error_text =
                                Some("Stop auto-posting ads before manually posting an ad.".into());
                        }
                        return false;
                    }
                    if rem > 0 {
                        if let Some(conv) = self.conversation_mut(conv_key) {
                            conv.error_text = Some(format!(
                                "Please wait {rem}s before posting another ad in this channel."
                            ));
                        }
                        return false;
                    }

                    if !self.send_from_composer(
                        conv_key,
                        ClientCommand::Lrp {
                            channel: cid.to_string(),
                            message: formatted.to_string(),
                        },
                    ) {
                        return false;
                    }
                    self.last_post_at = Some(Instant::now());
                    let lfrp_flood = self.vars.lfrp_flood.max(600.0) as u64;
                    let msg_id = self.alloc_msg_id();
                    let msg = ChatMessage::new(
                        msg_id,
                        LogMessageType::Ad,
                        self.own_character.clone(),
                        formatted.to_string(),
                        true,
                    );
                    let mut conv_name = cid.to_string();
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv_name = conv.name.clone();
                        conv.last_sent = raw_text.to_string();
                        conv.ad_runner.manual_cooldown_until =
                            Some(Instant::now() + Duration::from_secs(lfrp_flood));
                        conv.push_message(msg.clone());
                    }
                    self.maybe_log(
                        conv_key,
                        &conv_name,
                        ConversationKind::Channel,
                        &msg,
                        general,
                    );
                } else {
                    if let Some(conv) = self.conversation(conv_key) {
                        if conv.authoritative_mode == Some(ChannelMode::Ads) {
                            if let Some(conv) = self.conversation_mut(conv_key) {
                                conv.error_text =
                                    Some("This channel only allows RP ads.".into());
                            }
                            return false;
                        }
                    }
                    if !self.send_from_composer(
                        conv_key,
                        ClientCommand::Msg {
                            channel: cid.to_string(),
                            message: formatted.to_string(),
                        },
                    ) {
                        return false;
                    }
                    self.last_post_at = Some(Instant::now());
                    let can_warn = self.is_op_in_channel(cid, &self.own_character);
                    let (msg_type, display_text) = classify_outgoing_text(formatted, can_warn);
                    let msg_id = self.alloc_msg_id();
                    let msg = ChatMessage::new(
                        msg_id,
                        msg_type,
                        self.own_character.clone(),
                        display_text,
                        true,
                    );
                    let mut conv_name = cid.to_string();
                    if let Some(conv) = self.conversation_mut(conv_key) {
                        conv_name = conv.name.clone();
                        conv.last_sent = raw_text.to_string();
                        conv.push_message(msg.clone());
                    }
                    self.maybe_log(
                        conv_key,
                        &conv_name,
                        ConversationKind::Channel,
                        &msg,
                        general,
                    );
                }
            }
            ConversationKind::Console => return false,
        }
        if self.record_eicons(formatted) {
            self.save_char_settings();
        }
        true
    }

    /// Send the next queued message once connected and the throttle allows. Returns true if a message was sent.
    pub(super) fn process_pending_sends(&mut self, general: &GeneralSettings) -> bool {
        if self.status != ConnectionStatus::Connected || self.pending_sends.is_empty() {
            return false;
        }
        let throttled = self
            .last_post_at
            .map(|t| t.elapsed() < Duration::from_millis(POST_THROTTLE_MS))
            .unwrap_or(false);
        if throttled {
            return false;
        }
        let pending = self.pending_sends.pop_front().unwrap();
        let stale = pending.is_ad
            && (pending.socket != self.socket
                || self.conversation(&pending.conv_key).is_none_or(|c| {
                    c.membership_id != pending.membership_id || c.confirmed_socket != self.socket
                }));
        if stale {
            if let Some(conv) = self.conversation_mut(&pending.conv_key) {
                conv.error_text = Some(
                    "Queued message was cancelled because the room membership or connection changed."
                        .into(),
                );
            }
            self.recover_pending(pending);
            self.flush_drafts();
            return true;
        }
        // The input may already hold the next draft. Only the original submit clears it.
        if !self.send_formatted_message(
            &pending.conv_key,
            pending.kind,
            pending.channel_id.as_deref(),
            pending.partner.as_deref(),
            &pending.raw_text,
            &pending.formatted,
            pending.is_ad,
            general,
        ) {
            self.recover_pending(pending);
            self.flush_drafts();
        }
        true
    }
}

pub(super) fn classify_outgoing_text(raw: &str, can_warn: bool) -> (LogMessageType, String) {
    if is_action_text(raw) {
        let stripped = if raw.len() > 4 && raw.as_bytes()[3] == b' ' {
            &raw[4..]
        } else {
            &raw[3..]
        };
        (LogMessageType::Action, stripped.to_string())
    } else if can_warn && is_warn_text(raw) {
        let stripped = raw.get(6..).unwrap_or("").trim_start();
        (LogMessageType::Warn, stripped.to_string())
    } else {
        (LogMessageType::Message, raw.to_string())
    }
}
