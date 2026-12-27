use super::ChatSession;
use crate::conversation::{ChatMessage, Conversation, UnreadState, CONSOLE_KEY};
use fchat_protocol::{ClientCommand, TypingStatus};
use std::collections::HashSet;

impl ChatSession {
    pub fn total_unread_mentions(&self) -> usize {
        let mut total = self.console.unread_count;
        for c in &self.private_convs {
            total += c.unread_count;
        }
        for c in &self.channel_convs {
            total += c.unread_count;
        }
        total
    }

    pub fn character_tab_alerts(&self) -> usize {
        self.private_convs
            .iter()
            .chain(&self.channel_convs)
            .map(|c| c.unread_mentions)
            .sum()
    }

    pub fn has_any_unread(&self) -> bool {
        self.console.unread != UnreadState::None
            || self
                .private_convs
                .iter()
                .any(|c| c.unread != UnreadState::None)
            || self
                .channel_convs
                .iter()
                .any(|c| c.unread != UnreadState::None)
    }

    pub fn select_conversation(&mut self, key: &str) {
        if self.selected_key == key {
            if let Some(c) = self.conversation_mut(key) {
                c.mark_read();
            }
            return;
        }
        if let Some(prev) = self.conversation_mut(&self.selected_key.clone()) {
            prev.mark_read();
        }
        self.selected_key = key.to_string();
        if let Some(next) = self.conversation_mut(key) {
            next.mark_read();
        }
        // Push to navigation history (cap at 50)
        if self.nav_index + 1 < self.nav_history.len() {
            self.nav_history.truncate(self.nav_index + 1);
        }
        self.nav_history.push(key.to_string());
        if self.nav_history.len() > 50 {
            self.nav_history.remove(0);
        }
        self.nav_index = self.nav_history.len().saturating_sub(1);
    }

    pub fn navigate_back(&mut self) {
        if self.nav_index > 0 {
            self.nav_index -= 1;
            let key = self.nav_history[self.nav_index].clone();
            if self.conversation(&key).is_some() {
                if let Some(prev) = self.conversation_mut(&self.selected_key.clone()) {
                    prev.mark_read();
                }
                self.selected_key = key.clone();
                if let Some(c) = self.conversation_mut(&key) {
                    c.mark_read();
                }
            }
        }
    }

    pub fn navigate_forward(&mut self) {
        if self.nav_index + 1 < self.nav_history.len() {
            self.nav_index += 1;
            let key = self.nav_history[self.nav_index].clone();
            if self.conversation(&key).is_some() {
                if let Some(prev) = self.conversation_mut(&self.selected_key.clone()) {
                    prev.mark_read();
                }
                self.selected_key = key.clone();
                if let Some(c) = self.conversation_mut(&key) {
                    c.mark_read();
                }
            }
        }
    }

    pub fn conversation(&self, key: &str) -> Option<&Conversation> {
        if key == CONSOLE_KEY {
            return Some(&self.console);
        }
        if let Some(c) = self.private_convs.iter().find(|c| c.key == key) {
            return Some(c);
        }
        self.channel_convs.iter().find(|c| c.key == key)
    }

    pub fn conversation_mut(&mut self, key: &str) -> Option<&mut Conversation> {
        if key == CONSOLE_KEY {
            return Some(&mut self.console);
        }
        if let Some(c) = self.private_convs.iter_mut().find(|c| c.key == key) {
            return Some(c);
        }
        self.channel_convs.iter_mut().find(|c| c.key == key)
    }

    pub fn active_conversation(&self) -> &Conversation {
        self.conversation(&self.selected_key)
            .unwrap_or(&self.console)
    }

    pub fn active_conversation_mut(&mut self) -> &mut Conversation {
        let key = self.selected_key.clone();
        if self.conversation(&key).is_none() {
            self.selected_key = CONSOLE_KEY.to_string();
            return &mut self.console;
        }
        self.conversation_mut(&key).unwrap()
    }

    pub fn ensure_private_conversation(&mut self, partner: &str) -> String {
        let key = partner.to_lowercase();
        if !self.private_convs.iter().any(|c| c.key == key) {
            let mut conv = Conversation::private(partner);
            self.drafts.restore(&mut conv);
            // Load last 100 messages from Horizon-compatible binary log
            if let Ok(backlog) = self.log_store.get_backlog(&self.own_character, &key, 100) {
                for rec in backlog {
                    let id = self.alloc_msg_id();
                    let is_own = rec.sender.eq_ignore_ascii_case(&self.own_character);
                    let mut m = ChatMessage::new(id, rec.msg_type, rec.sender, rec.text, is_own);
                    m.time = rec.time;
                    conv.push_message(m);
                }
            }
            self.private_convs.push(conv);
            self.apply_private_order();
            // Update recent PMs (cap 50)
            self.char_settings
                .recent_private
                .retain(|n| !n.eq_ignore_ascii_case(partner));
            self.char_settings
                .recent_private
                .insert(0, partner.to_string());
            self.char_settings.recent_private.truncate(50);
            self.save_char_settings();
        }
        key
    }

    /// Reorder a private conversation relative to another (`insert_after` = below target) and persist.
    pub fn reorder_private_conversation(
        &mut self,
        from_key: &str,
        to_key: &str,
        insert_after: bool,
    ) {
        if !move_item_relative(
            &mut self.private_convs,
            |c| c.key == from_key,
            |c| c.key == to_key,
            insert_after,
        ) {
            return;
        }
        let current_ids: Vec<String> = self
            .private_convs
            .iter()
            .map(|c| c.key.to_lowercase())
            .collect();
        self.char_settings.private_order =
            merge_saved_order(&current_ids, &self.char_settings.private_order, 200);
        // Keep pinned_private aligned with the user's preferred order
        let order = &self.char_settings.private_order;
        self.char_settings.pinned_private.sort_by_key(|p| {
            let low = p.to_lowercase();
            order.iter().position(|o| o == &low).unwrap_or(usize::MAX)
        });
        self.save_char_settings();
    }

