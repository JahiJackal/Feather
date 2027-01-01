//! Compare against the snapshot sampled before network I/O. Only the short
//! local read/modify/write step serializes with normal saves.
use super::{check, lookup_char, valid, CharacterPins, PinsSnapshot};
use crate::settings::persistence::{write_json_atomic, SETTINGS_WRITES};
use crate::{CharacterSettings, GeneralSettings, SettingsStore};
use std::{collections::BTreeMap, io};

pub struct SyncUpdate {
    pub before: PinsSnapshot,
    pub after: PinsSnapshot,
}

impl PinsSnapshot {
    pub fn apply(&self, store: &SettingsStore, previous: &Self) -> io::Result<bool> {
        if self == previous {
            return Ok(false);
        }

        let _guard = SETTINGS_WRITES.lock().unwrap();
        let path = store.data_dir().join("general_settings.json");
        check(&path, false)?;
        let mut general = store.try_load_general()?;
        let mut changed = false;
        let mut names = BTreeMap::new();
        // Preserve the spelling of an existing directory on case-sensitive filesystems.
        for name in previous.characters.keys().chain(self.characters.keys()) {
            if valid(name) && name != "_" {
                names.entry(name.to_ascii_lowercase()).or_insert(name);
            }
        }

        // Check all affected inputs before publishing any changes. When a user
        // edits a synced field during the transfer, retry from fresh snapshots.
        let mut writes = Vec::new();
        let mut draft_writes = Vec::new();
        for name in names.into_values() {
            let mut before = previous.for_character(name);
            let mut after = self.for_character(name);
            if after == before {
                continue;
            }
            let dir = crate::character_dir(store.data_dir(), name);
            check(&dir, true)?;
            if before.drafts != after.drafts {
                if !general.save_drafts {
                    return Err(changed_locally());
                }
                check(&dir.join("drafts.txt"), false)?;
                draft_writes.push((
                    name,
                    std::mem::take(&mut before.drafts),
                    std::mem::take(&mut after.drafts),
                ));
            } else {
                before.drafts.clear();
                after.drafts.clear();
            }
            if before != after {
                let file = dir.join("character_settings.json");
                check(&file, false)?;
                let mut cs = store.try_load_character(name)?;
                if Self::from_character(cs.clone(), BTreeMap::new()) != before {
                    return Err(changed_locally());
                }
                after.assign(&mut cs);
                writes.push((file, cs));
            }
        }

        let current = Self::from_general(general.clone(), BTreeMap::new());
        let old = previous.general_only();
        let desired = self.general_only();
        if old != desired && old != current {
            return Err(changed_locally());
        }
        for (name, before, after) in draft_writes {
            changed |= store.apply_synced_drafts(name, &after, &before)?;
        }
        for (file, cs) in writes {
            write_json_atomic(&file, &cs)?;
            changed = true;
        }
        if old != desired {
            desired.assign(&mut general);
            write_json_atomic(&path, &general)?;
            changed = true;
        }
        Ok(changed)
    }

    fn general_only(&self) -> Self {
        let mut general = GeneralSettings::default();
        self.assign(&mut general);
        Self::from_general(general, BTreeMap::new())
    }

    fn assign(&self, general: &mut GeneralSettings) {
        let active = general.custom_theme().map(|t| t.name.clone());
        general
            .pinned_characters
            .clone_from(&self.pinned_characters);
        general.pinned_eicons.clone_from(&self.pinned_eicons);
        general.eicon_mosaics.clone_from(&self.eicon_mosaics);
        general.eicon_categories.clone_from(&self.eicon_categories);
        general.vanished_users.clone_from(&self.vanished_users);
        general
            .character_prefixes
            .clone_from(&self.character_prefixes);
        general.highlight_words.clone_from(&self.highlight_words);
        general.highlight_users.clone_from(&self.highlight_users);
        general.disallowed_tags.clone_from(&self.disallowed_tags);
        general.custom_themes.clone_from(&self.custom_themes);
        if let Some(name) = active {
            general.active_custom_theme = general
                .custom_themes
                .iter()
                .position(|t| t.name.eq_ignore_ascii_case(&name));
        }
        general
            .saved_visualiser_characters
            .clone_from(&self.saved_visualiser_characters);
        general
            .custom_dictionary
            .clone_from(&self.custom_dictionary);
        general.search_history.clone_from(&self.search_history);
    }
}

fn changed_locally() -> io::Error {
    io::Error::new(
        io::ErrorKind::WouldBlock,
        "Local settings changed during sync. Retrying with fresh data.",
    )
}

impl CharacterPins {
    fn assign(self, cs: &mut CharacterSettings) {
        cs.pinned_channels = self.pinned_channels;
        cs.pinned_private = self.pinned_private;
        cs.favorite_eicons = self.favorite_eicons;
        cs.channel_order = self.channel_order;
        cs.private_order = self.private_order;
        cs.channel_groups = self.channel_groups;
        cs.pm_groups = self.pm_groups;
        cs.status_pins = self.status_pins;
        cs.status_history = self.status_history;
        cs.ads = self.ads;
        cs.ad_campaigns = self.ad_campaigns;
        cs.hidden_users = self.hidden_users;
        cs.highlight_words = self.highlight_words;
        cs.highlight_users = self.highlight_users;
        cs.channel_modes = self.channel_modes.into_iter().collect();
        cs.conversation_settings = self.conversation_settings.into_iter().collect();
        cs.recent_eicons = self.recent_eicons;
        cs.eicon_usage = self.eicon_usage;
        cs.eicon_usage_sources = self.eicon_usage_sources;
    }
}

impl SyncUpdate {
    /// Replay the same changes on the UI thread, including any edits made
    /// after the worker wrote the settings but before this frame.
    pub fn apply_general(&self, general: &mut GeneralSettings) {
        let old = self.before.general_only();
        let desired = self.after.general_only();
        if old == desired {
            return;
        }
        let current = PinsSnapshot::from_general(general.clone(), BTreeMap::new());
        if current == old {
            desired.assign(general);
        } else if current != desired {
            PinsSnapshot::merge_settings(&current, &desired, &old).assign(general);
        }
    }

    pub fn apply_character(&self, name: &str, cs: &mut CharacterSettings) -> bool {
        let mut before = self.before.for_character(name);
        let mut after = self.after.for_character(name);
        before.drafts.clear();
        after.drafts.clear();
        if before == after {
            return false;
        }
        let live = PinsSnapshot::from_character(cs.clone(), BTreeMap::new());
        if live == after {
            return false;
        }
        if live == before {
            after.assign(cs);
        } else {
            CharacterPins::merge_settings(&live, &after, &before).assign(cs);
        }
        true
    }

    pub fn drafts_changed(&self, name: &str) -> bool {
        let empty = CharacterPins::default();
        let safe = crate::safe_path_component(name);
        let a = lookup_char(&self.before.characters, &safe).unwrap_or(&empty);
        let b = lookup_char(&self.after.characters, &safe).unwrap_or(&empty);
        a.drafts != b.drafts
    }
}
