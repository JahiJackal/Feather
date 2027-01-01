mod channels;
mod messages;
mod presence;

use super::ChatSession;
use crate::conversation::{channel_conv_key, ChatMessage, ConversationKind, SfcMeta, CONSOLE_KEY};
use crate::SoundId;
use fchat_protocol::{Character, IgnPayload, RtbPayload, ServerCommand, SfcPayload};
use fchat_storage::{GeneralSettings, LogMessageType};
use tracing::debug;

impl ChatSession {
    pub(super) fn handle_server_command(
        &mut self,
        cmd: ServerCommand,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        match cmd {
            ServerCommand::Pin => {}
            ServerCommand::Idn { character } => {
                self.own_character = character;
            }
            ServerCommand::Hlo { message } => {
                self.add_console_event(message, false, general);
            }
            ServerCommand::Con { count } => {
                self.online_count = count;
                self.add_console_event(
                    format!("{count} characters currently online."),
                    false,
                    general,
                );
            }
            ServerCommand::Var { variable, value } => {
                self.vars.apply_var(&variable, &value);
            }
            ServerCommand::Adl { ops } => {
                self.op_list = ops.clone();
                let mut chars = self.characters_write();
                for op in ops {
                    let key = op.to_lowercase();
                    chars
                        .entry(key)
                        .or_insert_with(|| Character::new(&op))
                        .is_chat_op = true;
                }
            }
            ServerCommand::Aop { character } => {
                if !self.op_list.contains(&character) {
                    self.op_list.push(character.clone());
                }
                self.with_character_mut(&character, |ch| ch.is_chat_op = true);
                self.add_console_event(
                    format!("{character} has been promoted to ChatOp."),
                    false,
                    general,
                );
            }
            ServerCommand::Dop { character } => {
                self.op_list.retain(|o| o != &character);
                self.with_character_mut(&character, |ch| ch.is_chat_op = false);
                self.add_console_event(
                    format!("{character} has been demoted from ChatOp."),
                    false,
                    general,
                );
            }
            ServerCommand::Frl { characters } => {
                let mut chars = self.characters_write();
                for name in characters {
                    let key = name.to_lowercase();
                    chars.entry(key).or_insert_with(|| Character::new(&name));
                }
            }
            ServerCommand::Ign(payload) => self.handle_ign(payload, general),
            ServerCommand::Lis { characters } => self.handle_lis(characters),
            ServerCommand::Nln {
                identity,
                gender,
                status,
            } => self.handle_nln(identity, gender, status, general),
            ServerCommand::Fln { character } => self.handle_fln(character, general),
            ServerCommand::Sta {
                status,
                character,
                statusmsg,
            } => self.handle_sta(status, character, statusmsg, general),
            ServerCommand::Cha { channels } => self.handle_cha(channels),
            ServerCommand::Ors { channels } => self.handle_ors(channels),
            ServerCommand::Jch {
                channel,
                character,
                title,
            } => self.handle_jch(channel, character, title, general),
            ServerCommand::Lch { channel, character } => {
                self.handle_lch(channel, character, general)
            }
            ServerCommand::Ich {
                users,
                channel,
                mode,
            } => self.handle_ich(users, channel, mode),
            ServerCommand::Col { channel, oplist } => self.handle_col(channel, oplist),
            ServerCommand::Cds {
                channel,
                description,
            } => self.handle_cds(channel, description),
            ServerCommand::Rmo { mode, channel } => self.handle_rmo(mode, channel),
            ServerCommand::Coa { character, channel } => self.handle_coa(character, channel),
            ServerCommand::Cor { character, channel } => self.handle_cor(character, channel),
            ServerCommand::Cso { character, channel } => self.handle_cso(character, channel),
            ServerCommand::Cku {
                operator,
                channel,
                character,
            } => {
                self.handle_mod_event(
                    &channel,
                    &character,
                    format!("[user]{character}[/user] was kicked by [user]{operator}[/user]."),
                    general,
                );
            }
            ServerCommand::Cbu {
                operator,
                channel,
                character,
            } => {
                self.handle_mod_event(
                    &channel,
                    &character,
                    format!("[user]{character}[/user] was banned by [user]{operator}[/user]."),
                    general,
                );
            }
            ServerCommand::Ctu {
                operator,
                channel,
                length,
                character,
            } => {
                self.handle_mod_event(
                    &channel,
                    &character,
                    format!(
                        "[user]{character}[/user] was timed out for {length}m by [user]{operator}[/user]."
                    ),
                    general,
                );
            }
            ServerCommand::Ciu {
                sender,
                title,
                name,
            } => self.handle_ciu(sender, title, name, general, window_focused),
            ServerCommand::Msg {
                character,
                message,
                channel,
            } => self.handle_msg(character, message, channel, general, window_focused),
            ServerCommand::Lrp {
                character,
                message,
                channel,
            } => self.handle_lrp(character, message, channel, general),
            ServerCommand::Pri { character, message } => {
                self.handle_pri(character, message, general, window_focused)
            }
            ServerCommand::Tpn { character, status } => self.handle_tpn(character, status),
            ServerCommand::Rll(payload) => self.handle_rll(payload, general, window_focused),
            ServerCommand::Bro { message, character } => {
                self.handle_bro(message, character, general, window_focused)
            }
            ServerCommand::Sys { message, channel } => {
                if let Some(ch) = channel {
                    let key = channel_conv_key(&ch);
                    let id = self.alloc_msg_id();
                    if let Some(conv) = self.conversation_mut(&key) {
                        conv.push_message(ChatMessage::new(
                            id,
                            LogMessageType::Event,
                            "",
                            message,
                            false,
                        ));
                        return;
                    }
                }
                self.add_console_event(message, true, general);
            }
            ServerCommand::Err { number, message } => {
                self.handle_join_error(number);
                // Search error codes
                if matches!(number, 18 | 50 | 72) && self.search_in_progress {
                    self.search_in_progress = false;
                    self.search_error = Some(message.clone());
                }
                let formatted = format!("Error #{number}: {message}");
                if let Some(active) = self.conversation_mut(&self.selected_key.clone()) {
                    active.error_text = Some(formatted.clone());
                }
                self.add_console_event(formatted, false, general);
            }
            ServerCommand::Fks { characters, .. } => {
                if !self.search_in_progress {
                    return;
                }
                self.search_in_progress = false;
                self.search_error = None;
                self.search_results = characters;
            }
            ServerCommand::Rtb(payload) => self.handle_rtb(payload, general, window_focused),
            ServerCommand::Sfc(payload) => self.handle_sfc(payload, general, window_focused),
            ServerCommand::Upt {
                startstring,
                accepted,
                channels,
                users,
                maxusers,
                ..
            } => {
                self.add_console_event(
                    format!(
                        "Server running since {startstring} | Users: {users} (max {maxusers}) | Channels: {channels} | Connections: {accepted}"
                    ),
                    true,
                    general,
                );
            }
            ServerCommand::Zzz { message } => {
                self.add_console_event(message, true, general);
            }
            ServerCommand::Unknown { code, .. } => {
                debug!("Unhandled server command: {code}");
            }
        }
    }

