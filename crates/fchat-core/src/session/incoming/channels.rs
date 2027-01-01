use super::super::ChatSession;
use crate::conversation::{channel_conv_key, ChatMessage, Conversation, CONSOLE_KEY};
use crate::SoundId;
use fchat_protocol::{
    ChaEntry, Channel, ChannelMember, ChannelMode, ChannelRank, OpenRoomInfo, OrsEntry,
    PublicChannelInfo,
};
use fchat_storage::{GeneralSettings, LogMessageType, TriState};
use std::cmp::Reverse;

impl ChatSession {
    pub(super) fn handle_cha(&mut self, channels: Vec<ChaEntry>) {
        self.official_channels = channels
            .into_iter()
            .map(|c| PublicChannelInfo {
                name: c.name,
                mode: c.mode,
                characters: c.characters,
            })
            .collect();
        self.official_channels
            .sort_by_cached_key(|ch| (Reverse(ch.characters), ch.name.to_lowercase()));
    }

    pub(super) fn handle_ors(&mut self, channels: Vec<OrsEntry>) {
        self.open_rooms = channels
            .into_iter()
            .map(|c| OpenRoomInfo {
                id: c.name,
                title: c.title,
                characters: c.characters,
            })
            .collect();
        self.open_rooms
            .sort_by_cached_key(|room| (Reverse(room.characters), room.title.to_lowercase()));
    }

    pub(super) fn handle_jch(
        &mut self,
        channel: String,
        character: String,
        title: String,
        general: &GeneralSettings,
    ) {
        let chan_lower = channel.to_lowercase();
        let is_self = character.eq_ignore_ascii_case(&self.own_character);
        if is_self {
            if self
                .pending_join
                .as_ref()
                .is_some_and(|id| id.eq_ignore_ascii_case(&channel))
            {
                self.pending_join = None;
            }
            let chan = self
                .channels
                .entry(chan_lower.clone())
                .or_insert_with(|| Channel::new(channel.clone(), title.clone()));
            chan.name = title.clone();
            let conv_key = channel_conv_key(&channel);
            let membership_id = self.next_membership_id;
            self.next_membership_id = self.next_membership_id.wrapping_add(1).max(1);
            if let Some(existing) = self.channel_convs.iter_mut().find(|c| c.key == conv_key) {
                existing.name = title.clone();
                existing.membership_id = membership_id;
                existing.confirmed_socket = self.socket;
                existing.mode_confirmed_socket = None;
                existing.authoritative_mode = None;
            } else {
                let saved_mode = self
                    .char_settings
                    .channel_modes
                    .get(&conv_key)
                    .copied()
                    .unwrap_or(ChannelMode::Both);
                let mut conv = Conversation::channel(channel.clone(), title.clone(), saved_mode);
                conv.membership_id = membership_id;
                conv.confirmed_socket = self.socket;
                self.drafts.restore(&mut conv);
                self.restore_backlog(&mut conv);
                self.channel_convs.push(conv);
                self.apply_channel_order();
                // Record recent channel
                self.char_settings
                    .recent_channels
                    .retain(|(id, _)| !id.eq_ignore_ascii_case(&channel));
                self.char_settings
                    .recent_channels
                    .insert(0, (channel.clone(), title.clone()));
                self.char_settings.recent_channels.truncate(50);
                self.save_char_settings();
            }
        } else if let Some(chan) = self.channels.get_mut(&chan_lower) {
            let rank = chan.member_rank(&character);
            chan.members.insert(
                character.clone(),
                ChannelMember {
                    name: character.clone(),
                    rank,
                },
            );
            let conv_key = channel_conv_key(&channel);
            let show_join = self
                .char_settings
                .conversation_settings
                .get(&conv_key)
                .map(|s| match s.join_messages {
                    TriState::True => true,
                    TriState::False => false,
                    TriState::Default => general.show_join_messages,
                })
                .unwrap_or(general.show_join_messages);
            if show_join {
                let id = self.alloc_msg_id();
                let msg = ChatMessage::new(
                    id,
                    LogMessageType::Event,
                    "",
                    format!("[user]{character}[/user] joined the channel."),
                    false,
                );
                if let Some(conv) = self.conversation_mut(&conv_key) {
                    conv.push_message(msg);
                }
            }
        }
    }

