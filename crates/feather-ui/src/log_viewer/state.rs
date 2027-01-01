use chrono::Local;
use fchat_core::CONSOLE_KEY;
use fchat_storage::{LogRecord, LogStore, LoggedConversation};
use std::time::Instant;

pub const DEFAULT_VISIBLE_MESSAGES: usize = 200;
pub const LOAD_OLDER_STEP: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConvFilterKind {
    #[default]
    All,
    Private,
    Channels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoggedConvKind {
    Console,
    Channel,
    Private,
}

pub fn classify_conversation(key: &str) -> LoggedConvKind {
    if key == CONSOLE_KEY {
        LoggedConvKind::Console
    } else if key.starts_with('#') {
        LoggedConvKind::Channel
    } else {
        LoggedConvKind::Private
    }
}

/// Persistent state for the Log Viewer modal (owned per-tab in `CharacterDialogs`).
#[derive(Default)]
pub struct LogViewerState {
    pub character: String,
    pub conv_key: String,
    pub day: Option<u16>,
    pub search: String,
    pub char_filter: String,
    pub conv_filter: String,
    pub conv_kind_filter: ConvFilterKind,
    pub records: Vec<LogRecord>,
    /// Available calendar days in newest-first order.
    pub days: Vec<u16>,
    pub loaded_key: String,

    /// Cached list of logged characters on disk.
    pub cached_chars: Vec<String>,
    pub chars_loaded: bool,
    /// Cached list of conversations for `cached_convs_char`.
    pub cached_convs_char: String,
    pub cached_convs: Vec<LoggedConversation>,
    pub(super) conversation_counts: (usize, usize),
    pub(super) conversation_filter: Option<(ConvFilterKind, String)>,
    pub(super) conversation_matches: Vec<usize>,

    /// How many newest matching records to render at the bottom of the feed.
    pub visible_limit: usize,
    /// When true, snap the scroll area to the bottom (newest messages) without flicker.
    pub scroll_to_bottom: bool,
    /// Tracks whether the user is currently near/at the bottom of the feed.
    pub at_bottom: bool,
    /// A header shortcut may intentionally point to a chat with no logs yet.
    pub(super) explicit_chat: bool,
    pub(super) matches: Vec<usize>,
    pub(super) layout: super::layout::FeedLayout,
    /// Brief feedback timestamp after copying filtered messages.
    pub copied_at: Option<Instant>,
    /// Tracks the previous search query so changing search resets the window & scrolls to newest.
    pub last_search_query: String,
}

impl LogViewerState {
    /// Open the Log Viewer focused on a specific character and conversation (e.g. from DM/channel header).
    pub fn open_for(&mut self, character: String, conv_key: String) {
        self.explicit_chat = true;
        self.character = character;
        self.conv_key = conv_key;
        self.day = None;
        self.search.clear();
        self.char_filter.clear();
        self.conv_filter.clear();
        self.conv_kind_filter = ConvFilterKind::All;
        self.invalidate();
        self.reset_feed_view();
    }

    /// Open the Log Viewer generally (e.g. from top tab bar or character select).
    /// Prefers `active_character` if no character is currently selected.
    pub fn open_general(&mut self, active_character: Option<&str>) {
        self.explicit_chat = false;
        if self.character.is_empty() {
            if let Some(ch) = active_character {
                self.character = ch.to_string();
            }
        }
        self.invalidate();
        self.reset_feed_view();
    }

    /// Clear cached listings and loaded records so newly imported or written logs appear immediately.
    pub fn invalidate(&mut self) {
        self.loaded_key.clear();
        self.chars_loaded = false;
        self.cached_convs_char.clear();
    }

    /// Reset selection completely (e.g. after restoring a backup).
    pub fn reset_selection(&mut self) {
        self.explicit_chat = false;
        self.character.clear();
        self.conv_key.clear();
        self.day = None;
        self.search.clear();
        self.char_filter.clear();
        self.conv_filter.clear();
        self.conv_kind_filter = ConvFilterKind::All;
        self.records.clear();
        self.days.clear();
        self.invalidate();
        self.reset_feed_view();
    }

    pub fn select_character(&mut self, character: String) {
        self.explicit_chat = false;
        self.char_filter.clear();
        if self.character != character {
            self.character = character;
            self.conv_key.clear();
            self.day = None;
            self.loaded_key.clear();
            self.clear_conversations();
            self.records.clear();
            self.days.clear();
            self.reset_feed_view();
        }
    }

    pub fn select_conversation(&mut self, conv_key: String) {
        if self.conv_key != conv_key {
            self.explicit_chat = false;
            self.records.clear();
            self.days.clear();
            self.conv_key = conv_key;
            self.day = None;
            self.loaded_key.clear();
            self.reset_feed_view();
        }
    }

    pub fn select_day(&mut self, day: Option<u16>) {
        if self.day != day {
            self.day = day;
            self.loaded_key.clear();
            self.reset_feed_view();
        }
    }

    pub fn reset_feed_view(&mut self) {
        self.visible_limit = DEFAULT_VISIBLE_MESSAGES;
        self.scroll_to_bottom = true;
        self.at_bottom = true;
        self.layout = Default::default();
        self.last_search_query.clone_from(&self.search);
        self.matches = self.filtered_indices();
    }

    /// Ensure disk caches (`cached_chars`, `cached_convs`, `days`, `records`) are up to date.
    pub fn sync_with_store(&mut self, log_store: &LogStore, preferred_character: Option<&str>) {
        if !self.chars_loaded {
            self.cached_chars = log_store.list_characters();
            self.chars_loaded = true;
            let find = |name: &str| {
                self.cached_chars
                    .iter()
                    .find(|c| c.eq_ignore_ascii_case(name))
            };
            if let Some(current) = find(&self.character) {
                self.character.clone_from(current);
            } else if !self.explicit_chat {
                let choice = preferred_character
                    .and_then(find)
                    .or_else(|| self.cached_chars.first())
                    .cloned()
                    .unwrap_or_default();
                self.select_character(choice);
            }
            self.clear_conversations();
        }

        if self.cached_convs_char != self.character {
            self.cached_convs = if self.character.is_empty() {
                Vec::new()
            } else {
                log_store.list_conversations(&self.character)
            };
            self.cached_convs_char.clone_from(&self.character);
            for conv in &self.cached_convs {
                match classify_conversation(&conv.key) {
                    LoggedConvKind::Private => self.conversation_counts.0 += 1,
                    LoggedConvKind::Channel => self.conversation_counts.1 += 1,
                    LoggedConvKind::Console => {}
                }
            }
        }

        if !self.explicit_chat
            && self.loaded_key.is_empty()
            && !self.cached_convs.iter().any(|c| c.key == self.conv_key)
        {
            self.select_conversation(
                self.cached_convs
                    .first()
                    .map(|c| c.key.clone())
                    .unwrap_or_default(),
            );
        }

        let reload_sig = format!("{}:{}:{:?}", self.character, self.conv_key, self.day);
        if reload_sig != self.loaded_key && !self.character.is_empty() && !self.conv_key.is_empty()
        {
            self.loaded_key = reload_sig;
            let mut days: Vec<u16> = log_store
                .read_index(&self.character, &self.conv_key)
                .map(|(_, entries)| entries.into_iter().map(|d| d.day_number).collect())
                .unwrap_or_default();
            // Present days newest-first for quick access to recent history.
            days.sort_unstable_by(|a, b| b.cmp(a));
            days.dedup();
            self.days = days;

            // If a previously selected day does not exist in this conversation, fall back to All Dates.
            if let Some(selected_day) = self.day {
                if !self.days.contains(&selected_day) {
                    self.day = None;
                    self.loaded_key =
                        format!("{}:{}:{:?}", self.character, self.conv_key, self.day);
                }
            }

            self.records = log_store
                .get_logs_for_day(&self.character, &self.conv_key, self.day)
                .unwrap_or_default();
            for record in &mut self.records {
                record.hide_visualiser_metadata();
            }
            self.reset_feed_view();
        }

        self.refresh_search();
    }

    fn clear_conversations(&mut self) {
        self.cached_convs.clear();
        self.cached_convs_char.clear();
        self.conversation_counts = (0, 0);
        self.conversation_filter = None;
        self.conversation_matches.clear();
    }

    pub fn refresh_conversation_filter(&mut self) {
        if self
            .conversation_filter
            .as_ref()
            .is_some_and(|(kind, text)| *kind == self.conv_kind_filter && text == &self.conv_filter)
        {
            return;
        }
        let query = self.conv_filter.trim().to_lowercase();
        self.conversation_filter = Some((self.conv_kind_filter, self.conv_filter.clone()));
        self.conversation_matches.clear();
        for (index, conv) in self.cached_convs.iter().enumerate() {
            let kind = classify_conversation(&conv.key);
            let matches_kind = match self.conv_kind_filter {
                ConvFilterKind::All => true,
                ConvFilterKind::Private => kind == LoggedConvKind::Private,
                ConvFilterKind::Channels => kind == LoggedConvKind::Channel,
            };
            if matches_kind
                && (query.is_empty()
                    || conv.name.to_lowercase().contains(&query)
                    || conv.key.to_lowercase().contains(&query))
            {
                self.conversation_matches.push(index);
            }
        }
    }

    pub fn has_character_switcher(&self) -> bool {
        self.cached_chars
            .iter()
            .any(|c| !c.eq_ignore_ascii_case(&self.character))
    }

    pub fn refresh_search(&mut self) {
        if self.search != self.last_search_query {
            self.reset_feed_view();
        }
    }

    /// Return cached characters matching the current `char_filter` (case-insensitive).
    pub fn filtered_characters(&self) -> Vec<String> {
        let q = self.char_filter.trim().to_lowercase();
        if q.is_empty() {
            return self.cached_chars.clone();
        }
        self.cached_chars
            .iter()
            .filter(|c| c.to_lowercase().contains(&q))
            .cloned()
            .collect()
    }

    /// Return indices into `self.records` matching the current search query (oldest -> newest).
    pub fn filtered_indices(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            return (0..self.records.len()).collect();
        }
        self.records
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.text.to_lowercase().contains(&q) || r.sender.to_lowercase().contains(&q)
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    /// Given total filtered matches, return `(start_offset, hidden_older_count)` for the newest window.
    pub fn visible_window(&self, total_matches: usize) -> (usize, usize) {
        let limit = self.visible_limit.max(DEFAULT_VISIBLE_MESSAGES);
        if total_matches <= limit {
            (0, 0)
        } else {
            let start = total_matches - limit;
            (start, start)
        }
    }

    pub fn load_older(&mut self, total_matches: usize) {
        let current = self.visible_limit.max(DEFAULT_VISIBLE_MESSAGES);
        self.visible_limit = (current + LOAD_OLDER_STEP).min(total_matches);
    }

    pub fn load_all(&mut self, total_matches: usize) {
        self.visible_limit = total_matches.max(DEFAULT_VISIBLE_MESSAGES);
    }

    /// Navigate to an older or newer day (`delta = +1` for newer, `-1` for older).
    /// `self.days` is sorted newest-first (index 0 = newest).
    pub fn step_day(&mut self, newer: bool) {
        if self.days.is_empty() {
            return;
        }
        let next = match self.day {
            None => Some(self.days[0]),
            Some(cur) => {
                let pos = self.days.iter().position(|&d| d == cur);
                match pos {
                    Some(i) if newer => {
                        if i > 0 {
                            Some(self.days[i - 1])
                        } else {
                            Some(cur)
                        }
                    }
                    Some(i) => {
                        if i + 1 < self.days.len() {
                            Some(self.days[i + 1])
                        } else {
                            Some(cur)
                        }
                    }
                    None => Some(self.days[0]),
                }
            }
        };
        self.select_day(next);
    }

    pub fn format_copy_dump(&self) -> String {
        self.matches
            .iter()
            .filter_map(|&i| self.records.get(i))
            .map(|r| {
                let ts = r.time.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S");
                if r.sender.is_empty() {
                    format!("[{ts}] {}", r.text)
                } else {
                    format!("[{ts}] {}: {}", r.sender, r.text)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn selected_conv_name(&self) -> &str {
        self.cached_convs
            .iter()
            .find(|c| c.key == self.conv_key)
            .map(|c| c.name.as_str())
            .unwrap_or(if self.conv_key == CONSOLE_KEY {
                "Console"
            } else if self.conv_key.is_empty() {
                "No conversation selected"
            } else {
                &self.conv_key
            })
    }
}