    fn handle_ign(&mut self, payload: IgnPayload, general: &GeneralSettings) {
        match payload {
            IgnPayload::Init(list) | IgnPayload::List(list) => {
                self.ignore_list = list.iter().map(|s| s.to_lowercase()).collect();
                let mut chars = self.characters_write();
                for ch in chars.values_mut() {
                    ch.is_ignored = false;
                }
                for name in &list {
                    let key = name.to_lowercase();
                    chars
                        .entry(key)
                        .or_insert_with(|| Character::new(name))
                        .is_ignored = true;
                }
            }
            IgnPayload::Add(name) => {
                let low = name.to_lowercase();
                if !self.ignore_list.contains(&low) {
                    self.ignore_list.push(low);
                }
                self.with_character_mut(&name, |ch| ch.is_ignored = true);
                self.add_console_event(format!("Added {name} to ignore list."), true, general);
            }
            IgnPayload::Delete(name) => {
                let low = name.to_lowercase();
                self.ignore_list.retain(|n| n != &low);
                self.with_character_mut(&name, |ch| ch.is_ignored = false);
                self.add_console_event(format!("Removed {name} from ignore list."), true, general);
            }
        }
    }

    fn handle_bro(
        &mut self,
        message: String,
        character: Option<String>,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        let id = self.alloc_msg_id();
        let sender = character.clone().unwrap_or_else(|| "Broadcast".into());
        let display = if let Some(ch) = &character {
            let prefix_len = ch.len() + 24;
            if message.len() > prefix_len {
                message[prefix_len..].to_string()
            } else {
                message.clone()
            }
        } else {
            message.clone()
        };
        let msg = ChatMessage::new(
            id,
            LogMessageType::Bcast,
            sender.clone(),
            display.clone(),
            false,
        );
        self.console.push_message(msg.clone());
        if self.selected_key != CONSOLE_KEY || !window_focused {
            self.console.mark_unread(true);
        }
        self.maybe_log(
            CONSOLE_KEY,
            "Console",
            ConversationKind::Console,
            &msg,
            general,
        );
        self.push_notification(
            format!("Broadcast from {sender}"),
            display,
            SoundId::Attention,
            CONSOLE_KEY.to_string(),
            true,
            general,
            window_focused,
        );
    }

