//! Bounded to one active view. Message IDs are immutable within a session.
use crate::bbcode_render::{extract_urls, PreparedText};
use chrono::{Local, NaiveDate};
use fchat_bbcode::{truncate_bbcode_safe, BBCodeParser};
use fchat_core::{ChatMessage, Conversation};
use fchat_storage::{ChatLayoutMode, EmojiStyle, GeneralSettings, LogMessageType};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;

const MAX_PARKED_VIEWS: usize = 15;

#[derive(Default)]
pub struct FeedCache {
    character: String,
    conversation: String,
    disallowed: Vec<String>,
    header: CachedText,
    preview: CachedText,
    queries: Filters,
    ids: Vec<u64>,
    pub(super) indices: Vec<usize>,
    pub(super) groups: Vec<Group>,
    geometry: Option<Geometry>,
    pub(super) bodies: Bodies,
    parked: Vec<ParkedView>,
}

struct ParkedView {
    character: String,
    conversation: String,
    disallowed: Vec<String>,
    header: CachedText,
    preview: CachedText,
    queries: Filters,
    ids: Vec<u64>,
    indices: Vec<usize>,
    groups: Vec<Group>,
    geometry: Option<Geometry>,
    bodies: Bodies,
}

#[derive(Default)]
struct Filters {
    query: String,
    vanished: Vec<String>,
    group: bool,
    last_read: Option<u64>,
}

#[derive(PartialEq)]
struct Geometry {
    width: f32,
    scale: f32,
    font_size: f32,
    font: Option<PathBuf>,
    emoji: EmojiStyle,
    layout: ChatLayoutMode,
    avatars: bool,
    embeds: bool,
    gender: bool,
    compact_ui: bool,
    compact_line_breaks: bool,
    clock: (bool, bool),
    today: NaiveDate,
}

pub(super) struct Group {
    pub indices: Range<usize>,
    pub day: NaiveDate,
    pub height: Option<f32>,
    first: u64,
    last: u64,
}

impl FeedCache {
    fn take_active_view(&mut self) -> ParkedView {
        ParkedView {
            character: std::mem::take(&mut self.character),
            conversation: std::mem::take(&mut self.conversation),
            disallowed: std::mem::take(&mut self.disallowed),
            header: std::mem::take(&mut self.header),
            preview: std::mem::take(&mut self.preview),
            queries: std::mem::take(&mut self.queries),
            ids: std::mem::take(&mut self.ids),
            indices: std::mem::take(&mut self.indices),
            groups: std::mem::take(&mut self.groups),
            geometry: self.geometry.take(),
            bodies: std::mem::take(&mut self.bodies),
        }
    }

    fn restore_view(&mut self, view: ParkedView) {
        self.character = view.character;
        self.conversation = view.conversation;
        self.disallowed = view.disallowed;
        self.header = view.header;
        self.preview = view.preview;
        self.queries = view.queries;
        self.ids = view.ids;
        self.indices = view.indices;
        self.groups = view.groups;
        self.geometry = view.geometry;
        self.bodies = view.bodies;
    }

    pub fn begin_view(&mut self, character: &str, key: &str, settings: &GeneralSettings) {
        if self.character != character || self.conversation != key {
            if !self.character.is_empty() || !self.conversation.is_empty() {
                let old = self.take_active_view();
                // Deep scrollback is discarded on navigation. Drop its prepared bodies too.
                if old.ids.len() <= fchat_core::MAX_RING_MESSAGES {
                    self.parked.push(old);
                }
                if self.parked.len() > MAX_PARKED_VIEWS {
                    self.parked.remove(0);
                }
            }
            if let Some(pos) = self
                .parked
                .iter()
                .position(|v| v.character == character && v.conversation == key)
            {
                let view = self.parked.remove(pos);
                self.restore_view(view);
            } else {
                self.character = character.into();
                self.conversation = key.to_owned();
            }
        }
        if self.disallowed != settings.disallowed_tags {
            self.disallowed.clone_from(&settings.disallowed_tags);
            self.bodies = Bodies {
                parser: BBCodeParser::chat().with_disallowed(self.disallowed.iter().cloned()),
                ..Default::default()
            };
            self.header = CachedText::default();
            self.preview = CachedText::default();
            self.geometry = None;
        }
    }