    /// Reorder a channel conversation relative to another (`insert_after` = below target) and persist.
    pub fn reorder_channel_conversation(
        &mut self,
        from_key: &str,
        to_key: &str,
        insert_after: bool,
    ) {
        if !move_item_relative(
            &mut self.channel_convs,
            |c| c.key == from_key,
            |c| c.key == to_key,
            insert_after,
        ) {
            return;
        }
        let current_ids: Vec<String> = self
            .channel_convs
            .iter()
            .filter_map(|c| c.channel_id.as_deref())
            .map(|id| id.to_lowercase())
            .collect();
        self.char_settings.channel_order =
            merge_saved_order(&current_ids, &self.char_settings.channel_order, 200);
        let order = &self.char_settings.channel_order;
        self.char_settings.pinned_channels.sort_by_key(|cid| {
            let low = cid.to_lowercase();
            order.iter().position(|o| o == &low).unwrap_or(usize::MAX)
        });
        for grp in &mut self.char_settings.channel_groups {
            grp.channels.sort_by_key(|cid| {
                let low = cid.to_lowercase();
                order.iter().position(|o| o == &low).unwrap_or(usize::MAX)
            });
        }
        self.save_char_settings();
    }

    /// Stably sort `private_convs` according to the user's persisted `private_order`.
    pub fn apply_private_order(&mut self) {
        if self.char_settings.private_order.is_empty() {
            return;
        }
        let order = &self.char_settings.private_order;
        self.private_convs.sort_by_key(|c| {
            let low = c.key.to_lowercase();
            order.iter().position(|o| o == &low).unwrap_or(usize::MAX)
        });
    }

    /// Stably sort `channel_convs` according to the user's persisted `channel_order`.
    pub fn apply_channel_order(&mut self) {
        if self.char_settings.channel_order.is_empty() {
            return;
        }
        let order = &self.char_settings.channel_order;
        self.channel_convs.sort_by_key(|c| {
            let low = c.channel_id.as_deref().unwrap_or(&c.key).to_lowercase();
            order.iter().position(|o| o == &low).unwrap_or(usize::MAX)
        });
    }

    pub fn close_conversation(&mut self, key: &str) {
        self.flush_drafts();
        if key == CONSOLE_KEY {
            return;
        }
        if let Some(pos) = self.private_convs.iter().position(|c| c.key == key) {
            let conv = self.private_convs.remove(pos);
            if let Some(partner) = conv.partner {
                if conv.own_typing_status != TypingStatus::Clear {
                    self.send_protocol(ClientCommand::Tpn {
                        character: partner.clone(),
                        status: TypingStatus::Clear,
                    });
                }
                self.char_settings
                    .recent_private
                    .retain(|n| !n.eq_ignore_ascii_case(&partner));
                self.char_settings.recent_private.insert(0, partner);
                self.char_settings.recent_private.truncate(50);
                self.save_char_settings();
            }
        } else if let Some(pos) = self.channel_convs.iter().position(|c| c.key == key) {
            let conv = self.channel_convs.remove(pos);
            if let Some(chan_id) = conv.channel_id {
                self.channels.remove(&chan_id.to_lowercase());
                self.char_settings
                    .recent_channels
                    .retain(|(id, _)| !id.eq_ignore_ascii_case(&chan_id));
                self.char_settings
                    .recent_channels
                    .insert(0, (chan_id.clone(), conv.name));
                self.char_settings.recent_channels.truncate(50);
                self.save_char_settings();
                self.send_protocol(ClientCommand::Lch { channel: chan_id });
            }
        }
        if self.selected_key == key {
            self.selected_key = CONSOLE_KEY.to_string();
        }
    }

    pub fn mark_all_read(&mut self) {
        self.console.mark_read();
        for c in &mut self.private_convs {
            c.mark_read();
        }
        for c in &mut self.channel_convs {
            c.mark_read();
        }
    }
}

/// Move the element matching `is_from` to just before or just after the element matching `is_to`.
/// Returns `true` if the slice order actually changed.
pub(super) fn move_item_relative<T>(
    items: &mut Vec<T>,
    is_from: impl Fn(&T) -> bool,
    is_to: impl Fn(&T) -> bool,
    insert_after: bool,
) -> bool {
    let Some(from_idx) = items.iter().position(&is_from) else {
        return false;
    };
    let Some(to_idx) = items.iter().position(&is_to) else {
        return false;
    };
    if from_idx == to_idx {
        return false;
    }
    let item = items.remove(from_idx);
    // Re-locate target after removal so indices are always exact
    let Some(new_to_idx) = items.iter().position(&is_to) else {
        items.insert(from_idx.min(items.len()), item);
        return false;
    };
    let insert_idx = if insert_after {
        (new_to_idx + 1).min(items.len())
    } else {
        new_to_idx
    };
    items.insert(insert_idx, item);
    insert_idx != from_idx
}

/// Build an updated persisted order list: all currently open IDs in their exact new order,
/// followed by any previously remembered (currently closed) IDs so reopening them keeps their order.
pub(super) fn merge_saved_order(
    current_open: &[String],
    previous: &[String],
    cap: usize,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(current_open.len() + previous.len());
    let mut seen: HashSet<String> = HashSet::new();
    for id in current_open {
        let low = id.to_lowercase();
        if seen.insert(low.clone()) {
            out.push(low);
        }
    }
    for id in previous {
        let low = id.to_lowercase();
        if seen.insert(low.clone()) {
            out.push(low);
        }
    }
    out.truncate(cap);
    out
}
