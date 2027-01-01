//! Syncable user data: pins, sidebar folders/ordering, status pins & ads,
//! vanished/hidden users, character prefixes, highlights, per-conversation
//! overrides, custom themes, saved Visualiser characters, custom dictionary,
//! eicon usage, saved searches, and unsent drafts.
mod apply;
mod baseline;
mod merge;
mod ordered;
#[cfg(test)]
mod safety_tests;
mod usage;
pub use apply::SyncUpdate;
pub use baseline::{MergedPins, SyncBaseline};
#[cfg(test)]
mod tests;

use super::sync_logs::{check, valid};
use crate::drafts::SyncDraft;
use crate::{
    safe_path_component, AdEntry, ChannelGroup, ConversationSettings, CustomTheme, EiconCategory,
    SavedAdCampaign, SavedSearch, SavedVisualiserCharacter, SettingsStore,
};
use fchat_protocol::ChannelMode;
use merge::*;
use ordered::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;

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
    pub ad_campaigns: Vec<SavedAdCampaign>,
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
    /// Counters already included in eicon_usage, by sync device and folded eicon name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub eicon_usage_sources: BTreeMap<String, BTreeMap<String, u64>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub drafts: BTreeMap<String, SyncDraft>,
}

impl CharacterPins {
    fn merge_settings(p: &Self, s: &Self, b: &Self) -> Self {
        let (eicon_usage, eicon_usage_sources) = usage::merge(p, s, b);
        Self {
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
            channel_order: merge_ordered_ci(&p.channel_order, &s.channel_order, &b.channel_order),
            private_order: merge_ordered_ci(&p.private_order, &s.private_order, &b.private_order),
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
            ad_campaigns: merge_ad_campaigns(&p.ad_campaigns, &s.ad_campaigns, &b.ad_campaigns),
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
            channel_modes: merge_map_3way(&p.channel_modes, &s.channel_modes, &b.channel_modes),
            conversation_settings: merge_conv_settings(
                &p.conversation_settings,
                &s.conversation_settings,
                &b.conversation_settings,
            ),
            recent_eicons: merge_ordered_ci(&p.recent_eicons, &s.recent_eicons, &b.recent_eicons),
            eicon_usage,
            eicon_usage_sources,
            drafts: BTreeMap::new(),
        }
    }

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
            && self.ad_campaigns.is_empty()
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
    /// True when the sender supports syncing saved ad campaign presets.
    /// Legacy peers omit this field, allowing capable peers to preserve local presets.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub supports_ad_campaigns: bool,
    /// Keyed by safe character folder name (`<data_dir>/<character>/character_settings.json`).
    pub characters: BTreeMap<String, CharacterPins>,
}

impl PinsSnapshot {
    /// Look up merged data for a character name (matching safe path component case-insensitively).
    pub fn for_character(&self, character: &str) -> CharacterPins {
        let safe = safe_path_component(character);
        lookup_char(&self.characters, &safe)
            .cloned()
            .unwrap_or_default()
    }

    /// Return the local result of a single merge. Network sync also needs the
    /// agreed baseline and conflict count returned by SyncBaseline::merge.
    pub fn merge(local: &Self, remote: &Self, base: Option<&Self>) -> Self {
        let baseline = base
            .map(|snapshot| SyncBaseline::from(snapshot.clone()))
            .unwrap_or_default();
        baseline.merge(local, remote, true).desired
    }

    pub fn read(store: &SettingsStore) -> io::Result<Self> {
        Self::read_for_sync(store, store.try_load_general()?.save_drafts)
    }

    /// Corruption must never look like deletion. Read drafts only after negotiation.
    pub fn read_for_sync(store: &SettingsStore, drafts_enabled: bool) -> io::Result<Self> {
        check(&store.data_dir().join("general_settings.json"), false)?;
        let general = store.try_load_general()?;
        if drafts_enabled && !general.save_drafts {
            return Err(io::Error::other("Draft saving disabled during sync"));
        }
        let mut characters = BTreeMap::new();
        let entries = match fs::read_dir(store.data_dir()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut snap = Self::from_general(general, characters);
                snap.supports_ad_campaigns = true;
                return Ok(snap);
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
            check(&entry.path().join("character_settings.json"), false)?;
            let cs = store.try_load_character(&character)?;
            let drafts = if drafts_enabled {
                check(&entry.path().join("drafts.txt"), false)?;
                store.load_drafts_for_sync(&character)?.to_sync_map()
            } else {
                BTreeMap::new()
            };
            let pins = Self::from_character(cs, drafts);
            if !pins.is_empty() {
                if lookup_char(&characters, &character).is_some() {
                    return Err(io::Error::other(
                        "Duplicate character settings differing only in case",
                    ));
                }
                characters.insert(character, pins);
            }
        }
        let mut snap = Self::from_general(general, characters);
        snap.supports_ad_campaigns = true;
        Ok(snap)
    }

    fn from_character(
        cs: crate::CharacterSettings,
        drafts: BTreeMap<String, SyncDraft>,
    ) -> CharacterPins {
        let default_cs = ConversationSettings::default();
        let conversation_settings: BTreeMap<String, ConversationSettings> = cs
            .conversation_settings
            .into_iter()
            .filter(|(_, v)| *v != default_cs)
            .collect();
        CharacterPins {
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
            ad_campaigns: cs.ad_campaigns,
            hidden_users: cs.hidden_users,
            highlight_words: cs.highlight_words,
            highlight_users: cs.highlight_users,
            channel_modes: cs.channel_modes.into_iter().collect(),
            conversation_settings,
            recent_eicons: cs.recent_eicons,
            eicon_usage: cs.eicon_usage,
            eicon_usage_sources: cs.eicon_usage_sources,
            drafts,
        }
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
            supports_ad_campaigns: false,
            characters,
        }
    }

    // Both devices use client-first order for settings. Draft conflicts are resolved
    // separately because each device must keep its own unsent input.
    fn merge_settings(primary: &Self, secondary: &Self, base: &Self) -> Self {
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
            let empty = CharacterPins::default();
            let merged = CharacterPins::merge_settings(
                lookup_char(&primary.characters, &name).unwrap_or(&empty),
                lookup_char(&secondary.characters, &name).unwrap_or(&empty),
                lookup_char(&base.characters, &name).unwrap_or(&empty),
            );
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
            supports_ad_campaigns: false,
            characters,
        }
    }
}

fn lookup_char<'a>(
    map: &'a BTreeMap<String, CharacterPins>,
    name: &str,
) -> Option<&'a CharacterPins> {
    map.get(name).or_else(|| {
        map.iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    })
}