    pub fn header(&mut self, text: &str) -> &PreparedText {
        self.header.get(&self.bodies.parser, text)
    }

    pub fn preview(&mut self, text: &str) -> &PreparedText {
        self.preview.get(&self.bodies.parser, text)
    }

    pub(super) fn prepare(&mut self, conv: &Conversation, settings: &GeneralSettings, query: &str) {
        let messages = conv.visible_messages();
        let group = settings.layout_mode == ChatLayoutMode::Modern && settings.message_grouping;
        let filters_changed = self.queries.group != group
            || self.queries.query != query
            || self.queries.vanished != settings.vanished_users;
        // Compare IDs directly so switching Chat/Ads/Both with matching endpoints is safe.
        let unchanged_prefix = self.ids.len() <= messages.len()
            && self.ids.iter().zip(messages).all(|(id, m)| *id == m.id);
        let append_only =
            unchanged_prefix && !filters_changed && self.queries.last_read == conv.last_read_id;
        if append_only && self.ids.len() == messages.len() {
            return;
        }
        let start = if append_only { self.ids.len() } else { 0 };
        if filters_changed {
            self.queries.group = group;
            query.clone_into(&mut self.queries.query);
            self.queries.vanished.clone_from(&settings.vanished_users);
        }
        self.queries.last_read = conv.last_read_id;
        let search = query.to_lowercase();
        if !unchanged_prefix {
            self.ids.clear();
            let live: HashSet<_> = messages.iter().map(|m| m.id).collect();
            self.bodies.entries.retain(|id, _| live.contains(id));
        }
        let previous_len = self.ids.len();
        self.ids
            .extend(messages.iter().skip(previous_len).map(|m| m.id));

        // Append directly until the ring rolls over. When it rolls, reuse
        // only measurements of groups whose membership stayed the same.
        let mut measured = HashMap::new();
        if !append_only {
            self.indices.clear();
            if !filters_changed {
                for g in &self.groups {
                    if let Some(h) = g.height {
                        measured.insert((g.first, g.last, g.indices.len()), h);
                    }
                }
            }
            self.groups.clear();
        }
        for (index, msg) in messages.iter().enumerate().skip(start) {
            if msg.msg_type == LogMessageType::Ad && settings.is_vanished(&msg.sender) {
                continue;
            }
            if !search.is_empty()
                && !msg.text.to_lowercase().contains(&search)
                && !msg.sender.to_lowercase().contains(&search)
            {
                continue;
            }
            let day = msg.time.with_timezone(&Local).date_naive();
            let pos = self.indices.len();
            if let Some(g) = self.groups.last_mut().filter(|g| {
                group
                    && g.day == day
                    && Some(g.last) != conv.last_read_id
                    && can_group(&messages[self.indices[pos - 1]], msg)
            }) {
                g.height = None;
                g.indices.end += 1;
                g.last = msg.id;
            } else {
                self.groups.push(Group {
                    indices: pos..pos + 1,
                    day,
                    height: None,
                    first: msg.id,
                    last: msg.id,
                });
            }
            self.indices.push(index);
        }
        if !measured.is_empty() {
            for g in &mut self.groups {
                g.height = measured.remove(&(g.first, g.last, g.indices.len()));
            }
        }
    }

    pub(super) fn set_geometry(
        &mut self,
        width: f32,
        scale: f32,
        general: &GeneralSettings,
        embeds: bool,
        today: NaiveDate,
    ) {
        let geometry = Geometry {
            width,
            scale,
            font_size: general.font_size,
            font: general.custom_font_path.clone(),
            emoji: general.emoji_style,
            layout: general.layout_mode,
            avatars: general.show_avatars,
            embeds,
            gender: general.show_gender_markers,
            compact_ui: general.is_compact_ui(),
            compact_line_breaks: general.effective_compact_chat_line_breaks(),
            clock: (general.use_12_hour_time, general.show_seconds),
            today,
        };
        if self.geometry.as_ref() != Some(&geometry) {
            self.geometry = Some(geometry);
            for g in &mut self.groups {
                g.height = None;
            }
        }
    }
}

