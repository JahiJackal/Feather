use crate::ads::ChannelAdRunner;
use chrono::{DateTime, Utc};
use fchat_protocol::{ChannelMode, TypingStatus};
use fchat_storage::LogMessageType;
use regex::Regex;
use std::collections::VecDeque;
use std::time::Instant;

pub const MAX_RING_MESSAGES: usize = 500;
pub const CONSOLE_KEY: &str = "_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadState {
    None,
    Unread,
    Mention,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationKind {
    Console,
    Channel,
    Private,
}

#[derive(Debug, Clone)]
pub struct SfcMeta {
    pub callid: u64,
    pub logid: u64,
    pub tab: String,
    pub confirmed_by: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub id: u64,
    pub(crate) log_end: Option<u64>,
    pub time: DateTime<Utc>,
    pub msg_type: LogMessageType,
    pub sender: String,
    pub text: String,
    pub is_highlight: bool,
    pub is_own: bool,
    pub sfc: Option<SfcMeta>,
}

impl ChatMessage {
    pub fn new(
        id: u64,
        msg_type: LogMessageType,
        sender: impl Into<String>,
        text: impl Into<String>,
        is_own: bool,
    ) -> Self {
        Self {
            id,
            log_end: None,
            time: Utc::now(),
            msg_type,
            sender: sender.into(),
            text: text.into(),
            is_highlight: false,
            is_own,
            sfc: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Conversation {
    pub key: String,
    pub name: String,
    pub kind: ConversationKind,
    /// For channels: original channel ID (e.g. `Frontpage` or `adh-xxxx`).
    pub channel_id: Option<String>,
    /// For PMs: partner character name.
    pub partner: Option<String>,
    /// Ring buffers: channels keep separate chat/ads/both queues like Horizon.
    pub chat_messages: VecDeque<ChatMessage>,
    pub ad_messages: VecDeque<ChatMessage>,
    pub both_messages: VecDeque<ChatMessage>,
    pub(crate) history: [History; 3],
    pub view_mode: ChannelMode,
    pub is_sending_ads: bool,
    pub entered_chat: String,
    pub entered_ad: String,
    pub last_sent: String,
    pub unread: UnreadState,
    pub unread_count: usize,
    pub(crate) unread_mentions: usize,
    pub last_read_id: Option<u64>,
    pub typing_status: TypingStatus,
    pub own_typing_status: TypingStatus,
    pub own_typing_updated_at: Option<Instant>,
    pub error_text: Option<String>,
    pub info_text: Option<String>,
    pub indented_warning_text: Option<String>,
    pub ad_runner: ChannelAdRunner,
    /// Monotonic membership counter incremented on each self-JCH for this channel.
    pub membership_id: u64,
    /// WebSocket connection ID on which self-JCH was confirmed.
    pub confirmed_socket: Option<u64>,
    /// WebSocket connection ID on which ICH or RMO confirmed the channel mode.
    pub mode_confirmed_socket: Option<u64>,
    /// Authoritative channel mode confirmed on `mode_confirmed_socket`.
    pub authoritative_mode: Option<ChannelMode>,
    pub show_description: bool,
    /// For PMs: whether the custom status text below the name is expanded (collapsing it keeps a
    /// long status message from inflating the conversation header).
    pub show_status: bool,
    pub last_activity: DateTime<Utc>,
}

impl Conversation {
    pub fn console() -> Self {
        Self::new(
            CONSOLE_KEY,
            "Console",
            ConversationKind::Console,
            None,
            None,
        )
    }

    pub fn channel(id: impl Into<String>, title: impl Into<String>, mode: ChannelMode) -> Self {
        let id_str = id.into();
        let key = channel_conv_key(&id_str);
        let mut c = Self::new(key, title, ConversationKind::Channel, Some(id_str), None);
        c.view_mode = mode;
        c.is_sending_ads = mode == ChannelMode::Ads;
        c
    }

    pub fn private(partner: impl Into<String>) -> Self {
        let p = partner.into();
        let key = p.to_lowercase();
        Self::new(key, p.clone(), ConversationKind::Private, None, Some(p))
    }

    fn new(
        key: impl Into<String>,
        name: impl Into<String>,
        kind: ConversationKind,
        channel_id: Option<String>,
        partner: Option<String>,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            kind,
            channel_id,
            partner,
            chat_messages: VecDeque::with_capacity(128),
            ad_messages: VecDeque::with_capacity(64),
            both_messages: VecDeque::with_capacity(128),
            history: Default::default(),
            view_mode: ChannelMode::Both,
            is_sending_ads: false,
            entered_chat: String::new(),
            entered_ad: String::new(),
            last_sent: String::new(),
            unread: UnreadState::None,
            unread_count: 0,
            unread_mentions: 0,
            last_read_id: None,
            typing_status: TypingStatus::Clear,
            own_typing_status: TypingStatus::Clear,
            own_typing_updated_at: None,
            error_text: None,
            info_text: None,
            indented_warning_text: None,
            ad_runner: ChannelAdRunner::default(),
            membership_id: 0,
            confirmed_socket: None,
            mode_confirmed_socket: None,
            authoritative_mode: None,
            show_description: false,
            show_status: true,
            last_activity: Utc::now(),
        }
    }

    pub fn entered_text(&self) -> &str {
        if self.kind == ConversationKind::Channel && self.is_sending_ads {
            &self.entered_ad
        } else {
            &self.entered_chat
        }
    }

    pub fn entered_text_mut(&mut self) -> &mut String {
        if self.kind == ConversationKind::Channel && self.is_sending_ads {
            &mut self.entered_ad
        } else {
            &mut self.entered_chat
        }
    }

    pub fn visible_messages(&self) -> &VecDeque<ChatMessage> {
        if self.kind == ConversationKind::Channel {
            match self.view_mode {
                ChannelMode::Chat => &self.chat_messages,
                ChannelMode::Ads => &self.ad_messages,
                ChannelMode::Both => &self.both_messages,
            }
        } else {
            &self.both_messages
        }
    }

    pub fn push_message(&mut self, msg: ChatMessage) {
        self.last_activity = msg.time;
        if self.kind == ConversationKind::Channel {
            for mode in [ChannelMode::Chat, ChannelMode::Ads] {
                if accepts(mode, msg.msg_type) {
                    let (messages, history) = self.queue(mode);
                    history.push(messages, msg.clone());
                }
            }
        }
        let (messages, history) = self.queue(ChannelMode::Both);
        history.push(messages, msg);
    }

    pub(crate) fn queue(
        &mut self,
        mode: ChannelMode,
    ) -> (&mut VecDeque<ChatMessage>, &mut History) {
        match mode {
            ChannelMode::Both => (&mut self.both_messages, &mut self.history[0]),
            ChannelMode::Chat => (&mut self.chat_messages, &mut self.history[1]),
            ChannelMode::Ads => (&mut self.ad_messages, &mut self.history[2]),
        }
    }

    pub fn release_history(&mut self) {
        for mode in [ChannelMode::Both, ChannelMode::Chat, ChannelMode::Ads] {
            let (messages, history) = self.queue(mode);
            history.expanded = false;
            history.trim(messages);
        }
    }

    /// For PMs: whether the latest chat line came from the partner, so the user still owes a reply.
    /// Status, warning and broadcast events are skipped. Rolls count like regular messages.
    pub fn awaiting_reply(&self) -> bool {
        if self.kind != ConversationKind::Private {
            return false;
        }
        self.both_messages
            .iter()
            .rev()
            .find(|m| {
                matches!(
                    m.msg_type,
                    LogMessageType::Message | LogMessageType::Action | LogMessageType::Roll
                )
            })
            .is_some_and(|m| !m.is_own)
    }

    pub fn clear(&mut self) {
        self.history = Default::default();
        self.chat_messages.clear();
        self.ad_messages.clear();
        self.both_messages.clear();
    }

    pub fn mark_read(&mut self) {
        self.unread = UnreadState::None;
        self.unread_count = 0;
        self.unread_mentions = 0;
        self.last_read_id = self.both_messages.back().map(|m| m.id);
    }

    pub fn mark_unread(&mut self, mention: bool) {
        self.mark_activity(mention, mention);
    }

    // "Notify always" raises the sidebar count without creating a mention.
    pub(crate) fn mark_activity(&mut self, notify: bool, mention: bool) {
        if notify {
            self.unread_mentions += usize::from(mention);
            self.unread = UnreadState::Mention;
            self.unread_count += 1;
        } else if self.unread == UnreadState::None {
            self.unread = UnreadState::Unread;
        }
    }
}

pub(crate) fn accepts(mode: ChannelMode, kind: LogMessageType) -> bool {
    match kind {
        LogMessageType::Ad => mode != ChannelMode::Chat,
        LogMessageType::Warn | LogMessageType::Event => true,
        _ => mode != ChannelMode::Ads,
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct History {
    pub before: u64,
    pub expanded: bool,
}

impl History {
    fn push(&mut self, messages: &mut VecDeque<ChatMessage>, msg: ChatMessage) {
        messages.push_back(msg);
        if !self.expanded {
            self.trim(messages);
        }
    }

    fn trim(&mut self, messages: &mut VecDeque<ChatMessage>) {
        while messages.len() > MAX_RING_MESSAGES {
            if let Some(end) = messages.pop_front().and_then(|m| m.log_end) {
                self.before = end;
            }
        }
    }
}

pub use fchat_protocol::channel_conv_key;

/// Unicode word-boundary highlight matcher (`(?i)(?:^|[^\p{L}\p{N}_])(word1|word2)(?:$|[^\p{L}\p{N}_])`).
pub fn matches_highlight_words(text: &str, words: &[String]) -> bool {
    let non_empty: Vec<String> = words
        .iter()
        .map(|w| w.trim())
        .filter(|w| !w.is_empty())
        .map(regex::escape)
        .collect();
    if non_empty.is_empty() {
        return false;
    }
    let pattern = format!(
        r"(?i)(?:^|[^\p{{L}}\p{{N}}_])(?:{})(?:$|[^\p{{L}}\p{{N}}_])",
        non_empty.join("|")
    );
    Regex::new(&pattern)
        .map(|re| re.is_match(text))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_highlight_matching() {
        let words = vec!["Alice".to_string(), "dragon".to_string()];
        assert!(matches_highlight_words("Hey Alice, how are you?", &words));
        assert!(matches_highlight_words("A big DRAGON!", &words));
        assert!(!matches_highlight_words("Malice is not a match", &words));
    }

    #[test]
    fn awaiting_reply_tracks_last_chat_line_in_pms() {
        let mut pm = Conversation::private("Alice");
        assert!(!pm.awaiting_reply(), "empty PM");

        pm.push_message(ChatMessage::new(
            1,
            LogMessageType::Message,
            "Alice",
            "hi",
            false,
        ));
        assert!(pm.awaiting_reply());

        // Status events do not count as a reply or as a new partner message.
        pm.push_message(ChatMessage::new(
            2,
            LogMessageType::Event,
            "",
            "Alice is away",
            false,
        ));
        assert!(pm.awaiting_reply());

        pm.push_message(ChatMessage::new(
            3,
            LogMessageType::Action,
            "Me",
            "waves",
            true,
        ));
        assert!(!pm.awaiting_reply());

        pm.push_message(ChatMessage::new(
            4,
            LogMessageType::Roll,
            "Alice",
            "rolls 6",
            false,
        ));
        assert!(pm.awaiting_reply());
    }

    #[test]
    fn awaiting_reply_ignores_channels() {
        let mut ch = Conversation::channel("Frontpage", "Frontpage", ChannelMode::Both);
        ch.push_message(ChatMessage::new(
            1,
            LogMessageType::Message,
            "Alice",
            "hi",
            false,
        ));
        assert!(!ch.awaiting_reply());
    }

    #[test]
    fn test_channel_key() {
        assert_eq!(channel_conv_key("Frontpage"), "#frontpage");
        assert_eq!(channel_conv_key("ADH-abc123!"), "#adh-abc123");
    }
}