    fn handle_rtb(&mut self, payload: RtbPayload, general: &GeneralSettings, window_focused: bool) {
        match payload {
            RtbPayload::Note {
                sender, subject, ..
            } => {
                self.unread_notes_count += 1;
                self.add_console_event(
                    format!("New note from [user]{sender}[/user]: {subject}"),
                    true,
                    general,
                );
                self.push_notification(
                    format!("New Note from {sender}"),
                    subject,
                    SoundId::NewNote,
                    CONSOLE_KEY.to_string(),
                    false,
                    general,
                    window_focused,
                );
            }
            RtbPayload::TrackAdd { name } => {
                if !self
                    .bookmark_list
                    .iter()
                    .any(|b| b.eq_ignore_ascii_case(&name))
                {
                    self.bookmark_list.push(name.clone());
                }
                self.with_character_mut(&name, |ch| ch.is_bookmarked = true);
            }
            RtbPayload::TrackRem { name } => {
                self.bookmark_list
                    .retain(|b| !b.eq_ignore_ascii_case(&name));
                self.with_character_mut(&name, |ch| ch.is_bookmarked = false);
            }
            RtbPayload::FriendAdd { name } => {
                if !self
                    .friend_list
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(&name))
                {
                    self.friend_list.push(name.clone());
                }
                self.with_character_mut(&name, |ch| ch.is_friend = true);
                self.add_console_event(
                    format!("[user]{name}[/user] is now your friend."),
                    false,
                    general,
                );
            }
            RtbPayload::FriendRemove { name } => {
                self.friend_list.retain(|f| !f.eq_ignore_ascii_case(&name));
                self.with_character_mut(&name, |ch| ch.is_friend = false);
            }
            RtbPayload::FriendRequest { name } => {
                self.unread_notifications_count += 1;
                self.add_console_event(
                    format!("[user]{name}[/user] sent you a friend request."),
                    true,
                    general,
                );
            }
            RtbPayload::Other { rtb_type, .. } => {
                if matches!(
                    rtb_type.as_str(),
                    "comment"
                        | "grouprequest"
                        | "bugreport"
                        | "helpdeskticket"
                        | "helpdeskreply"
                        | "featurerequest"
                ) {
                    self.unread_notifications_count += 1;
                }
                debug!("Unhandled RTB type: {rtb_type}");
            }
        }
    }

    fn handle_sfc(&mut self, payload: SfcPayload, general: &GeneralSettings, window_focused: bool) {
        match payload {
            SfcPayload::Report {
                callid,
                report,
                character,
                tab,
                logid,
                old,
                ..
            } => {
                let id = self.alloc_msg_id();
                let text =
                    format!("STAFF ALERT from [user]{character}[/user] (tab: {tab}): {report}");
                let mut msg =
                    ChatMessage::new(id, LogMessageType::Warn, character, text.clone(), false);
                msg.sfc = Some(SfcMeta {
                    callid,
                    logid,
                    tab,
                    confirmed_by: None,
                });
                self.console.push_message(msg);
                if !old {
                    self.push_notification(
                        "Staff Alert".into(),
                        text,
                        SoundId::ModAlert,
                        CONSOLE_KEY.to_string(),
                        true,
                        general,
                        window_focused,
                    );
                }
            }
            SfcPayload::Confirm {
                moderator,
                character,
                ..
            } => {
                self.add_console_event(
                    format!(
                        "[user]{moderator}[/user] handled the report from [user]{character}[/user]."
                    ),
                    false,
                    general,
                );
            }
        }
    }
}
