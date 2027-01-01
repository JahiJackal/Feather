pub(crate) mod persistence;
mod uploader;
pub use uploader::{ImageUploaderSettings, ShareXUploaderConfig};
mod mappings;
mod member_sort;
pub use member_sort::MemberSortMode;
mod matching;
pub use matching::{MatchCategory, MatchingSettings};
mod eicons;
pub use eicons::EiconCategory;
mod themes;
pub use themes::{CustomTheme, ThemeKind};

use crate::safe_path_component;
use fchat_protocol::ChannelMode;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum EmojiStyle {
    #[default]
    FluentFlat,
    Fluent3d,
    Twemoji,
    NotoColor,
    OpenMojiColor,
    OpenMojiBlack,
    NotoMono,
}

impl EmojiStyle {
    pub const ALL: [EmojiStyle; 7] = [
        EmojiStyle::FluentFlat,
        EmojiStyle::Fluent3d,
        EmojiStyle::Twemoji,
        EmojiStyle::NotoColor,
        EmojiStyle::OpenMojiColor,
        EmojiStyle::OpenMojiBlack,
        EmojiStyle::NotoMono,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::FluentFlat => "Microsoft Fluent (Flat)",
            Self::Fluent3d => "Microsoft Fluent (3D)",
            Self::Twemoji => "Twemoji (Discord / Twitter)",
            Self::NotoColor => "Google Noto Color",
            Self::OpenMojiColor => "OpenMoji Color",
            Self::OpenMojiBlack => "OpenMoji Black (Tinted)",
            Self::NotoMono => "Noto Emoji (Monochrome)",
        }
    }

    pub fn cache_key(&self) -> &'static str {
        match self {
            Self::FluentFlat => "fluent_flat",
            Self::Fluent3d => "fluent_3d",
            Self::Twemoji => "twemoji",
            Self::NotoColor => "noto_color",
            Self::OpenMojiColor => "openmoji_color",
            Self::OpenMojiBlack => "openmoji_black",
            Self::NotoMono => "noto_mono",
        }
    }

    pub fn is_tinted_mono(&self) -> bool {
        matches!(self, Self::OpenMojiBlack)
    }

    pub fn uses_font_only(&self) -> bool {
        matches!(self, Self::NotoMono)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ColorblindMode {
    #[default]
    None,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

impl ColorblindMode {
    pub const ALL: [ColorblindMode; 4] = [
        ColorblindMode::None,
        ColorblindMode::Protanopia,
        ColorblindMode::Deuteranopia,
        ColorblindMode::Tritanopia,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Protanopia => "Protanopia / Red-Green",
            Self::Deuteranopia => "Deuteranopia / Red-Green",
            Self::Tritanopia => "Tritanopia / Blue-Yellow",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ChatLayoutMode {
    Classic,
    #[default]
    Modern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum UiDensity {
    #[default]
    Basic,
    Compact,
}

impl UiDensity {
    pub fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Compact => "Compact",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TopTabDisplay {
    #[default]
    PictureAndName,
    PictureOnly,
    TextOnly,
}

impl TopTabDisplay {
    pub const ALL: [TopTabDisplay; 3] = [
        TopTabDisplay::PictureAndName,
        TopTabDisplay::PictureOnly,
        TopTabDisplay::TextOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PictureAndName => "Picture & Name",
            Self::PictureOnly => "Picture Only",
            Self::TextOnly => "Text Only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MediaEmbedPolicy {
    /// Embed media automatically in DMs with friends and bookmarks (default).
    #[default]
    FriendsAndBookmarks,
    /// Embed media automatically only in DMs with friends.
    FriendsOnly,
    /// Embed media automatically in all DMs and channels.
    Always,
    /// Never embed media automatically (per-conversation overrides still apply).
    Never,
}

impl MediaEmbedPolicy {
    pub const ALL: [MediaEmbedPolicy; 4] = [
        MediaEmbedPolicy::FriendsAndBookmarks,
        MediaEmbedPolicy::FriendsOnly,
        MediaEmbedPolicy::Always,
        MediaEmbedPolicy::Never,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::FriendsAndBookmarks => "Only with friends and bookmarks",
            Self::FriendsOnly => "Only with friends",
            Self::Always => "Always",
            Self::Never => "Never",
        }
    }

    pub fn allows_by_default(
        &self,
        is_dm: bool,
        is_console: bool,
        is_friend: bool,
        is_bookmarked: bool,
    ) -> bool {
        if is_console {
            return false;
        }
        match self {
            Self::FriendsAndBookmarks => is_dm && (is_friend || is_bookmarked),
            Self::FriendsOnly => is_dm && is_friend,
            Self::Always => true,
            Self::Never => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GalleryMode {
    /// Clean aspect-preserving thumbnail grid with full-resolution hover preview (default).
    #[default]
    HoverGrid,
    /// Compact grid with captions & click-to-lightbox (plus hover preview).
    Thumbnails,
    /// Full-width high-resolution vertical feed with full descriptions.
    FullView,
}

impl GalleryMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::HoverGrid => "Hover Grid",
            Self::Thumbnails => "Cards",
            Self::FullView => "Full Size",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TriState {
    #[default]
    Default,
    True,
    False,
}

impl TriState {
    pub fn resolve(self, default_val: bool) -> bool {
        match self {
            TriState::Default => default_val,
            TriState::True => true,
            TriState::False => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SavedSearch {
    pub kinks: Vec<(u64, String)>,
    pub genders: Vec<String>,
    pub orientations: Vec<String>,
    pub languages: Vec<String>,
    pub furryprefs: Vec<String>,
    pub roles: Vec<String>,
    pub positions: Vec<String>,
}

impl SavedSearch {
    pub fn is_empty(&self) -> bool {
        self.kinks.is_empty()
            && self.genders.is_empty()
            && self.orientations.is_empty()
            && self.languages.is_empty()
            && self.furryprefs.is_empty()
            && self.roles.is_empty()
            && self.positions.is_empty()
    }

    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (_, name) in &self.kinks {
            parts.push(name.clone());
        }
        parts.extend(self.genders.iter().cloned());
        parts.extend(self.orientations.iter().cloned());
        parts.extend(self.languages.iter().cloned());
        parts.extend(self.furryprefs.iter().cloned());
        parts.extend(self.roles.iter().cloned());
        parts.extend(self.positions.iter().cloned());
        if parts.is_empty() {
            "(Empty search)".to_string()
        } else {
            parts.join(", ")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoBackupFrequency {
    Disabled,
    Every6Hours,
    Daily,
    Every3Days,
    Weekly,
    Monthly,
}

impl AutoBackupFrequency {
    pub const ALL: &'static [Self] = &[
        Self::Disabled,
        Self::Every6Hours,
        Self::Daily,
        Self::Every3Days,
        Self::Weekly,
        Self::Monthly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Disabled => "Off (Manual only)",
            Self::Every6Hours => "Every 6 hours",
            Self::Daily => "Daily",
            Self::Every3Days => "Every 3 days",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
        }
    }

    pub fn interval_secs(self) -> Option<i64> {
        match self {
            Self::Disabled => None,
            Self::Every6Hours => Some(6 * 3600),
            Self::Daily => Some(24 * 3600),
            Self::Every3Days => Some(3 * 24 * 3600),
            Self::Weekly => Some(7 * 24 * 3600),
            Self::Monthly => Some(30 * 24 * 3600),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoBackupSettings {
    pub frequency: AutoBackupFrequency,
    pub backup_dir: Option<PathBuf>,
    pub max_backups_to_keep: usize,
    pub include_general_settings: bool,
    pub include_logs: bool,
    pub include_drafts: bool,
    pub include_character_settings: bool,
    pub last_backup_unix: Option<i64>,
}

impl Default for AutoBackupSettings {
    fn default() -> Self {
        Self {
            frequency: AutoBackupFrequency::Disabled,
            backup_dir: None,
            max_backups_to_keep: 5,
            include_general_settings: true,
            include_logs: true,
            include_drafts: true,
            include_character_settings: true,
            last_backup_unix: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SpellcheckLanguage {
    pub code: String,
    pub dic_path: PathBuf,
    pub aff_path: PathBuf,
    pub enabled: bool,
}

impl Default for SpellcheckLanguage {
    fn default() -> Self {
        Self {
            code: String::new(),
            dic_path: PathBuf::new(),
            aff_path: PathBuf::new(),
            enabled: true,
        }
    }
}

/// A named character height preset extracted from FPM `feathersizes`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SavedVisualiserSize {
    pub name: String,
    pub height_cm: f64,
    pub label: String,
}

/// A saved character snapshot for quick side-by-side comparison in the Visualiser.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SavedVisualiserCharacter {
    pub skin_tone: Option<[u8; 3]>,
    pub nail_color: Option<[u8; 3]>,
    pub name: String,
    /// Default body silhouette shape: `"male"` or `"female"`.
    pub body_shape: String,
    pub height_cm: Option<f64>,
    pub height_label: Option<String>,
    pub height_image_url: Option<String>,
    pub penis_length_cm: Option<f64>,
    pub penis_diameter_cm: Option<f64>,
    pub penis_label: Option<String>,
    pub penis_image_url: Option<String>,
    pub penis_side_image_url: Option<String>,
    pub foot_length_cm: Option<f64>,
    pub foot_label: Option<String>,
    pub sizes: Vec<SavedVisualiserSize>,
    pub volume_liters: Option<f64>,
    pub volume_infinite: bool,
    pub volume_tier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub account: String,
    pub host: String,
    pub save_login: bool,
    pub auto_login: bool,
    pub theme: ThemeKind,
    pub matching: MatchingSettings,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_themes: Vec<CustomTheme>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_custom_theme: Option<usize>,
    pub emoji_style: EmojiStyle,
    pub colorblind_mode: ColorblindMode,
    pub ui_density: UiDensity,
    pub top_tab_display: TopTabDisplay,
    /// Linux X11/XWayland: draw Feather's own window controls in the top bar.
    pub integrated_titlebar: bool,
    pub layout_mode: ChatLayoutMode,
    pub message_grouping: bool,
    pub show_user_message_dividers: bool,
    pub show_avatars: bool,
    #[serde(alias = "show_horizon_portraits")]
    pub show_custom_portraits: bool,
    #[serde(alias = "show_horizon_name_colors")]
    pub show_custom_name_colors: bool,
    pub animated_eicons: bool,
    pub keep_chat_focus_in_eicon_picker: bool,
    pub media_embed_policy: MediaEmbedPolicy,
    pub use_12_hour_time: bool,
    pub show_seconds: bool,
    pub enter_send: bool,
    pub show_send_button: bool,
    pub save_drafts: bool,
    pub play_sound: bool,
    pub sound_volume: f32,
    pub desktop_notifications: bool,
    pub always_notify: bool,
    pub highlight_self: bool,
    pub highlight_words: Vec<String>,
    pub highlight_users: Vec<String>,
    pub disallowed_tags: Vec<String>,
    pub log_messages: bool,
    pub log_channels: bool,
    pub log_ads: bool,
    pub event_messages_in_active_tab: bool,
    pub show_signin_notifications: bool,
    pub pm_status_messages: bool,
    pub show_join_messages: bool,
    pub show_gender_markers: bool,
    pub use_status_symbols: bool,
    /// Mark PM sidebar cards whose latest chat line came from the partner.
    pub mark_awaiting_reply: bool,
    pub default_member_sort: MemberSortMode,
    pub compact_friends_list: bool,
    pub compact_friends_as_names: bool,
    pub compact_chat_line_breaks: bool,
    pub idle_timer_minutes: u32,
    pub font_size: f32,
    pub custom_font_path: Option<PathBuf>,
    pub pinned_characters: Vec<String>,
    pub custom_log_dir: Option<PathBuf>,
    pub gallery_mode: GalleryMode,
    pub gallery_thumb_size: f32,
    pub image_uploader: ImageUploaderSettings,
    pub search_history: Vec<SavedSearch>,
    pub pinned_eicons: Vec<String>,
    pub eicon_mosaics: Vec<String>,
    pub eicon_categories: Vec<EiconCategory>,
    /// Globally "vanished" users (soft-ignored across all characters: ads, online lists, and
    /// search results hidden, while PMs and public channel chat remain visible with distinct styling).
    pub vanished_users: Vec<String>,
    /// Custom global per-character name prefixes (lowercased character name -> sanitized prefix text).
    /// Rendered in bold before the character's name everywhere across all characters.
    pub character_prefixes: BTreeMap<String, String>,
    pub spellcheck_enabled: bool,
    pub spellcheck_en_us_enabled: bool,
    pub spellcheck_languages: Vec<SpellcheckLanguage>,
    pub custom_dictionary: Vec<String>,
    pub check_for_updates: bool,
    pub dismissed_update_version: Option<String>,
    pub auto_backup: AutoBackupSettings,
    pub visualiser_skin_tone: [u8; 3],
    pub visualiser_tip_tone: Option<[u8; 3]>,
    pub visualiser_base_tone: Option<[u8; 3]>,
    pub saved_visualiser_characters: Vec<SavedVisualiserCharacter>,
    /// Last-clicked F-List site notification & note counts per account (lowercased account name),
    /// so the sidebar Bell/Mail buttons only shine when the count changes since last clicked.
    pub acknowledged_site_counts: BTreeMap<String, AcknowledgedSiteCounts>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AcknowledgedSiteCounts {
    pub notifications: Option<usize>,
    pub notes: Option<usize>,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            account: String::new(),
            host: fchat_protocol::DEFAULT_WS_URL.to_string(),
            save_login: true,
            auto_login: false,
            theme: ThemeKind::DefaultNavy,
            matching: MatchingSettings::default(),
            custom_themes: Vec::new(),
            active_custom_theme: None,
            emoji_style: EmojiStyle::default(),
            colorblind_mode: ColorblindMode::None,
            ui_density: UiDensity::Basic,
            top_tab_display: TopTabDisplay::PictureAndName,
            integrated_titlebar: true,
            layout_mode: ChatLayoutMode::Modern,
            message_grouping: true,
            show_user_message_dividers: false,
            show_avatars: true,
            show_custom_portraits: true,
            show_custom_name_colors: true,
            animated_eicons: true,
            keep_chat_focus_in_eicon_picker: false,
            media_embed_policy: MediaEmbedPolicy::default(),
            use_12_hour_time: false,
            show_seconds: false,
            enter_send: true,
            show_send_button: false,
            save_drafts: true,
            play_sound: true,
            sound_volume: 0.7,
            desktop_notifications: true,
            always_notify: false,
            highlight_self: true,
            highlight_words: Vec::new(),
            highlight_users: Vec::new(),
            disallowed_tags: Vec::new(),
            log_messages: true,
            log_channels: true,
            log_ads: false,
            event_messages_in_active_tab: true,
            show_signin_notifications: true,
            pm_status_messages: true,
            show_join_messages: false,
            show_gender_markers: false,
            use_status_symbols: false,
            mark_awaiting_reply: false,
            default_member_sort: MemberSortMode::Normal,
            compact_friends_list: false,
            compact_friends_as_names: false,
            compact_chat_line_breaks: false,
            idle_timer_minutes: 0,
            font_size: 14.0,
            custom_font_path: None,
            pinned_characters: Vec::new(),
            custom_log_dir: None,
            gallery_mode: GalleryMode::HoverGrid,
            gallery_thumb_size: 160.0,
            image_uploader: ImageUploaderSettings::default(),
            search_history: Vec::new(),
            pinned_eicons: Vec::new(),
            eicon_mosaics: Vec::new(),
            eicon_categories: Vec::new(),
            vanished_users: Vec::new(),
            character_prefixes: BTreeMap::new(),
            spellcheck_enabled: true,
            spellcheck_en_us_enabled: true,
            spellcheck_languages: Vec::new(),
            custom_dictionary: Vec::new(),
            check_for_updates: true,
            dismissed_update_version: None,
            auto_backup: AutoBackupSettings::default(),
            visualiser_skin_tone: [194, 133, 103],
            visualiser_tip_tone: None,
            visualiser_base_tone: None,
            saved_visualiser_characters: Vec::new(),
            acknowledged_site_counts: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelGroup {
    pub id: String,
    pub name: String,
    pub collapsed: bool,
    pub channels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AdEntry {
    pub id: String,
    pub disabled: bool,
    pub tags: Vec<String>,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedAdCampaign {
    pub id: String,
    pub name: String,
    /// When true, rotate only through `ad_ids` (enabled, non-empty ads).
    /// When false, rotate through enabled ads matching `tags` (or all enabled ads when empty).
    pub use_specific_ads: bool,
    pub tags: Vec<String>,
    pub ad_ids: Vec<String>,
    /// Target channel IDs (e.g. `"Frontpage"`, `"ADH-..."`).
    pub channels: Vec<String>,
    pub random_order: bool,
    pub timeout_mins: u64,
    pub interval_mins: u64,
}

impl Default for SavedAdCampaign {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            use_specific_ads: false,
            tags: Vec::new(),
            ad_ids: Vec::new(),
            channels: Vec::new(),
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ChannelAdSettings {
    pub ads: Vec<String>,
    pub random_order: bool,
    pub last_ad_timestamp_ms: i64,
}

impl GeneralSettings {
    pub fn is_compact_ui(&self) -> bool {
        self.ui_density.is_compact()
    }

    pub fn effective_compact_friends_list(&self) -> bool {
        self.compact_friends_list || self.ui_density.is_compact()
    }

    pub fn effective_compact_friends_as_names(&self) -> bool {
        self.effective_compact_friends_list() && self.compact_friends_as_names
    }

    pub fn effective_compact_chat_line_breaks(&self) -> bool {
        self.compact_chat_line_breaks || self.ui_density.is_compact()
    }

    pub fn is_vanished(&self, name: &str) -> bool {
        self.vanished_users
            .iter()
            .any(|u| u.eq_ignore_ascii_case(name))
    }

    pub fn vanish_user(&mut self, name: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() || self.is_vanished(trimmed) {
            return false;
        }
        self.vanished_users.push(trimmed.to_string());
        true
    }

    pub fn unvanish_user(&mut self, name: &str) -> bool {
        let before = self.vanished_users.len();
        self.vanished_users
            .retain(|u| !u.eq_ignore_ascii_case(name));
        self.vanished_users.len() != before
    }

    pub fn site_notifications_should_shine(&self, account: &str, count: usize) -> bool {
        let seen = self
            .acknowledged_site_counts
            .get(&account.trim().to_lowercase())
            .and_then(|c| c.notifications);
        count > 0 && seen != Some(count)
    }

    pub fn site_notes_should_shine(&self, account: &str, count: usize) -> bool {
        let seen = self
            .acknowledged_site_counts
            .get(&account.trim().to_lowercase())
            .and_then(|c| c.notes);
        count > 0 && seen != Some(count)
    }

    pub fn acknowledge_site_notifications(&mut self, account: &str, count: usize) {
        let key = account.trim().to_lowercase();
        if !key.is_empty() {
            self.acknowledged_site_counts
                .entry(key)
                .or_default()
                .notifications = Some(count);
        }
    }

    pub fn acknowledge_site_notes(&mut self, account: &str, count: usize) {
        let key = account.trim().to_lowercase();
        if !key.is_empty() {
            self.acknowledged_site_counts.entry(key).or_default().notes = Some(count);
        }
    }

    pub fn character_prefix(&self, name: &str) -> Option<&str> {
        let key = name.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        self.character_prefixes
            .get(&key)
            .map(String::as_str)
            .filter(|p| !p.is_empty())
    }

    pub fn set_character_prefix(&mut self, name: &str, raw_prefix: &str) -> bool {
        let key = name.trim().to_ascii_lowercase();
        if key.is_empty() {
            return false;
        }
        let cleaned = sanitize_character_prefix(raw_prefix);
        if cleaned.is_empty() {
            return self.character_prefixes.remove(&key).is_some();
        }
        if self.character_prefixes.get(&key).map(String::as_str) == Some(cleaned.as_str()) {
            return false;
        }
        self.character_prefixes.insert(key, cleaned);
        true
    }

    pub fn remove_character_prefix(&mut self, name: &str) -> bool {
        let key = name.trim().to_ascii_lowercase();
        if key.is_empty() {
            return false;
        }
        self.character_prefixes.remove(&key).is_some()
    }
}

/// Sanitize a user-entered character name prefix:
/// - Strips `[eicon]...[/eicon]` and `[icon]...[/icon]` blocks (case-insensitive) so eicons are disallowed.
/// - Strips control characters/newlines and collapses repeated whitespace.
/// - Preserves Unicode symbols and emojis, capped to 24 Unicode scalar values.
pub fn sanitize_character_prefix(raw: &str) -> String {
    let stripped = strip_bbcode_block_ci(raw, "eicon");
    let stripped = strip_bbcode_block_ci(&stripped, "icon");
    let mut out = String::new();
    let mut prev_space = false;
    for ch in stripped.chars() {
        if ch.is_control() {
            continue;
        }
        if ch.is_whitespace() {
            if !out.is_empty() && !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    let trimmed = out.trim();
    trimmed
        .chars()
        .take(24)
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn strip_bbcode_block_ci(input: &str, tag: &str) -> String {
    let open = format!("[{tag}]");
    let close = format!("[/{tag}]");
    let mut cur = input.to_string();
    loop {
        let lower = cur.to_ascii_lowercase();
        if let Some(start) = lower.find(&open) {
            if let Some(end_rel) = lower[start + open.len()..].find(&close) {
                let end = start + open.len() + end_rel + close.len();
                cur.replace_range(start..end, "");
            } else {
                cur.replace_range(start..start + open.len(), "");
            }
        } else if let Some(start) = lower.find(&close) {
            cur.replace_range(start..start + close.len(), "");
        } else {
            break;
        }
    }
    cur
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConversationSettings {
    pub notify: TriState,
    pub highlight: TriState,
    pub join_messages: TriState,
    pub log_messages: TriState,
    pub status_messages: TriState,
    pub media_embeds: TriState,
    pub default_highlights: bool,
    pub highlight_words: Vec<String>,
    pub highlight_users: Vec<String>,
    pub muted: bool,
    pub ad_settings: ChannelAdSettings,
}

impl Default for ConversationSettings {
    fn default() -> Self {
        Self {
            notify: TriState::Default,
            highlight: TriState::Default,
            join_messages: TriState::Default,
            log_messages: TriState::Default,
            status_messages: TriState::Default,
            media_embeds: TriState::Default,
            default_highlights: true,
            highlight_words: Vec::new(),
            highlight_users: Vec::new(),
            muted: false,
            ad_settings: ChannelAdSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CharacterSettings {
    pub pinned_channels: Vec<String>,
    pub pinned_private: Vec<String>,
    /// User-defined sidebar order for private message conversations (lowercased partner names).
    pub private_order: Vec<String>,
    /// User-defined sidebar order for channels (lowercased channel IDs).
    pub channel_order: Vec<String>,
    pub channel_groups: Vec<ChannelGroup>,
    /// User-defined folders for private message conversations (`channels` stores partner names).
    pub pm_groups: Vec<ChannelGroup>,
    /// Explicit member list sorts keyed by channel conversation key.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub channel_member_sorts: HashMap<String, MemberSortMode>,
    pub channel_modes: HashMap<String, ChannelMode>,
    /// Unsent Horizon drafts, consumed once when the corresponding chat opens.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub imported_drafts: HashMap<String, String>,
    pub conversation_settings: HashMap<String, ConversationSettings>,
    pub recent_private: Vec<String>,
    pub recent_channels: Vec<(String, String)>,
    pub hidden_users: Vec<String>,
    pub ads: Vec<AdEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ad_campaigns: Vec<SavedAdCampaign>,
    pub status_history: Vec<String>,
    pub status_pins: Vec<String>,
    pub favorite_eicons: Vec<String>,
    pub recent_eicons: Vec<String>,
    /// Most frequently sent first, most recently sent first for ties.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub eicon_usage: Vec<(String, u64)>,
    /// Counters already included in eicon_usage, by sync device and folded eicon name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub eicon_usage_sources: BTreeMap<String, BTreeMap<String, u64>>,
    pub highlight_words: Vec<String>,
    pub highlight_users: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SettingsStore {
    data_dir: PathBuf,
}

impl SettingsStore {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Store password persistently.
    /// - On Windows/macOS, stores in the persistent OS Credential Manager / Keychain (falling back
    ///   to an owner-only file in `data_dir`).
    /// - On Linux, `keyring`'s `linux-native` backend uses the volatile in-memory kernel `keyutils`
    ///   keyring (cleared on reboot), so we always persist to the `0o600` file in `data_dir` as well.
    pub fn save_password(&self, account: &str, password: &str) {
        if let Ok(entry) = keyring::Entry::new("feather-flist", account) {
            if entry.set_password(password).is_ok() {
                #[cfg(not(target_os = "linux"))]
                return;
            }
        }
        self.write_persistent_password_file(account, password);
    }

    fn write_persistent_password_file(&self, account: &str, password: &str) {
        let _ = fs::create_dir_all(&self.data_dir);
        let path = self
            .data_dir
            .join(format!(".cred_{}", safe_path_component(account)));
        let obfuscated: Vec<u8> = password
            .as_bytes()
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ (0xA5u8.wrapping_add((i as u8).wrapping_mul(17))))
            .collect();
        let _ = fs::write(&path, obfuscated);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
    }

    pub fn load_password(&self, account: &str) -> Option<String> {
        if account.is_empty() {
            return None;
        }
        let path = self
            .data_dir
            .join(format!(".cred_{}", safe_path_component(account)));
        for service in ["feather-flist", "fchat-rs-flist", "horizon-rs-flist"] {
            if let Ok(entry) = keyring::Entry::new(service, account) {
                if let Ok(pw) = entry.get_password() {
                    if !pw.is_empty() {
                        // On Linux, backfill volatile keyutils password to persistent 0600 file
                        // so it survives the next reboot without re-entering.
                        #[cfg(target_os = "linux")]
                        if !path.exists() {
                            self.write_persistent_password_file(account, &pw);
                        }
                        return Some(pw);
                    }
                }
            }
        }
        let bytes = fs::read(&path).ok()?;
        let decoded: Vec<u8> = bytes
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ (0xA5u8.wrapping_add((i as u8).wrapping_mul(17))))
            .collect();
        String::from_utf8(decoded).ok()
    }

    pub fn clear_password(&self, account: &str) {
        for service in ["feather-flist", "fchat-rs-flist", "horizon-rs-flist"] {
            if let Ok(entry) = keyring::Entry::new(service, account) {
                let _ = entry.delete_credential();
            }
        }
        let path = self
            .data_dir
            .join(format!(".cred_{}", safe_path_component(account)));
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_character_prefix_allows_emoji_and_strips_eicons() {
        assert_eq!(sanitize_character_prefix("  👑 VIP  "), "👑 VIP");
        assert_eq!(
            sanitize_character_prefix("★ [eicon]cool_icon[/eicon] [EICON]x[/EICON] Friend"),
            "★ Friend"
        );
        assert_eq!(
            sanitize_character_prefix("[icon]Someone[/icon]🔥\n\tRP"),
            "🔥RP"
        );
        assert_eq!(sanitize_character_prefix("[eicon]only_eicon[/eicon]"), "");
    }

    #[test]
    fn test_general_settings_character_prefix_crud() {
        let mut general = GeneralSettings::default();
        assert_eq!(general.character_prefix("Alice"), None);

        assert!(general.set_character_prefix("Alice", "👑 Bestie"));
        assert_eq!(general.character_prefix("alice"), Some("👑 Bestie"));
        assert_eq!(general.character_prefix("ALICE"), Some("👑 Bestie"));

        // Setting the same value is a no-op
        assert!(!general.set_character_prefix("Alice", "  👑 Bestie "));

        // Setting only an eicon clears the prefix
        assert!(general.set_character_prefix("Alice", "[eicon]heart[/eicon]"));
        assert_eq!(general.character_prefix("Alice"), None);

        assert!(general.set_character_prefix("Bob", "★"));
        assert!(general.remove_character_prefix("bob"));
        assert_eq!(general.character_prefix("Bob"), None);
    }

    #[test]
    fn test_media_embed_policy_rules() {
        // Default is FriendsAndBookmarks
        assert_eq!(
            GeneralSettings::default().media_embed_policy,
            MediaEmbedPolicy::FriendsAndBookmarks
        );

        let fb = MediaEmbedPolicy::FriendsAndBookmarks;
        assert!(fb.allows_by_default(true, false, true, false));
        assert!(fb.allows_by_default(true, false, false, true));
        assert!(!fb.allows_by_default(true, false, false, false));
        assert!(!fb.allows_by_default(false, false, true, true)); // channel
        assert!(!fb.allows_by_default(false, true, true, true)); // console

        let fo = MediaEmbedPolicy::FriendsOnly;
        assert!(fo.allows_by_default(true, false, true, false));
        assert!(!fo.allows_by_default(true, false, false, true)); // bookmark only
        assert!(!fo.allows_by_default(false, false, true, false)); // channel

        let always = MediaEmbedPolicy::Always;
        assert!(always.allows_by_default(true, false, false, false));
        assert!(always.allows_by_default(false, false, false, false)); // channel
        assert!(!always.allows_by_default(false, true, false, false)); // console

        let never = MediaEmbedPolicy::Never;
        assert!(!never.allows_by_default(true, false, true, true));
        assert!(!never.allows_by_default(false, false, true, true));
    }

    #[test]
    fn test_acknowledged_site_counts_shine_only_on_change() {
        let mut general = GeneralSettings::default();
        // Zero never shines; unacknowledged non-zero shines.
        assert!(!general.site_notifications_should_shine("AliceAcct", 0));
        assert!(general.site_notifications_should_shine("AliceAcct", 5));
        assert!(!general.site_notes_should_shine("AliceAcct", 0));
        assert!(general.site_notes_should_shine("AliceAcct", 2));

        // Clicking acknowledges the current count (case-insensitive per account).
        general.acknowledge_site_notifications("AliceAcct", 5);
        general.acknowledge_site_notes("AliceAcct", 2);
        assert!(!general.site_notifications_should_shine("aliceacct", 5));
        assert!(!general.site_notes_should_shine("aliceacct", 2));
        // Other accounts remain independent.
        assert!(general.site_notifications_should_shine("BobAcct", 5));

        // Any change in non-zero count shines again; dropping to 0 stays quiet.
        assert!(general.site_notifications_should_shine("AliceAcct", 6));
        assert!(general.site_notifications_should_shine("AliceAcct", 4));
        assert!(!general.site_notifications_should_shine("AliceAcct", 0));
        assert!(general.site_notes_should_shine("AliceAcct", 3));

        // Persists across JSON serialization.
        let json = serde_json::to_string(&general).unwrap();
        let loaded: GeneralSettings = serde_json::from_str(&json).unwrap();
        assert!(!loaded.site_notifications_should_shine("AliceAcct", 5));
        assert!(!loaded.site_notes_should_shine("AliceAcct", 2));
        assert!(loaded.site_notifications_should_shine("AliceAcct", 6));
    }

    #[test]
    fn test_show_send_button_defaults_hidden_and_roundtrips() {
        assert!(!GeneralSettings::default().show_send_button);

        // Older settings files without `show_send_button` stay hidden by default.
        let legacy: GeneralSettings = serde_json::from_str(r#"{"enter_send":false}"#).unwrap();
        assert!(!legacy.enter_send);
        assert!(!legacy.show_send_button);

        let mut enabled = GeneralSettings::default();
        enabled.show_send_button = true;
        let json = serde_json::to_string(&enabled).unwrap();
        let loaded: GeneralSettings = serde_json::from_str(&json).unwrap();
        assert!(loaded.show_send_button);
    }

    #[test]
    fn test_ui_density_defaults_basic_and_roundtrips() {
        let def = GeneralSettings::default();
        assert_eq!(def.ui_density, UiDensity::Basic);
        assert!(!def.is_compact_ui());
        assert!(!def.effective_compact_friends_list());
        assert!(!def.effective_compact_friends_as_names());
        assert!(!def.effective_compact_chat_line_breaks());

        // Older settings files without `ui_density` or `compact_friends_as_names` default cleanly.
        let legacy: GeneralSettings = serde_json::from_str(
            r#"{"compact_chat_line_breaks":true,"compact_friends_list":true}"#,
        )
        .unwrap();
        assert_eq!(legacy.ui_density, UiDensity::Basic);
        assert!(!legacy.is_compact_ui());
        assert!(legacy.effective_compact_chat_line_breaks());
        assert!(legacy.effective_compact_friends_list());
        assert!(!legacy.effective_compact_friends_as_names());

        // Secondary toggle only hides Character Friend cards when compact friends list is active.
        let mut names_only_pref = GeneralSettings::default();
        names_only_pref.compact_friends_as_names = true;
        assert!(!names_only_pref.effective_compact_friends_as_names());
        names_only_pref.compact_friends_list = true;
        assert!(names_only_pref.effective_compact_friends_as_names());

        // Compact density enables compact friends & compact chat line breaks automatically,
        // while keeping Character Friend cards on unless `compact_friends_as_names` is enabled.
        let mut compact = GeneralSettings::default();
        compact.ui_density = UiDensity::Compact;
        assert!(compact.is_compact_ui());
        assert!(compact.effective_compact_friends_list());
        assert!(!compact.effective_compact_friends_as_names());
        assert!(compact.effective_compact_chat_line_breaks());

        compact.compact_friends_as_names = true;
        assert!(compact.effective_compact_friends_as_names());

        let json = serde_json::to_string(&compact).unwrap();
        let loaded: GeneralSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.ui_density, UiDensity::Compact);
        assert!(loaded.compact_friends_as_names);
    }

    #[test]
    fn test_top_tab_display_defaults_to_picture_and_name_and_roundtrips() {
        assert_eq!(
            GeneralSettings::default().top_tab_display,
            TopTabDisplay::PictureAndName
        );

        // Older settings files without `top_tab_display` keep the existing picture + name tabs.
        let legacy: GeneralSettings = serde_json::from_str(r#"{"ui_density":"Compact"}"#).unwrap();
        assert_eq!(legacy.top_tab_display, TopTabDisplay::PictureAndName);

        for mode in TopTabDisplay::ALL {
            let mut settings = GeneralSettings::default();
            settings.top_tab_display = mode;
            let json = serde_json::to_string(&settings).unwrap();
            let loaded: GeneralSettings = serde_json::from_str(&json).unwrap();
            assert_eq!(loaded.top_tab_display, mode);
        }
    }

    #[test]
    fn test_integrated_titlebar_defaults_on_and_roundtrips() {
        assert!(GeneralSettings::default().integrated_titlebar);

        let legacy: GeneralSettings = serde_json::from_str(r#"{"ui_density":"Compact"}"#).unwrap();
        assert!(legacy.integrated_titlebar);

        let mut settings = GeneralSettings::default();
        settings.integrated_titlebar = false;
        let json = serde_json::to_string(&settings).unwrap();
        let loaded: GeneralSettings = serde_json::from_str(&json).unwrap();
        assert!(!loaded.integrated_titlebar);
    }
}
