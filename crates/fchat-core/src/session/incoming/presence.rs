use super::super::{ChatSession, ConnectionStatus};
use fchat_protocol::{Character, ClientCommand, Gender, Status, TypingStatus};
use fchat_storage::GeneralSettings;
use std::collections::HashSet;

impl ChatSession {
    pub(super) fn handle_lis(&mut self, characters: Vec<(String, Gender, Status, String)>) {
        let mut chars = self.characters_write();
        for (name, gender, status, statusmsg) in characters {
            let key = name.to_lowercase();
            let ch = chars.entry(key).or_insert_with(|| Character::new(&name));
            ch.name = name;
            ch.gender = gender;
            ch.set_presence(status, statusmsg);
        }
    }

    pub(super) fn handle_nln(
        &mut self,
        identity: String,
        gender: Gender,
        status: Status,
        general: &GeneralSettings,
    ) {
        let is_self = identity.eq_ignore_ascii_case(&self.own_character);
        let is_interesting = self.with_character_mut(&identity, |ch| {
            ch.name = identity.clone();
            ch.gender = gender;
            ch.status = status;
            ch.is_friend || ch.is_bookmarked
        });
        if is_self {
            self.status = ConnectionStatus::Connected;
            self.own_character = identity.clone();
            self.shared.mark_tab_connected(&self.own_character);
            self.add_console_event(
                format!("Connected to F-Chat as {identity}."),
                false,
                general,
            );
            // Request public channels & open rooms
            self.send_protocol(ClientCommand::Cha);
            self.send_protocol(ClientCommand::Ors);

            // Restore status on reconnect
            if self.was_connected
                && (self.own_status != Status::Online || !self.own_status_msg.is_empty())
            {
                self.send_protocol(ClientCommand::Sta {
                    status: self.own_status,
                    statusmsg: self.own_status_msg.clone(),
                });
            }

            // Queue auto-join for pinned/grouped channels or previously joined channels
            let mut to_join = Vec::new();
            if self.was_connected {
                to_join.extend(self.joined_before_disconnect.clone());
            } else {
                to_join.extend(self.char_settings.pinned_channels.clone());
                for grp in &self.char_settings.channel_groups {
                    to_join.extend(grp.channels.clone());
                }
            }
            let mut seen = HashSet::new();
            for ch in to_join {
                if seen.insert(ch.to_lowercase()) {
                    self.join_queue.push_back(ch);
                }
            }
            self.was_connected = true;
        } else if self.status == ConnectionStatus::Connected {
            let msg_text = format!("[user]{identity}[/user] has signed in.");
            if is_interesting && general.show_signin_notifications {
                self.add_console_event(msg_text.clone(), false, general);
            }
            self.push_pm_status_event(&identity, msg_text, general);
        }
    }

    pub(super) fn handle_fln(&mut self, character: String, general: &GeneralSettings) {
        let is_interesting = self.with_character_mut(&character, |ch| {
            ch.set_presence(Status::Offline, String::new());
            ch.is_friend || ch.is_bookmarked
        });
        // Remove from all joined channels
        for chan in self.channels.values_mut() {
            chan.members.remove(&character);
        }
        // Clear PM typing status
        let pm_key = character.to_lowercase();
        if let Some(pm) = self.private_convs.iter_mut().find(|c| c.key == pm_key) {
            pm.typing_status = TypingStatus::Clear;
            if let Some(state) = pm.sharing.as_mut() {
                state.paused = Some("Partner went offline");
            }
        }
        let msg_text = format!("[user]{character}[/user] has signed out.");
        if is_interesting && general.show_signin_notifications {
            self.add_console_event(msg_text.clone(), false, general);
        }
        self.push_pm_status_event(&character, msg_text, general);
    }

    pub(super) fn handle_sta(
        &mut self,
        status: Status,
        character: String,
        statusmsg: String,
        general: &GeneralSettings,
    ) {
        let is_self = character.eq_ignore_ascii_case(&self.own_character);
        if is_self && (self.own_status != status || self.own_status_msg != statusmsg) {
            let mut detail = format!("You change status to {}", status.display_name());
            if !statusmsg.is_empty() {
                detail.push_str(": ");
                detail.push_str(&statusmsg);
            }
            self.add_console_event(detail, false, general);
            self.own_status = status;
            self.own_status_msg = statusmsg.clone();
        }
        let notify = self.with_character_mut(&character, |ch| {
            let changed = ch.status_text != statusmsg;
            ch.set_presence(status, statusmsg.clone());
            changed && (ch.is_friend || ch.is_bookmarked)
        });
        if !is_self {
            let detail = if statusmsg.is_empty() {
                format!("[user]{character}[/user] is now {}.", status.display_name())
            } else {
                format!(
                    "[user]{character}[/user] is now {}: {statusmsg}",
                    status.display_name()
                )
            };
            if notify && general.show_signin_notifications {
                self.add_console_event(detail.clone(), false, general);
            }
            self.push_pm_status_event(&character, detail, general);
        }
    }

    pub(super) fn handle_tpn(&mut self, character: String, status: TypingStatus) {
        let key = character.to_lowercase();
        if let Some(conv) = self.private_convs.iter_mut().find(|c| c.key == key) {
            conv.typing_status = status;
        }
    }
}
