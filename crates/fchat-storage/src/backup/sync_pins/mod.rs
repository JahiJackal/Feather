//! Syncable user data: pins, sidebar folders/ordering, status pins & ads,
//! vanished/hidden users, character prefixes, highlights, per-conversation
//! overrides, custom themes, saved Visualiser characters, custom dictionary,
//! eicon usage, saved searches, and unsent drafts.
mod merge;
#[cfg(test)]
mod tests;

use super::sync_logs::{check, valid};
use crate::drafts::SyncDraft;
use crate::{
    safe_path_component, AdEntry, ChannelGroup, ConversationSettings, CustomTheme, EiconCategory,
    SavedSearch, SavedVisualiserCharacter, SettingsStore,
};
use fchat_protocol::ChannelMode;
use merge::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::Path;

pub const MAX_PINS_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharacterPins {
    pub pinned_channels: Vec<String>,
    pub pinned_private: Vec<String>,
    pub favorite_eicons: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub channel_order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub private_order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub channel_groups: Vec<ChannelGroup>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pm_groups: Vec<ChannelGroup>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub status_pins: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub status_history: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ads: Vec<AdEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_users: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub highlight_words: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub highlight_users: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub channel_modes: BTreeMap<String, ChannelMode>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub conversation_settings: BTreeMap<String, ConversationSettings>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_eicons: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub eicon_usage: Vec<(String, u64)>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub drafts: BTreeMap<String, SyncDraft>,
}

