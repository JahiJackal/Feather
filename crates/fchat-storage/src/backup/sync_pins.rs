//! Syncable pin state: pinned characters, pinned eicons/mosaics/categories,
//! and per-character pinned conversations and favorite eicons.
use super::sync_logs::{check, valid};
use crate::{safe_path_component, EiconCategory, SettingsStore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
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
}

impl CharacterPins {
    pub fn is_empty(&self) -> bool {
        self.pinned_channels.is_empty()
            && self.pinned_private.is_empty()
            && self.favorite_eicons.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinsSnapshot {
    pub pinned_characters: Vec<String>,
    pub pinned_eicons: Vec<String>,
    pub eicon_mosaics: Vec<String>,
    pub eicon_categories: Vec<EiconCategory>,
    /// Keyed by safe character folder name (`<data_dir>/<character>/character_settings.json`).
    pub characters: BTreeMap<String, CharacterPins>,
}

impl PinsSnapshot {
    /// Deterministic SHA-256 fingerprint of this snapshot for verifying shared baselines.
    pub fn hash(&self) -> [u8; 32] {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        Sha256::digest(&bytes).into()
    }

    /// Look up merged pins for a character name (matching safe path component case-insensitively).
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

    /// Read current pin state from `general_settings.json` and all valid character folders.
    pub fn read(store: &SettingsStore) -> io::Result<Self> {
        let general = store.load_general();
        let mut characters = BTreeMap::new();
        let entries = match fs::read_dir(store.data_dir()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    pinned_characters: general.pinned_characters,
                    pinned_eicons: general.pinned_eicons,
                    eicon_mosaics: general.eicon_mosaics,
                    eicon_categories: general.eicon_categories,
                    characters,
                });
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
            match file.symlink_metadata() {
                Ok(m) if m.is_file() => {}
                Ok(_) => continue,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            }
            let cs = store.load_character(&character);
            let pins = CharacterPins {
                pinned_channels: cs.pinned_channels,
                pinned_private: cs.pinned_private,
                favorite_eicons: cs.favorite_eicons,
            };
            if !pins.is_empty() {
                characters.insert(character, pins);
            }
        }
        Ok(Self {
            pinned_characters: general.pinned_characters,
            pinned_eicons: general.pinned_eicons,
            eicon_mosaics: general.eicon_mosaics,
            eicon_categories: general.eicon_categories,
            characters,
        })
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
            characters,
        }
    }

    /// Persist only the synced pin fields into `general_settings.json` and each
    /// affected `<character>/character_settings.json`, leaving all other settings untouched.
    /// Returns `Ok(true)` if any on-disk pin field changed.
    pub fn apply(&self, store: &SettingsStore, previous_local: &Self) -> io::Result<bool> {
        let mut changed = false;

        let general_path = store.data_dir().join("general_settings.json");
        check(&general_path, false)?;
        let mut general = store.load_general();
        if general.pinned_characters != self.pinned_characters
            || general.pinned_eicons != self.pinned_eicons
            || general.eicon_mosaics != self.eicon_mosaics
            || general.eicon_categories != self.eicon_categories
        {
            general.pinned_characters = self.pinned_characters.clone();
            general.pinned_eicons = self.pinned_eicons.clone();
            general.eicon_mosaics = self.eicon_mosaics.clone();
            general.eicon_categories = self.eicon_categories.clone();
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
            let mut cs = store.load_character(&character);
            if cs.pinned_channels != desired.pinned_channels
                || cs.pinned_private != desired.pinned_private
                || cs.favorite_eicons != desired.favorite_eicons
            {
                cs.pinned_channels = desired.pinned_channels;
                cs.pinned_private = desired.pinned_private;
                cs.favorite_eicons = desired.favorite_eicons;
                write_json_atomic(&char_file, &cs)?;
                changed = true;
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

fn dedup_ci(items: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if seen.insert(item.to_ascii_lowercase()) {
            out.push(item.clone());
        }
    }
    out
}

fn merge_ordered_ci(primary: &[String], secondary: &[String], base: &[String]) -> Vec<String> {
    if primary == secondary {
        return dedup_ci(primary);
    }
    if primary == base {
        return dedup_ci(secondary);
    }
    if secondary == base {
        return dedup_ci(primary);
    }
    let primary_keys: HashSet<String> = primary.iter().map(|s| s.to_ascii_lowercase()).collect();
    let secondary_keys: HashSet<String> =
        secondary.iter().map(|s| s.to_ascii_lowercase()).collect();
    let base_keys: HashSet<String> = base.iter().map(|s| s.to_ascii_lowercase()).collect();

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for item in primary {
        let key = item.to_ascii_lowercase();
        let survived = secondary_keys.contains(&key) || !base_keys.contains(&key);
        if survived && seen.insert(key) {
            out.push(item.clone());
        }
    }
    for item in secondary {
        let key = item.to_ascii_lowercase();
        let added = !primary_keys.contains(&key) && !base_keys.contains(&key);
        if added && seen.insert(key) {
            out.push(item.clone());
        }
    }
    out
}

fn merge_set_ci(
    primary: &BTreeSet<String>,
    secondary: &BTreeSet<String>,
    base: Option<&BTreeSet<String>>,
) -> BTreeSet<String> {
    let p_vec: Vec<String> = primary.iter().cloned().collect();
    let s_vec: Vec<String> = secondary.iter().cloned().collect();
    let b_vec: Vec<String> = base
        .map(|b| b.iter().cloned().collect())
        .unwrap_or_default();
    merge_ordered_ci(&p_vec, &s_vec, &b_vec)
        .into_iter()
        .collect()
}

fn merge_categories(
    primary: &[EiconCategory],
    secondary: &[EiconCategory],
    base: &[EiconCategory],
    merged_mosaics: &[String],
) -> Vec<EiconCategory> {
    let mut result = if primary == secondary {
        primary.to_vec()
    } else if primary == base {
        secondary.to_vec()
    } else if secondary == base {
        primary.to_vec()
    } else {
        let p_names: Vec<String> = primary.iter().map(|c| c.name.clone()).collect();
        let s_names: Vec<String> = secondary.iter().map(|c| c.name.clone()).collect();
        let b_names: Vec<String> = base.iter().map(|c| c.name.clone()).collect();
        let merged_names = merge_ordered_ci(&p_names, &s_names, &b_names);

        let p_map: HashMap<String, &EiconCategory> = primary
            .iter()
            .map(|c| (c.name.to_ascii_lowercase(), c))
            .collect();
        let s_map: HashMap<String, &EiconCategory> = secondary
            .iter()
            .map(|c| (c.name.to_ascii_lowercase(), c))
            .collect();
        let b_map: HashMap<String, &EiconCategory> = base
            .iter()
            .map(|c| (c.name.to_ascii_lowercase(), c))
            .collect();

        merged_names
            .into_iter()
            .filter_map(|name| {
                let key = name.to_ascii_lowercase();
                match (p_map.get(&key), s_map.get(&key)) {
                    (Some(p), Some(s)) => {
                        let b = b_map.get(&key).copied();
                        Some(EiconCategory {
                            name: p.name.clone(),
                            eicons: merge_ordered_ci(
                                &p.eicons,
                                &s.eicons,
                                b.map_or(&[], |c| c.eicons.as_slice()),
                            ),
                            mosaics: merge_set_ci(
                                &p.mosaics,
                                &s.mosaics,
                                b.map(|c| &c.mosaics),
                            ),
                        })
                    }
                    (Some(p), None) => Some((*p).clone()),
                    (None, Some(s)) => Some((*s).clone()),
                    (None, None) => None,
                }
            })
            .collect()
    };

    // Keep category mosaic memberships aligned with the merged saved mosaic list.
    let canonical_mosaics: HashMap<String, &str> = merged_mosaics
        .iter()
        .map(|m| (m.to_ascii_lowercase(), m.as_str()))
        .collect();
    for cat in &mut result {
        cat.mosaics = cat
            .mosaics
            .iter()
            .filter_map(|m| canonical_mosaics.get(&m.to_ascii_lowercase()).copied())
            .map(str::to_owned)
            .collect();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterSettings, GeneralSettings};

    #[test]
    fn first_sync_unions_all_pins_without_losing_data() {
        let mut left = PinsSnapshot {
            pinned_characters: vec!["Alice".into()],
            pinned_eicons: vec!["wave".into()],
            eicon_mosaics: vec!["[eicon]a[/eicon][eicon]b[/eicon]".into()],
            eicon_categories: vec![EiconCategory {
                name: "Favorites".into(),
                eicons: vec!["wave".into()],
                mosaics: ["[eicon]a[/eicon][eicon]b[/eicon]".into()].into(),
            }],
            characters: BTreeMap::new(),
        };
        left.characters.insert(
            "Alice".into(),
            CharacterPins {
                pinned_channels: vec!["Frontpage".into()],
                pinned_private: vec!["Bob".into()],
                favorite_eicons: vec!["cat".into()],
            },
        );

        let mut right = PinsSnapshot {
            pinned_characters: vec!["Bob".into()],
            pinned_eicons: vec!["WAVE".into(), "heart".into()],
            eicon_mosaics: vec!["[eicon]c[/eicon][eicon]d[/eicon]".into()],
            eicon_categories: vec![EiconCategory {
                name: "favorites".into(),
                eicons: vec!["heart".into()],
                mosaics: ["[eicon]c[/eicon][eicon]d[/eicon]".into()].into(),
            }],
            characters: BTreeMap::new(),
        };
        right.characters.insert(
            "Alice".into(),
            CharacterPins {
                pinned_channels: vec!["Lounge".into()],
                pinned_private: vec!["Carol".into()],
                favorite_eicons: vec!["dog".into()],
            },
        );

        let merged = PinsSnapshot::merge(&left, &right, None);
        assert_eq!(merged.pinned_characters, ["Alice", "Bob"]);
        assert_eq!(merged.pinned_eicons, ["wave", "heart"]);
        assert_eq!(
            merged.eicon_mosaics,
            [
                "[eicon]a[/eicon][eicon]b[/eicon]",
                "[eicon]c[/eicon][eicon]d[/eicon]",
            ]
        );
        assert_eq!(merged.eicon_categories.len(), 1);
        assert_eq!(merged.eicon_categories[0].eicons, ["wave", "heart"]);
        assert_eq!(merged.eicon_categories[0].mosaics.len(), 2);

        let alice = merged.for_character("Alice");
        assert_eq!(alice.pinned_channels, ["Frontpage", "Lounge"]);
        assert_eq!(alice.pinned_private, ["Bob", "Carol"]);
        assert_eq!(alice.favorite_eicons, ["cat", "dog"]);
    }

    #[test]
    fn three_way_merge_propagates_deletions_and_reorders() {
        let m1 = "[eicon]a[/eicon][eicon]b[/eicon]".to_string();
        let m2 = "[eicon]c[/eicon][eicon]d[/eicon]".to_string();
        let base = PinsSnapshot {
            pinned_characters: vec!["Alice".into(), "Bob".into()],
            pinned_eicons: vec!["one".into(), "two".into()],
            eicon_mosaics: vec![m1.clone(), m2.clone()],
            eicon_categories: vec![
                EiconCategory {
                    name: "Keep".into(),
                    eicons: vec!["one".into(), "two".into()],
                    mosaics: [m1.clone(), m2.clone()].into(),
                },
                EiconCategory {
                    name: "Drop".into(),
                    eicons: vec!["x".into()],
                    mosaics: BTreeSet::new(),
                },
            ],
            characters: [(
                "Alice".into(),
                CharacterPins {
                    pinned_channels: vec!["RoomA".into(), "RoomB".into()],
                    pinned_private: vec!["Bob".into()],
                    favorite_eicons: vec!["fav1".into()],
                },
            )]
            .into(),
        };

        // Left removes Bob, m2, Drop category, RoomB, and fav1.
        let left = PinsSnapshot {
            pinned_characters: vec!["Alice".into()],
            pinned_eicons: vec!["two".into(), "one".into()], // reordered
            eicon_mosaics: vec![m1.clone()],
            eicon_categories: vec![EiconCategory {
                name: "Keep".into(),
                eicons: vec!["one".into()],
                mosaics: [m1.clone()].into(),
            }],
            characters: [(
                "Alice".into(),
                CharacterPins {
                    pinned_channels: vec!["RoomA".into()],
                    pinned_private: vec!["Bob".into()],
                    favorite_eicons: vec![],
                },
            )]
            .into(),
        };

        // Right adds Carol, three, and RoomC while still holding deleted items.
        let mut right = base.clone();
        right.pinned_characters.push("Carol".into());
        right.characters.get_mut("Alice").unwrap().pinned_channels.push("RoomC".into());

        let merged = PinsSnapshot::merge(&left, &right, Some(&base));
        assert_eq!(merged.pinned_characters, ["Alice", "Carol"]);
        // Only left changed pinned_eicons (reordered), so reorder is preserved.
        assert_eq!(merged.pinned_eicons, ["two", "one"]);
        // Deleting m2 also prunes it from Keep.mosaics.
        assert_eq!(merged.eicon_mosaics, [m1.clone()]);
        assert_eq!(merged.eicon_categories.len(), 1);
        assert_eq!(merged.eicon_categories[0].name, "Keep");
        assert_eq!(merged.eicon_categories[0].eicons, ["one"]);
        assert_eq!(merged.eicon_categories[0].mosaics, [m1].into());

        let alice = merged.for_character("Alice");
        assert_eq!(alice.pinned_channels, ["RoomA", "RoomC"]);
        assert_eq!(alice.pinned_private, ["Bob"]);
        assert!(alice.favorite_eicons.is_empty());
    }

    #[test]
    fn apply_patches_only_pin_fields_and_preserves_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());

        let mut general = GeneralSettings::default();
        general.font_size = 19.0;
        general.pinned_characters = vec!["OldChar".into()];
        store.save_general(&general).unwrap();

        let mut cs = CharacterSettings::default();
        cs.highlight_words = vec!["secret".into()];
        cs.pinned_private = vec!["OldFriend".into()];
        store.save_character("Alice", &cs);

        let before = PinsSnapshot::read(&store).unwrap();
        let mut updated = PinsSnapshot {
            pinned_characters: vec!["NewChar".into()],
            pinned_eicons: vec!["sparkle".into()],
            ..Default::default()
        };
        updated.characters.insert(
            "Bob".into(),
            CharacterPins {
                pinned_channels: vec!["Frontpage".into()],
                ..Default::default()
            },
        );

        assert!(updated.apply(&store, &before).unwrap());
        assert!(!updated.apply(&store, &updated).unwrap());

        let saved_general = store.load_general();
        assert_eq!(saved_general.font_size, 19.0);
        assert_eq!(saved_general.pinned_characters, ["NewChar"]);
        assert_eq!(saved_general.pinned_eicons, ["sparkle"]);

        let saved_alice = store.load_character("Alice");
        assert_eq!(saved_alice.highlight_words, ["secret"]);
        assert!(saved_alice.pinned_private.is_empty());

        let saved_bob = store.load_character("Bob");
        assert_eq!(saved_bob.pinned_channels, ["Frontpage"]);
    }
}