#[derive(Default)]
struct CachedText(Option<(String, PreparedText)>);

impl CachedText {
    fn get(&mut self, parser: &BBCodeParser, text: &str) -> &PreparedText {
        if self.0.as_ref().is_some_and(|(old, _)| old != text) {
            self.0 = None;
        }
        &self
            .0
            .get_or_insert_with(|| (text.to_owned(), PreparedText::new(&parser.parse(text))))
            .1
    }
}

fn can_group(prev: &ChatMessage, msg: &ChatMessage) -> bool {
    matches!(
        msg.msg_type,
        LogMessageType::Message | LogMessageType::Action
    ) && !msg.sender.is_empty()
        // Prepended pages have newer IDs. Preserve the existing first group as a scroll anchor.
        && prev.id < msg.id
        && prev.msg_type == msg.msg_type
        && prev.sender == msg.sender
        && prev.is_highlight == msg.is_highlight
        && prev.is_own == msg.is_own
}

#[derive(Default)]
pub(crate) struct Bodies {
    parser: BBCodeParser,
    entries: HashMap<u64, Body>,
}

pub(super) struct Body {
    pub text: PreparedText,
    pub urls: Vec<String>,
    pub long_ad: bool,
    pub collapsed: bool,
}

impl Bodies {
    pub fn event(&mut self, id: u64, text: &str) -> &PreparedText {
        &self
            .entries
            .entry(id)
            .or_insert_with(|| Body::new(&self.parser, text, false, false))
            .text
    }

    pub(super) fn get(&mut self, msg: &ChatMessage, expanded: bool) -> &Body {
        let make = || {
            let shortened = if msg.msg_type == LogMessageType::Ad {
                truncate_bbcode_safe(&msg.text, 240)
            } else {
                None
            };
            let preview = shortened.as_deref().filter(|_| !expanded);
            Body::new(
                &self.parser,
                preview.unwrap_or(&msg.text),
                shortened.is_some(),
                preview.is_some(),
            )
        };
        let entry = self.entries.entry(msg.id).or_insert_with(make);
        if entry.long_ad && entry.collapsed == expanded {
            *entry = make();
        }
        entry
    }
}