impl CharacterPins {
    pub fn is_empty(&self) -> bool {
        self.pinned_channels.is_empty()
            && self.pinned_private.is_empty()
            && self.favorite_eicons.is_empty()
            && self.channel_order.is_empty()
            && self.private_order.is_empty()
            && self.channel_groups.is_empty()
            && self.pm_groups.is_empty()
            && self.status_pins.is_empty()
            && self.status_history.is_empty()
            && self.ads.is_empty()
            && self.hidden_users.is_empty()
            && self.highlight_words.is_empty()
            && self.highlight_users.is_empty()
            && self.channel_modes.is_empty()
            && self.conversation_settings.is_empty()
            && self.recent_eicons.is_empty()
            && self.eicon_usage.is_empty()
            && self.drafts.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinsSnapshot {
    pub pinned_characters: Vec<String>,
    pub pinned_eicons: Vec<String>,
    pub eicon_mosaics: Vec<String>,
    pub eicon_categories: Vec<EiconCategory>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vanished_users: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub character_prefixes: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub highlight_words: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub highlight_users: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub disallowed_tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_themes: Vec<CustomTheme>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub saved_visualiser_characters: Vec<SavedVisualiserCharacter>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_dictionary: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub search_history: Vec<SavedSearch>,
    /// Keyed by safe character folder name (`<data_dir>/<character>/character_settings.json`).
    pub characters: BTreeMap<String, CharacterPins>,
}

impl PinsSnapshot {
    /// Deterministic SHA-256 fingerprint of this snapshot for verifying shared baselines.
    pub fn hash(&self) -> [u8; 32] {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        Sha256::digest(&bytes).into()
    }

    /// Look up merged data for a character name (matching safe path component case-insensitively).
    pub fn for_character(&self, character: &str) -> CharacterPins {
        let safe = safe_path_component(character);
        if let Some(pins) = self.characters.get(&safe) {
            return pins.clone();
        }
        self.characters
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&safe))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    /// Read current syncable state from `general_settings.json` and all valid character folders.
    pub fn read(store: &SettingsStore) -> io::Result<Self> {
        let general = store.load_general();
        let read_drafts = general.save_drafts;
        let mut characters = BTreeMap::new();
        let entries = match fs::read_dir(store.data_dir()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::from_general(general, characters));
            }
            entries => entries?,
        };
        for entry in entries {
            let entry = entry?;
            let Ok(character) = entry.file_name().into_string() else {
                continue;
            };
            if !valid(&character) || character == "_" || !entry.file_type()?.is_dir() {
                continue;
            }
            let file = entry.path().join("character_settings.json");
            let has_settings = match file.symlink_metadata() {
                Ok(m) if m.is_file() => true,
                Ok(_) => false,
                Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                Err(e) => return Err(e),
            };
            let drafts_file = entry.path().join("drafts.txt");
            let has_drafts = read_drafts
                && match drafts_file.symlink_metadata() {
                    Ok(m) if m.is_file() => true,
                    Ok(_) => false,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                    Err(e) => return Err(e),
                };
            if !has_settings && !has_drafts {
                continue;
            }
            let cs = if has_settings {
                store.load_character(&character)
            } else {
                Default::default()
            };
            let drafts = if has_drafts {
                store
                    .load_drafts(&character)
                    .map(|d| d.to_sync_map())
                    .unwrap_or_default()
            } else {
                BTreeMap::new()
            };
            let default_cs = ConversationSettings::default();
            let conversation_settings: BTreeMap<String, ConversationSettings> = cs
                .conversation_settings
                .into_iter()
                .filter(|(_, v)| *v != default_cs)
                .collect();
            let pins = CharacterPins {
                pinned_channels: cs.pinned_channels,
                pinned_private: cs.pinned_private,
                favorite_eicons: cs.favorite_eicons,
                channel_order: cs.channel_order,
                private_order: cs.private_order,
                channel_groups: cs.channel_groups,
                pm_groups: cs.pm_groups,
                status_pins: cs.status_pins,
                status_history: cs.status_history,
                ads: cs.ads,
                hidden_users: cs.hidden_users,
                highlight_words: cs.highlight_words,
                highlight_users: cs.highlight_users,
                channel_modes: cs.channel_modes.into_iter().collect(),
                conversation_settings,
                recent_eicons: cs.recent_eicons,
                eicon_usage: cs.eicon_usage,
                drafts,
            };
            if !pins.is_empty() {
                characters.insert(character, pins);
            }
        }
        Ok(Self::from_general(general, characters))
    }

    fn from_general(
        general: crate::GeneralSettings,
        characters: BTreeMap<String, CharacterPins>,
    ) -> Self {
        Self {
            pinned_characters: general.pinned_characters,
            pinned_eicons: general.pinned_eicons,
            eicon_mosaics: general.eicon_mosaics,
            eicon_categories: general.eicon_categories,
            vanished_users: general.vanished_users,
            character_prefixes: general.character_prefixes,
            highlight_words: general.highlight_words,
            highlight_users: general.highlight_users,
            disallowed_tags: general.disallowed_tags,
            custom_themes: general.custom_themes,
            saved_visualiser_characters: general.saved_visualiser_characters,
            custom_dictionary: general.custom_dictionary,
            search_history: general.search_history,
            characters,
        }
    }

    /// Symmetric three-way merge. Both sides pass the same `(primary, secondary)` order
    /// (e.g. `(client, server)`) so both devices converge to the exact same snapshot.
    /// When `base` is `None` (first sync or baseline mismatch), falls back to a safe union.
    pub fn merge(primary: &Self, secondary: &Self, base: Option<&Self>) -> Self {
        let empty = Self::default();
        let base = base.unwrap_or(&empty);

        let pinned_characters = merge_ordered_ci(
            &primary.pinned_characters,
            &secondary.pinned_characters,
            &base.pinned_characters,
        );
        let pinned_eicons = merge_ordered_ci(
            &primary.pinned_eicons,
            &secondary.pinned_eicons,
            &base.pinned_eicons,
        );
        let eicon_mosaics = merge_ordered_ci(
            &primary.eicon_mosaics,
            &secondary.eicon_mosaics,
            &base.eicon_mosaics,
        );
        let eicon_categories = merge_categories(
            &primary.eicon_categories,
            &secondary.eicon_categories,
            &base.eicon_categories,
            &eicon_mosaics,
        );
        let vanished_users = merge_ordered_ci(
            &primary.vanished_users,
            &secondary.vanished_users,
            &base.vanished_users,
        );
        let character_prefixes = merge_map_3way(
            &primary.character_prefixes,
            &secondary.character_prefixes,
            &base.character_prefixes,
        );
        let highlight_words = merge_ordered_ci(
            &primary.highlight_words,
            &secondary.highlight_words,
            &base.highlight_words,
        );
        let highlight_users = merge_ordered_ci(
            &primary.highlight_users,
            &secondary.highlight_users,
            &base.highlight_users,
        );
        let disallowed_tags = merge_ordered_ci(
            &primary.disallowed_tags,
            &secondary.disallowed_tags,
            &base.disallowed_tags,
        );
        let custom_themes = merge_custom_themes(
            &primary.custom_themes,
            &secondary.custom_themes,
            &base.custom_themes,
        );
        let saved_visualiser_characters = merge_visualiser_chars(
            &primary.saved_visualiser_characters,
            &secondary.saved_visualiser_characters,
            &base.saved_visualiser_characters,
        );
        let custom_dictionary = merge_ordered_ci(
            &primary.custom_dictionary,
            &secondary.custom_dictionary,
            &base.custom_dictionary,
        );
        let search_history = merge_saved_searches(
            &primary.search_history,
            &secondary.search_history,
            &base.search_history,
        );

        let mut char_names: BTreeMap<String, String> = BTreeMap::new();
        for name in primary
            .characters
            .keys()
            .chain(secondary.characters.keys())
            .chain(base.characters.keys())
        {
            if valid(name) && name != "_" {
                char_names
                    .entry(name.to_ascii_lowercase())
                    .or_insert_with(|| name.clone());
            }
        }

        let mut characters = BTreeMap::new();
        for name in char_names.into_values() {
            let p = lookup_char(&primary.characters, &name);
            let s = lookup_char(&secondary.characters, &name);
            let b = lookup_char(&base.characters, &name);
            let merged = CharacterPins {
                pinned_channels: merge_ordered_ci(
                    &p.pinned_channels,
                    &s.pinned_channels,
                    &b.pinned_channels,
                ),
                pinned_private: merge_ordered_ci(
                    &p.pinned_private,
                    &s.pinned_private,
                    &b.pinned_private,
                ),
                favorite_eicons: merge_ordered_ci(
                    &p.favorite_eicons,
                    &s.favorite_eicons,
                    &b.favorite_eicons,
                ),
                channel_order: merge_ordered_ci(
                    &p.channel_order,
                    &s.channel_order,
                    &b.channel_order,
                ),
                private_order: merge_ordered_ci(
                    &p.private_order,
                    &s.private_order,
                    &b.private_order,
                ),
                channel_groups: merge_channel_groups(
                    &p.channel_groups,
                    &s.channel_groups,
                    &b.channel_groups,
                ),
                pm_groups: merge_channel_groups(&p.pm_groups, &s.pm_groups, &b.pm_groups),
                status_pins: merge_ordered_exact(&p.status_pins, &s.status_pins, &b.status_pins),
                status_history: merge_ordered_exact(
                    &p.status_history,
                    &s.status_history,
                    &b.status_history,
                ),
                ads: merge_ads(&p.ads, &s.ads, &b.ads),
                hidden_users: merge_ordered_ci(&p.hidden_users, &s.hidden_users, &b.hidden_users),
                highlight_words: merge_ordered_ci(
                    &p.highlight_words,
                    &s.highlight_words,
                    &b.highlight_words,
                ),
                highlight_users: merge_ordered_ci(
                    &p.highlight_users,
                    &s.highlight_users,
                    &b.highlight_users,
                ),
                channel_modes: merge_map_3way(
                    &p.channel_modes,
                    &s.channel_modes,
                    &b.channel_modes,
                ),
                conversation_settings: merge_conv_settings(
                    &p.conversation_settings,
                    &s.conversation_settings,
                    &b.conversation_settings,
                ),
                recent_eicons: merge_ordered_ci(
                    &p.recent_eicons,
                    &s.recent_eicons,
                    &b.recent_eicons,
                ),
                eicon_usage: merge_eicon_usage(&p.eicon_usage, &s.eicon_usage, &b.eicon_usage),
                drafts: merge_drafts(&p.drafts, &s.drafts, &b.drafts),
            };
            if !merged.is_empty() {
                characters.insert(name, merged);
            }
        }

        Self {
            pinned_characters,
            pinned_eicons,
            eicon_mosaics,
            eicon_categories,
            vanished_users,
            character_prefixes,
            highlight_words,
            highlight_users,
            disallowed_tags,
            custom_themes,
            saved_visualiser_characters,
            custom_dictionary,
            search_history,
            characters,
        }
    }

    /// Persist only the synced fields into `general_settings.json`, each affected
    /// `<character>/character_settings.json`, and `<character>/drafts.txt`,
    /// leaving all unrelated local settings untouched.
    /// Returns `Ok(true)` if any on-disk synced field changed.
    pub fn apply(&self, store: &SettingsStore, previous_local: &Self) -> io::Result<bool> {
        let mut changed = false;

        let general_path = store.data_dir().join("general_settings.json");
        check(&general_path, false)?;
        let mut general = store.load_general();
        let save_drafts = general.save_drafts;
        if general.pinned_characters != self.pinned_characters
            || general.pinned_eicons != self.pinned_eicons
            || general.eicon_mosaics != self.eicon_mosaics
            || general.eicon_categories != self.eicon_categories
            || general.vanished_users != self.vanished_users
            || general.character_prefixes != self.character_prefixes
            || general.highlight_words != self.highlight_words
            || general.highlight_users != self.highlight_users
            || general.disallowed_tags != self.disallowed_tags
            || general.custom_themes != self.custom_themes
            || general.saved_visualiser_characters != self.saved_visualiser_characters
            || general.custom_dictionary != self.custom_dictionary
            || general.search_history != self.search_history
        {
            let active_theme_name = general.custom_theme().map(|t| t.name.clone());
            general.pinned_characters = self.pinned_characters.clone();
            general.pinned_eicons = self.pinned_eicons.clone();
            general.eicon_mosaics = self.eicon_mosaics.clone();
            general.eicon_categories = self.eicon_categories.clone();
            general.vanished_users = self.vanished_users.clone();
            general.character_prefixes = self.character_prefixes.clone();
            general.highlight_words = self.highlight_words.clone();
            general.highlight_users = self.highlight_users.clone();
            general.disallowed_tags = self.disallowed_tags.clone();
            general.custom_themes = self.custom_themes.clone();
            if let Some(name) = active_theme_name {
                general.active_custom_theme = general
                    .custom_themes
                    .iter()
                    .position(|t| t.name.eq_ignore_ascii_case(&name));
            }
            general.saved_visualiser_characters = self.saved_visualiser_characters.clone();
            general.custom_dictionary = self.custom_dictionary.clone();
            general.search_history = self.search_history.clone();
            write_json_atomic(&general_path, &general)?;
            changed = true;
        }

        let mut all_chars: BTreeMap<String, String> = BTreeMap::new();
        for name in self
            .characters
            .keys()
            .chain(previous_local.characters.keys())
        {
            if valid(name) && name != "_" {
                all_chars
                    .entry(name.to_ascii_lowercase())
                    .or_insert_with(|| name.clone());
            }
        }

        for character in all_chars.into_values() {
            let char_dir = store.data_dir().join(&character);
            check(&char_dir, true)?;
            let char_file = char_dir.join("character_settings.json");
            check(&char_file, false)?;

            let desired = self.for_character(&character);
            let prev = previous_local.for_character(&character);
            let mut cs = store.load_character(&character);
            let desired_modes: HashMap<String, ChannelMode> =
                desired.channel_modes.clone().into_iter().collect();
            let desired_conv: HashMap<String, ConversationSettings> =
                desired.conversation_settings.clone().into_iter().collect();
            if cs.pinned_channels != desired.pinned_channels
                || cs.pinned_private != desired.pinned_private
                || cs.favorite_eicons != desired.favorite_eicons
                || cs.channel_order != desired.channel_order
                || cs.private_order != desired.private_order
                || cs.channel_groups != desired.channel_groups
                || cs.pm_groups != desired.pm_groups
                || cs.status_pins != desired.status_pins
                || cs.status_history != desired.status_history
                || cs.ads != desired.ads
                || cs.hidden_users != desired.hidden_users
                || cs.highlight_words != desired.highlight_words
                || cs.highlight_users != desired.highlight_users
                || cs.channel_modes != desired_modes
                || cs.conversation_settings != desired_conv
                || cs.recent_eicons != desired.recent_eicons
                || cs.eicon_usage != desired.eicon_usage
            {
                cs.pinned_channels = desired.pinned_channels;
                cs.pinned_private = desired.pinned_private;
                cs.favorite_eicons = desired.favorite_eicons;
                cs.channel_order = desired.channel_order;
                cs.private_order = desired.private_order;
                cs.channel_groups = desired.channel_groups;
                cs.pm_groups = desired.pm_groups;
                cs.status_pins = desired.status_pins;
                cs.status_history = desired.status_history;
                cs.ads = desired.ads;
                cs.hidden_users = desired.hidden_users;
                cs.highlight_words = desired.highlight_words;
                cs.highlight_users = desired.highlight_users;
                cs.channel_modes = desired_modes;
                cs.conversation_settings = desired_conv;
                cs.recent_eicons = desired.recent_eicons;
                cs.eicon_usage = desired.eicon_usage;
                write_json_atomic(&char_file, &cs)?;
                changed = true;
            }

            if save_drafts {
                let drafts_file = char_dir.join("drafts.txt");
                check(&drafts_file, false)?;
                if store.apply_synced_drafts(&character, &desired.drafts, &prev.drafts)? {
                    changed = true;
                }
            }
        }

        Ok(changed)
    }
}

fn write_json_atomic(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Invalid settings path"))?;
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut temp, value).map_err(io::Error::other)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

fn lookup_char(map: &BTreeMap<String, CharacterPins>, name: &str) -> CharacterPins {
    if let Some(v) = map.get(name) {
        return v.clone();
    }
    map.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}