    pub(super) fn handle_lch(
        &mut self,
        channel: String,
        character: String,
        general: &GeneralSettings,
    ) {
        let chan_lower = channel.to_lowercase();
        let conv_key = channel_conv_key(&channel);
        if character.eq_ignore_ascii_case(&self.own_character) {
            self.channels.remove(&chan_lower);
            self.pending_sends.retain(|p| p.conv_key != conv_key);
            self.flush_drafts();
            self.channel_convs.retain(|c| c.key != conv_key);
            self.prune_finished_campaigns();
            if self.selected_key == conv_key {
                self.selected_key = CONSOLE_KEY.to_string();
            }
        } else if let Some(chan) = self.channels.get_mut(&chan_lower) {
            chan.members.remove(&character);
            let show_join = self
                .char_settings
                .conversation_settings
                .get(&conv_key)
                .map(|s| match s.join_messages {
                    TriState::True => true,
                    TriState::False => false,
                    TriState::Default => general.show_join_messages,
                })
                .unwrap_or(general.show_join_messages);
            if show_join {
                let id = self.alloc_msg_id();
                let msg = ChatMessage::new(
                    id,
                    LogMessageType::Event,
                    "",
                    format!("[user]{character}[/user] left the channel."),
                    false,
                );
                if let Some(conv) = self.conversation_mut(&conv_key) {
                    conv.push_message(msg);
                }
            }
        }
    }

    pub(super) fn handle_ich(
        &mut self,
        users: Vec<String>,
        channel: String,
        mode: ChannelMode,
    ) {
        let chan_lower = channel.to_lowercase();
        if let Some(chan) = self.channels.get_mut(&chan_lower) {
            chan.mode = mode;
            chan.members.clear();
            for u in users {
                let rank = chan.member_rank(&u);
                chan.members.insert(u.clone(), ChannelMember { name: u, rank });
            }
        }
        let conv_key = channel_conv_key(&channel);
        let mut stopped_runner = false;
        if let Some(conv) = self.channel_convs.iter_mut().find(|c| c.key == conv_key) {
            conv.authoritative_mode = Some(mode);
            conv.mode_confirmed_socket = self.socket;
            if mode != ChannelMode::Both {
                conv.view_mode = mode;
                conv.is_sending_ads = mode == ChannelMode::Ads;
            }
            if mode == ChannelMode::Chat && conv.ad_runner.active {
                conv.ad_runner.stop();
                conv.info_text = Some("Auto-posting stopped: room only allows chat.".into());
                stopped_runner = true;
            }
        }
        if stopped_runner {
            self.prune_finished_campaigns();
        }
        if mode == ChannelMode::Chat {
            self.cancel_queued_channel_ads(&conv_key, "Channel switched to chat only.");
        }
    }

    pub(super) fn handle_col(&mut self, channel: String, oplist: Vec<String>) {
        let chan_lower = channel.to_lowercase();
        if let Some(chan) = self.channels.get_mut(&chan_lower) {
            chan.owner = oplist.first().cloned().unwrap_or_default();
            chan.op_list = oplist.into_iter().skip(1).collect();
            // Refresh member ranks
            let owner = chan.owner.clone();
            let ops = chan.op_list.clone();
            for m in chan.members.values_mut() {
                m.rank = if !owner.is_empty() && m.name.eq_ignore_ascii_case(&owner) {
                    ChannelRank::Owner
                } else if ops.iter().any(|o| o.eq_ignore_ascii_case(&m.name)) {
                    ChannelRank::Op
                } else {
                    ChannelRank::Member
                };
            }
        }
    }

    pub(super) fn handle_cds(&mut self, channel: String, description: String) {
        if let Some(chan) = self.channels.get_mut(&channel.to_lowercase()) {
            chan.description = description;
        }
    }

    pub(super) fn handle_rmo(&mut self, mode: ChannelMode, channel: String) {
        if let Some(chan) = self.channels.get_mut(&channel.to_lowercase()) {
            chan.mode = mode;
        }
        let conv_key = channel_conv_key(&channel);
        let id = self.alloc_msg_id();
        let ev = ChatMessage::new(
            id,
            LogMessageType::Event,
            "",
            format!("Channel mode changed to {}.", mode.as_str()),
            false,
        );
        let mut stopped_runner = false;
        if let Some(conv) = self.channel_convs.iter_mut().find(|c| c.key == conv_key) {
            conv.authoritative_mode = Some(mode);
            conv.mode_confirmed_socket = self.socket;
            if mode != ChannelMode::Both {
                conv.view_mode = mode;
                conv.is_sending_ads = mode == ChannelMode::Ads;
            }
            if mode == ChannelMode::Chat && conv.ad_runner.active {
                conv.ad_runner.stop();
                conv.info_text = Some("Auto-posting stopped: room switched to chat only.".into());
                stopped_runner = true;
            }
            conv.push_message(ev);
        }
        if stopped_runner {
            self.prune_finished_campaigns();
        }
        if mode == ChannelMode::Chat {
            self.cancel_queued_channel_ads(&conv_key, "Channel switched to chat only.");
        }
    }

    pub(super) fn cancel_queued_channel_ads(&mut self, conv_key: &str, reason: &str) {
        let mut remaining = std::collections::VecDeque::with_capacity(self.pending_sends.len());
        let mut cancelled = Vec::new();
        while let Some(pending) = self.pending_sends.pop_front() {
            if pending.conv_key == conv_key && pending.is_ad {
                cancelled.push(pending);
            } else {
                remaining.push_back(pending);
            }
        }
        self.pending_sends = remaining;
        if !cancelled.is_empty() {
            if let Some(conv) = self.conversation_mut(conv_key) {
                conv.error_text = Some(reason.to_string());
            }
            for pending in cancelled {
                self.recover_pending(pending);
            }
            self.flush_drafts();
        }
    }