impl Body {
    fn new(parser: &BBCodeParser, text: &str, long_ad: bool, collapsed: bool) -> Self {
        let nodes = parser.parse(text);
        Self {
            urls: extract_urls(&nodes),
            text: PreparedText::new(&nodes),
            long_ad,
            collapsed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_core::MAX_RING_MESSAGES;
    use fchat_protocol::ChannelMode;

    fn message(id: u64, sender: &str, text: &str) -> ChatMessage {
        ChatMessage::new(id, LogMessageType::Message, sender, text, false)
    }

    #[test]
    fn grouping_tracks_search_read_boundaries_and_new_messages() {
        let mut cache = FeedCache::default();
        let mut conv = Conversation::private("Bob");
        let mut settings = GeneralSettings::default();
        for (id, sender, text) in [
            (1, "Bob", "Hello"),
            (2, "Bob", "world"),
            (3, "Alice", "hello"),
        ] {
            conv.push_message(message(id, sender, text));
        }
        cache.prepare(&conv, &settings, "");
        assert_eq!(cache.groups.len(), 2);
        cache.groups[0].height = Some(42.);
        cache.groups[1].height = Some(12.);
        conv.push_message(message(4, "Alice", "fourth"));
        cache.prepare(&conv, &settings, "");
        assert_eq!(cache.groups[0].height, Some(42.));
        assert_eq!(cache.groups[1].indices, 2..4);
        assert!(cache.groups[1].height.is_none());
        conv.last_read_id = Some(1);
        cache.prepare(&conv, &settings, "");
        assert_eq!(cache.groups.len(), 3);
        assert_eq!(cache.groups[0].height, None);
        cache.prepare(&conv, &settings, "HELLO");
        assert_eq!(cache.indices, [0, 2]);
        settings.layout_mode = ChatLayoutMode::Classic;
        cache.prepare(&conv, &settings, "alice");
        assert_eq!(cache.indices, [2, 3]);
        assert_eq!(cache.groups.len(), 2);
    }

    #[test]
    fn switching_channel_views_and_hiding_ads_invalidates_groups() {
        let mut c = Conversation::channel("room", "Room", ChannelMode::Chat);
        let mut cache = FeedCache::default();
        let mut settings = GeneralSettings::default();
        for id in 1..=4 {
            let kind = match id {
                2 => LogMessageType::Message,
                3 => LogMessageType::Ad,
                _ => LogMessageType::Event,
            };
            c.push_message(ChatMessage::new(id, kind, "Bob", "test", false));
        }
        cache.prepare(&c, &settings, "");
        assert_eq!(cache.ids, [1, 2, 4]);
        c.view_mode = ChannelMode::Ads;
        cache.prepare(&c, &settings, "");
        assert_eq!(cache.ids, [1, 3, 4]);
        settings.vanish_user("Bob");
        cache.prepare(&c, &settings, "");
        assert_eq!(cache.indices, [0, 2]);
    }

    #[test]
    fn parsed_entries_expire_on_rollover_character_or_parser_change() {
        let mut c = Conversation::private("Bob");
        let mut cache = FeedCache::default();
        let mut settings = GeneralSettings::default();
        cache.begin_view("Alice", &c.key, &settings);
        for id in 1..=MAX_RING_MESSAGES as u64 {
            c.push_message(message(id, "Bob", "[b]hi[/b]"));
        }
        cache.prepare(&c, &settings, "");
        for m in c.visible_messages() {
            cache.bodies.get(m, false);
        }
        c.push_message(message(MAX_RING_MESSAGES as u64 + 1, "Bob", "new"));
        cache.prepare(&c, &settings, "");
        assert_eq!(cache.bodies.entries.len(), MAX_RING_MESSAGES - 1);
        assert!(!cache.bodies.entries.contains_key(&1));
        settings.disallowed_tags.push("b".into());
        cache.begin_view("Alice", &c.key, &settings);
        cache.prepare(&c, &settings, "");
        assert!(cache.bodies.entries.is_empty());
        assert!(cache.bodies.parser.disallowed_tags.contains("b"));
        cache.bodies.get(&c.visible_messages()[0], false);
        cache.begin_view("Other", &c.key, &settings);
        assert!(cache.bodies.entries.is_empty());
    }

    #[test]
    fn geometry_changes_remeasure_without_reparsing() {
        let mut c = Conversation::private("Bob");
        let mut cache = FeedCache::default();
        let settings = GeneralSettings::default();
        let day = Local::now().date_naive();
        c.push_message(message(1, "Bob", "one"));
        cache.prepare(&c, &settings, "");
        cache.bodies.get(&c.visible_messages()[0], false);
        cache.set_geometry(500., 1., &settings, false, day);
        cache.groups[0].height = Some(22.);
        cache.prepare(&c, &settings, "");
        cache.set_geometry(500., 1., &settings, false, day);
        assert_eq!(cache.groups[0].height, Some(22.));
        cache.set_geometry(300., 1., &settings, false, day);
        assert_eq!(cache.groups[0].height, None);
        assert_eq!(cache.bodies.entries.len(), 1);
    }

    #[test]
    fn ad_expansion_only_extracts_links_in_displayed_text() {
        let mut bodies = Bodies::default();
        let ad = ChatMessage::new(
            1,
            LogMessageType::Ad,
            "Bob",
            format!("{} https://example.org/image.png", "x".repeat(300)),
            false,
        );
        assert!(bodies.get(&ad, false).urls.is_empty());
        assert_eq!(
            bodies.get(&ad, true).urls,
            ["https://example.org/image.png"]
        );
        assert!(bodies.get(&ad, false).urls.is_empty());
        assert_eq!(bodies.entries.len(), 1);
    }
}
