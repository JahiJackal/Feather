//! Persist the compact profile appearance separately from full profiles and textures.
//! All instances use the same lock file, even when replacing a JSON file by rename.
use super::ImageCache;
use fchat_protocol::{extract_custom_name_color, extract_safe_custom_portrait_url, CharacterColor};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

const PORTRAITS: &str = "portrait_overrides.json";
const COLORS: &str = "name_color_overrides.json";

#[derive(Default)]
struct Change {
    portrait: Option<String>,
    color: Option<CharacterColor>,
}

type Changes = HashMap<String, Change>;

#[derive(Default)]
pub(super) struct Appearance {
    portraits: HashMap<String, String>,
    colors: HashMap<String, CharacterColor>,
    pending: Arc<Mutex<Changes>>,
}

fn read<T: DeserializeOwned>(path: &Path) -> io::Result<HashMap<String, T>> {
    match File::open(path) {
        Ok(file) => Ok(serde_json::from_reader(BufReader::new(file))?),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(HashMap::new()),
        Err(err) => Err(err),
    }
}

fn update<T: PartialEq>(map: &mut HashMap<String, T>, key: &str, value: Option<T>) -> bool {
    match value {
        Some(value) if map.get(key) != Some(&value) => {
            map.insert(key.to_owned(), value);
            true
        }
        Some(_) => false,
        None => map.remove(key).is_some(),
    }
}

fn merge<T: DeserializeOwned + Serialize + PartialEq>(
    path: &Path,
    changes: &Changes,
    value: impl Fn(&Change) -> Option<T>,
) -> io::Result<()> {
    // Never replace unreadable data with an empty map.
    let mut map = read(path)?;
    let mut changed = false;
    for (key, change) in changes {
        changed |= update(&mut map, key, value(change));
    }
    if changed {
        let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        {
            let mut writer = BufWriter::new(&mut file);
            serde_json::to_writer(&mut writer, &map)?;
            writer.flush()?;
        }
        file.persist(path)?;
    }
    Ok(())
}

fn flush(dir: &Path, pending: &Mutex<Changes>) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("appearance.lock"))?;
    lock.lock()?;
    // Take the batch only AFTER locking. A later job can never flush a stale
    // update for the same name after a newer job has already written it.
    let changes = std::mem::take(&mut *pending.lock().unwrap());
    if changes.is_empty() {
        return Ok(());
    }
    let portraits = merge(&dir.join(PORTRAITS), &changes, |c| c.portrait.clone());
    let colors = merge(&dir.join(COLORS), &changes, |c| c.color);
    portraits.and(colors)
}

impl Appearance {
    pub(super) fn load(dir: &Path) -> Self {
        Self {
            portraits: read(&dir.join(PORTRAITS)).unwrap_or_default(),
            colors: read(&dir.join(COLORS)).unwrap_or_default(),
            ..Default::default()
        }
    }

    pub(super) fn portrait(&self, name: &str) -> Option<String> {
        self.portraits.get(&name.to_lowercase()).cloned()
    }

    pub(super) fn color(&self, name: &str) -> Option<CharacterColor> {
        self.colors
            .get(&name.to_lowercase())
            .copied()
            .filter(|c| *c != CharacterColor::None)
    }

    fn record(&mut self, name: &str, change: Change) {
        let key = name.to_lowercase();
        update(&mut self.portraits, &key, change.portrait.clone());
        update(&mut self.colors, &key, change.color);
        self.pending.lock().unwrap().insert(key, change);
    }
}

impl ImageCache {
    /// Only a successful profile fetch can replace or clear an override.
    pub(crate) fn remember_appearance(&mut self, name: &str, description: &str) {
        self.appearance.record(
            name,
            Change {
                portrait: extract_safe_custom_portrait_url(description),
                color: extract_custom_name_color(description)
                    .filter(|c| *c != CharacterColor::None),
            },
        );
        let dir = self.cache_dir.clone();
        let pending = self.appearance.pending.clone();
        self.rt.spawn_blocking(move || {
            if let Err(err) = flush(&dir, &pending) {
                tracing::warn!("Could not persist profile appearance: {err}");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(name: &str) -> Change {
        Change {
            portrait: Some(format!("https://static.f-list.net/{name}.png")),
            color: Some(CharacterColor::Blue),
        }
    }

    #[test]
    fn profile_eviction_preserves_appearance_and_disk_cache() {
        use crate::profile::cache::ProfileCache;
        use fchat_protocol::CharacterProfile;
        use std::time::{Duration, Instant};

        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut images = ImageCache::new(
            reqwest::Client::new(),
            rt.handle().clone(),
            dir.path().into(),
        );
        let mut cache = ProfileCache::default();
        let profile = CharacterProfile {
            name: "Alice".into(),
            description: "[url=https://iili.io/abc123.png]Horizon Portrait[/url][color=blue]Horizon Color[/color]".into(),
            ..Default::default()
        };
        images.remember_appearance(&profile.name, &profile.description);
        cache.insert(profile);
        cache.sweep(
            Instant::now() + Duration::from_secs(3600),
            &Default::default(),
        );
        assert!(cache.get("alice").is_none());
        assert_eq!(
            images.effective_name_color_override("Alice"),
            Some(CharacterColor::Blue)
        );
        assert_eq!(
            images.appearance.portrait("aLiCe").as_deref(),
            Some("https://iili.io/abc123.png")
        );
        images.set_show_custom_name_colors(false);
        assert_eq!(images.effective_name_color_override("Alice"), None);
        drop(images);
        drop(rt); // Wait for the background write before simulating a restart.
        let loaded = Appearance::load(dir.path());
        assert_eq!(loaded.color("Alice"), Some(CharacterColor::Blue));
        assert_eq!(
            loaded.portrait("Alice").as_deref(),
            Some("https://iili.io/abc123.png")
        );
    }

    #[test]
    fn independent_instances_merge_and_do_not_resurrect_removed_overrides() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut a = Appearance::load(dir);
        let mut b = Appearance::load(dir);
        a.record("Alice", custom("alice"));
        b.record("Bob", custom("bob"));
        std::thread::scope(|scope| {
            let first = scope.spawn(|| flush(dir, &a.pending));
            let second = scope.spawn(|| flush(dir, &b.pending));
            first.join().unwrap().unwrap();
            second.join().unwrap().unwrap();
        });
        let mut loaded = Appearance::load(dir);
        assert_eq!(loaded.color("ALICE"), Some(CharacterColor::Blue));
        assert_eq!(loaded.portrait("Bob"), custom("bob").portrait);
        loaded.record("ALICE", Change::default());
        flush(dir, &loaded.pending).unwrap();
        // 'a' still remembers Alice. It must only write the newly fetched profile.
        a.record("Charlie", custom("charlie"));
        flush(dir, &a.pending).unwrap();
        let after = Appearance::load(dir);
        assert_eq!(after.color("Alice"), None);
        assert_eq!(after.portrait("Alice"), None);
        assert_eq!(after.color("Bob"), Some(CharacterColor::Blue));
        assert_eq!(after.portrait("charlie"), custom("charlie").portrait);
    }

    #[test]
    fn damaged_file_does_not_erase_other_entries_or_block_the_other_file() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(COLORS);
        fs::write(&path, b"{").unwrap();
        let mut cache = Appearance::load(tmp.path());
        cache.record("Alice", custom("alice"));
        assert!(flush(tmp.path(), &cache.pending).is_err());
        assert_eq!(fs::read(path).unwrap(), b"{");
        assert_eq!(
            Appearance::load(tmp.path()).portrait("Alice"),
            custom("alice").portrait
        );
    }
}