    pub(super) fn handle_coa(&mut self, character: String, channel: String) {
        if let Some(chan) = self.channels.get_mut(&channel.to_lowercase()) {
            if !chan
                .op_list
                .iter()
                .any(|o| o.eq_ignore_ascii_case(&character))
            {
                chan.op_list.push(character.clone());
            }
            if let Some(m) = chan.members.get_mut(&character) {
                m.rank = ChannelRank::Op;
            }
        }
        let conv_key = channel_conv_key(&channel);
        let id = self.alloc_msg_id();
        if let Some(conv) = self.conversation_mut(&conv_key) {
            conv.push_message(ChatMessage::new(
                id,
                LogMessageType::Event,
                "",
                format!("[user]{character}[/user] was promoted to channel operator."),
                false,
            ));
        }
    }

    pub(super) fn handle_cor(&mut self, character: String, channel: String) {
        if let Some(chan) = self.channels.get_mut(&channel.to_lowercase()) {
            chan.op_list.retain(|o| !o.eq_ignore_ascii_case(&character));
            if let Some(m) = chan.members.get_mut(&character) {
                m.rank = ChannelRank::Member;
            }
        }
        let conv_key = channel_conv_key(&channel);
        let id = self.alloc_msg_id();
        if let Some(conv) = self.conversation_mut(&conv_key) {
            conv.push_message(ChatMessage::new(
                id,
                LogMessageType::Event,
                "",
                format!("[user]{character}[/user] was demoted from channel operator."),
                false,
            ));
        }
    }

    pub(super) fn handle_cso(&mut self, character: String, channel: String) {
        if let Some(chan) = self.channels.get_mut(&channel.to_lowercase()) {
            chan.owner = character.clone();
            for m in chan.members.values_mut() {
                if m.name.eq_ignore_ascii_case(&character) {
                    m.rank = ChannelRank::Owner;
                } else if m.rank == ChannelRank::Owner {
                    m.rank = ChannelRank::Member;
                }
            }
        }
        let conv_key = channel_conv_key(&channel);
        let id = self.alloc_msg_id();
        if let Some(conv) = self.conversation_mut(&conv_key) {
            conv.push_message(ChatMessage::new(
                id,
                LogMessageType::Event,
                "",
                format!("[user]{character}[/user] is now the channel owner."),
                false,
            ));
        }
    }

    pub(super) fn handle_ciu(
        &mut self,
        sender: String,
        title: String,
        name: String,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        self.add_console_event(
            format!("[user]{sender}[/user] invited you to [session={title}]{name}[/session]."),
            true,
            general,
        );
        self.push_notification(
            format!("Channel Invite from {sender}"),
            format!("Invited you to {title}"),
            SoundId::Attention,
            CONSOLE_KEY.to_string(),
            false,
            general,
            window_focused,
        );
    }

    pub(super) fn handle_mod_event(
        &mut self,
        channel: &str,
        target: &str,
        text: String,
        general: &GeneralSettings,
    ) {
        let conv_key = channel_conv_key(channel);
        if target.eq_ignore_ascii_case(&self.own_character) {
            self.channels.remove(&channel.to_lowercase());
            self.flush_drafts();
            self.channel_convs.retain(|c| c.key != conv_key);
            if self.selected_key == conv_key {
                self.selected_key = CONSOLE_KEY.to_string();
            }
            self.add_console_event(format!("[{channel}] {text}"), true, general);
        } else {
            if let Some(ch) = self.channels.get_mut(&channel.to_lowercase()) {
                ch.members.remove(target);
            }
            let id = self.alloc_msg_id();
            if let Some(conv) = self.conversation_mut(&conv_key) {
                conv.push_message(ChatMessage::new(
                    id,
                    LogMessageType::Event,
                    "",
                    text,
                    false,
                ));
            }
        }
    }

    pub(super) fn handle_join_error(&mut self, number: i32) {
        let Some(id) = self.pending_join.take() else {
            return;
        };
        // Only "Could not locate the requested channel" is permanent.
        if number != 26 {
            return;
        }
        let settings = &mut self.char_settings;
        let mut changed = false;
        for channels in std::iter::once(&mut settings.pinned_channels).chain(
            settings.channel_groups.iter_mut().map(|group| &mut group.channels),
        ) {
            let before = channels.len();
            channels.retain(|channel| !channel.eq_ignore_ascii_case(&id));
            changed |= channels.len() != before;
        }
        if changed {
            self.join_queue.retain(|channel| !channel.eq_ignore_ascii_case(&id));
            self.save_char_settings();
        }
    }
}
