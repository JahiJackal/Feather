//! One Horizon-compatible drafts.txt per character in Feather's settings folder.
//! Drafts stay independent of chat logging, including when a custom log root is shared.
use crate::{safe_path_component, SettingsStore};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, io, path::PathBuf};

#[derive(Default, Clone, Serialize, Deserialize)]
struct Record {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    channel: String,
    message: String,
    // Horizon has one input. It ignores the separate Feather ad buffer.
    #[serde(
        default,
        rename = "featherAd",
        skip_serializing_if = "String::is_empty"
    )]
    ad: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncDraft {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub message: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ad: String,
}

impl SyncDraft {
    pub fn is_empty(&self) -> bool {
        self.message.is_empty() && self.ad.is_empty()
    }
}

#[derive(Default)]
struct ChangedInputs {
    message: bool,
    ad: bool,
}

#[derive(Default)]
pub struct Drafts {
    current: BTreeMap<String, Record>,
    legacy: BTreeMap<String, Record>,
    changed: BTreeMap<String, ChangedInputs>,
    claimed: BTreeSet<String>,
}

impl Drafts {
    pub fn is_empty(&self) -> bool {
        self.current.is_empty() && self.legacy.is_empty()
    }

    pub fn to_sync_map(&self) -> BTreeMap<String, SyncDraft> {
        self.current
            .iter()
            .filter_map(|(k, r)| {
                let d = SyncDraft {
                    message: r.message.clone(),
                    ad: r.ad.clone(),
                };
                (!d.is_empty()).then(|| (k.clone(), d))
            })
            .collect()
    }

    pub fn input(&self, key: &str) -> (&str, &str) {
        self.current
            .get(key)
            .map_or(("", ""), |r| (&r.message, &r.ad))
    }

    fn decode(bytes: &[u8], strict: bool) -> io::Result<Self> {
        let input: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)?;
        let mut result = Self::default();
        let mut invalid = false;
        for value in input.into_values() {
            let Ok(mut record) = serde_json::from_value::<Record>(value) else {
                invalid = true;
                continue;
            };
            if record.message.is_empty() && record.ad.is_empty() {
                continue;
            }
            if !record.key.is_empty() {
                record.key = record.key.to_lowercase();
                result.current.insert(record.key.clone(), record);
            } else if !record.channel.is_empty() {
                result.legacy.insert(record.channel.to_lowercase(), record);
            } else {
                invalid = true;
            }
        }
        if invalid && (strict || result.is_empty()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid draft records",
            ));
        }
        Ok(result)
    }

    pub(crate) fn encode(&self) -> io::Result<Vec<u8>> {
        if self.legacy.is_empty() {
            return Ok(serde_json::to_vec(&self.current)?);
        }
        // Horizon resolves each record by its inner key or channel. A legacy
        // room title and a current PM can share a name until the room opens.
        let mut entries: BTreeMap<_, _> =
            self.current.iter().map(|(k, v)| (k.clone(), v)).collect();
        for (alias, record) in &self.legacy {
            let mut label = alias.clone();
            while entries.contains_key(&label) {
                label.insert(0, ':');
            }
            entries.insert(label, record);
        }
        Ok(serde_json::to_vec(&entries)?)
    }

    /// Old Horizon drafts have only a display name. Resolve those once, when
    /// a chat knows both its display name and its stable PM/channel key.
    pub fn restore(&mut self, key: &str, name: &str, chat: &mut String, ad: &mut String) {
        if !self.legacy.is_empty() {
            let alias = name.to_lowercase();
            if let Some(mut record) = self.legacy.remove(&alias) {
                self.claimed.insert(alias);
                if !self.current.contains_key(key) {
                    record.key = key.to_owned();
                    record.channel.clear();
                    self.current.insert(key.to_owned(), record);
                    self.changed.insert(
                        key.to_owned(),
                        ChangedInputs {
                            message: true,
                            ad: true,
                        },
                    );
                }
            }
        }
        if let Some(record) = self.current.get(key) {
            if chat.is_empty() {
                chat.clone_from(&record.message);
            }
            if ad.is_empty() {
                ad.clone_from(&record.ad);
            }
        }
    }

    /// Called on a timer. No allocations for unchanged or empty inputs.
    pub fn update(&mut self, key: &str, chat: &str, ad: &str) {
        let (old_chat, old_ad) = self.input(key);
        let chat_changed = old_chat != chat;
        let ad_changed = old_ad != ad;
        if !chat_changed && !ad_changed {
            return;
        }
        let edited = self.changed.entry(key.into()).or_default();
        edited.message |= chat_changed;
        edited.ad |= ad_changed;
        if chat.is_empty() && ad.is_empty() {
            self.current.remove(key);
        } else {
            self.current.insert(
                key.into(),
                Record {
                    key: key.into(),
                    message: chat.into(),
                    ad: ad.into(),
                    ..Default::default()
                },
            );
        }
    }

    fn merge_missing(&mut self, other: Self) -> usize {
        let mut added = 0;
        for (key, record) in other.current {
            let local = self.current.entry(key.clone()).or_insert_with(|| Record {
                key,
                ..Default::default()
            });
            if local.message.is_empty() && !record.message.is_empty() {
                local.message = record.message;
                added += 1;
            }
            if local.ad.is_empty() && !record.ad.is_empty() {
                local.ad = record.ad;
                added += 1;
            }
        }
        for (alias, record) in other.legacy {
            if let std::collections::btree_map::Entry::Vacant(entry) = self.legacy.entry(alias) {
                entry.insert(record);
                added += 1;
            }
        }
        added
    }
}

impl SettingsStore {
    pub(crate) fn draft_path(&self, character: &str) -> io::Result<PathBuf> {
        let name = safe_path_component(character);
        if matches!(name.as_str(), "" | "." | "..") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid draft character",
            ));
        }
        Ok(crate::character_dir(self.data_dir(), &name).join("drafts.txt"))
    }

    pub fn load_drafts(&self, character: &str) -> io::Result<Drafts> {
        self.read_drafts(character, false)
    }

    pub(crate) fn load_drafts_for_sync(&self, character: &str) -> io::Result<Drafts> {
        self.read_drafts(character, true)
    }

    fn read_drafts(&self, character: &str, strict: bool) -> io::Result<Drafts> {
        match fs::read(self.draft_path(character)?) {
            Ok(bytes) => Drafts::decode(&bytes, strict),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Drafts::default()),
            Err(err) => Err(err),
        }
    }

    // Hold the same short lock for a ZIP restore, local migration and a live
    // session. Update just the changed chats so unopened drafts survive.
    fn edit_drafts(
        &self,
        character: &str,
        edit: impl FnOnce(&mut Drafts) -> io::Result<usize>,
    ) -> io::Result<usize> {
        let path = self.draft_path(character)?;
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("drafts.lock"))?;
        lock.lock()?;
        let mut drafts = self.load_drafts_for_sync(character)?;
        let count = edit(&mut drafts)?;
        if count == 0 {
            return Ok(0);
        }
        if drafts.is_empty() {
            if path.try_exists()? {
                fs::remove_file(path)?;
            }
        } else {
            use io::Write;
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            file.write_all(&drafts.encode()?)?;
            file.persist(path)?;
        }
        Ok(count)
    }

    pub fn save_drafts(&self, character: &str, drafts: &mut Drafts) -> io::Result<()> {
        if drafts.changed.is_empty() && drafts.claimed.is_empty() {
            return Ok(());
        }
        self.edit_drafts(character, |disk| {
            for alias in &drafts.claimed {
                disk.legacy.remove(alias);
            }
            // An autosave can run between a remote disk update and the
            // next UI frame. Never write a stale sibling buffer back to disk.
            for (key, edited) in &drafts.changed {
                let (message, ad) = drafts.input(key);
                let record = disk.current.entry(key.clone()).or_insert_with(|| Record {
                    key: key.clone(),
                    ..Default::default()
                });
                if edited.message {
                    message.clone_into(&mut record.message);
                }
                if edited.ad {
                    ad.clone_into(&mut record.ad);
                }
                if record.message.is_empty() && record.ad.is_empty() {
                    disk.current.remove(key);
                }
            }
            Ok(1)
        })?;
        drafts.changed.clear();
        drafts.claimed.clear();
        Ok(())
    }

    pub fn import_drafts(&self, character: &str, bytes: &[u8]) -> io::Result<usize> {
        let incoming = Drafts::decode(bytes, false)?;
        self.edit_drafts(character, |disk| Ok(disk.merge_missing(incoming)))
    }

    pub fn import_pending_drafts(
        &self,
        character: &str,
        old: &std::collections::HashMap<String, String>,
    ) -> io::Result<usize> {
        if old.is_empty() {
            return Ok(0);
        }
        let mut incoming = Drafts::default();
        for (key, text) in old {
            incoming.update(&key.to_lowercase(), text, "");
        }
        self.edit_drafts(character, |disk| Ok(disk.merge_missing(incoming)))
    }

    /// Apply merged drafts under the character's draft lock, touching only keys
    /// that changed relative to `previous_local` so concurrent local typing on
    /// other conversations is preserved.
    pub fn apply_synced_drafts(
        &self,
        character: &str,
        desired: &BTreeMap<String, SyncDraft>,
        previous_local: &BTreeMap<String, SyncDraft>,
    ) -> io::Result<bool> {
        if desired == previous_local {
            return Ok(false);
        }
        let count = self.edit_drafts(character, |disk| {
            let current = disk.to_sync_map();
            for key in desired
                .keys()
                .chain(previous_local.keys())
                .collect::<BTreeSet<_>>()
            {
                if desired.get(key) == previous_local.get(key) {
                    continue;
                }
                if current.get(key) != previous_local.get(key) {
                    return Err(io::Error::new(
                        io::ErrorKind::WouldBlock,
                        "Draft changed during sync. Retrying with fresh data.",
                    ));
                }
                let (chat, ad) = desired
                    .get(key)
                    .map_or(("", ""), |d| (d.message.as_str(), d.ad.as_str()));
                disk.update(key, chat, ad);
            }
            Ok(disk.changed.len())
        })?;
        Ok(count > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizon_import_keeps_local_work_and_resolves_legacy_names_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());
        let mut drafts = Drafts::default();
        drafts.update("alice", "local", "");
        store.save_drafts("Owner", &mut drafts).unwrap();
        let imported = br##"{
          "ignored":{"key":"ALICE","message":"remote"},
          "room":{"key":"#alice","message":"channel"},
          "old":{"channel":"Alice","message":"legacy"}
        }"##;
        assert_eq!(store.import_drafts("Owner", imported).unwrap(), 2);
        assert_eq!(store.import_drafts("Owner", imported).unwrap(), 0);
        let mut restored = store.load_drafts("Owner").unwrap();
        assert_eq!(restored.current["alice"].message, "local");
        assert_eq!(restored.current["#alice"].message, "channel");
        let mut chat = String::new();
        restored.restore("#adh-1", "Alice", &mut chat, &mut String::new());
        assert_eq!(chat, "legacy");
        store.save_drafts("Owner", &mut restored).unwrap();
        let mut again = store.load_drafts("Owner").unwrap();
        assert!(again.legacy.is_empty());
        assert_eq!(again.current["#adh-1"].message, "legacy");
        again.update("#adh-1", "", "");
        store.save_drafts("Owner", &mut again).unwrap();
        assert!(!store
            .load_drafts("Owner")
            .unwrap()
            .current
            .contains_key("#adh-1"));
    }

    #[test]
    fn independent_updates_preserve_unopened_chats_and_ignore_malformed_import() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());
        let mut a = Drafts::default();
        let mut b = Drafts::default();
        a.update("other", "first", "");
        b.update("#other", "", "second");
        store.save_drafts("Owner", &mut a).unwrap();
        store.save_drafts("Owner", &mut b).unwrap();
        assert!(store.import_drafts("Owner", b"{broken").is_err());
        let data = store.load_drafts("Owner").unwrap();
        assert_eq!(data.current["#other"].ad, "second");
        assert_eq!(data.current["other"].message, "first");
    }
}
