//! Full profiles are disposable. Appearance overrides and memos live separately.
use crate::modals::{ActiveModal, CharacterDialogs};
use fchat_core::matching::{self, Choices, Report};
use fchat_protocol::CharacterProfile;
use fchat_storage::MatchingSettings;
use std::cell::{Cell, OnceCell, RefCell};
use std::sync::Arc;

struct CachedReport {
    viewer_revision: u64,
    settings: MatchingSettings,
    report: Arc<Report>,
}
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const LIMIT: usize = 100;
const IDLE: Duration = Duration::from_secs(30 * 60);
const SWEEP: Duration = Duration::from_secs(60);

struct Entry {
    profile: CharacterProfile,
    used: Cell<Instant>,
    revision: u64,
    feather_metadata: OnceCell<bool>,
    choices: OnceCell<Choices>,
    report: RefCell<Option<CachedReport>>,
}

#[derive(Default)]
pub(crate) struct ProfileCache {
    revision: u64,
    entries: HashMap<String, Entry>,
    next_sweep: Option<Instant>,
}

impl ProfileCache {
    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn insert(&mut self, profile: CharacterProfile) {
        self.revision += 1;
        self.entries.insert(
            profile.name.to_lowercase(),
            Entry {
                profile,
                revision: self.revision,
                feather_metadata: OnceCell::new(),
                choices: OnceCell::new(),
                report: RefCell::new(None),
                used: Cell::new(Instant::now()),
            },
        );
    }

    pub fn get(&self, key: &str) -> Option<&CharacterProfile> {
        let entry = self.entries.get(key)?;
        entry.used.set(Instant::now());
        Some(&entry.profile)
    }

    pub fn revision(&self, key: &str) -> Option<u64> {
        self.entries.get(key).map(|entry| entry.revision)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut CharacterProfile> {
        let entry = self.entries.get_mut(key)?;
        entry.used.set(Instant::now());
        Some(&mut entry.profile)
    }

    /// Shared FPM fields are also used by other clients. Only count validated extensions.
    pub fn has_feather_metadata(&self, name: &str) -> bool {
        self.entries.get(&name.to_lowercase()).is_some_and(|entry| {
            *entry.feather_metadata.get_or_init(|| {
                fchat_protocol::parse_fpm_metadata(&entry.profile.description)
                    .diagnostics
                    .iter()
                    .any(|field| field.accepted && field.key.starts_with("feather"))
            })
        })
    }

    pub fn clear_matches(&mut self) {
        for entry in self.entries.values_mut() {
            entry.report.get_mut().take();
        }
    }

    pub fn choices(&self, name: &str) -> Option<&Choices> {
        let entry = self.entries.get(&name.to_lowercase())?;
        Some(
            entry
                .choices
                .get_or_init(|| matching::choices(&entry.profile)),
        )
    }

    pub fn report(
        &self,
        viewer: &str,
        target: &str,
        mappings: Option<&fchat_protocol::MappingList>,
        settings: &MatchingSettings,
    ) -> Option<Arc<Report>> {
        if !settings.enabled || !settings.summary || viewer.eq_ignore_ascii_case(target) {
            return None;
        }
        let own = self.entries.get(&viewer.to_lowercase())?;
        let other = self.entries.get(&target.to_lowercase())?;
        let mut cached = other.report.borrow_mut();
        if let Some(hit) = cached.as_ref() {
            if hit.viewer_revision == own.revision && hit.settings == *settings {
                return Some(hit.report.clone());
            }
        }
        let report = Arc::new(matching::compare(
            &own.profile,
            self.choices(viewer)?,
            &other.profile,
            self.choices(target)?,
            mappings,
            settings,
        ));
        *cached = Some(CachedReport {
            viewer_revision: own.revision,
            settings: settings.clone(),
            report: report.clone(),
        });
        Some(report)
    }

    pub fn due(&self, now: Instant) -> bool {
        self.entries.len() > LIMIT || self.next_sweep.is_none_or(|next| now >= next)
    }

    pub fn sweep(&mut self, now: Instant, protected: &HashSet<String>) {
        self.next_sweep = Some(now + SWEEP);
        self.entries.retain(|name, entry| {
            if protected.contains(name) {
                entry.used.set(now);
                return true;
            }
            now.saturating_duration_since(entry.used.get()) < IDLE
        });
        while self.entries.len() > LIMIT {
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(name, _)| !protected.contains(*name))
                .min_by_key(|(_, entry)| entry.used.get())
                .map(|(name, _)| name.clone())
            else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }
}

pub(crate) fn protect_dialogs(dialogs: &CharacterDialogs, protected: &mut HashSet<String>) {
    let open = |modal| dialogs.active == modal || dialogs.return_to_modal == Some(modal);
    if open(ActiveModal::ProfileViewer) {
        protected.insert(dialogs.profile_target.to_lowercase());
    }
    if open(ActiveModal::VisualizeMeasurement) {
        if let Some(compare) = &dialogs.visualize.profile_compare {
            protected.insert(compare.character_name.to_lowercase());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_refresh_lru_and_protected_entries_survive_expiry() {
        let mut cache = ProfileCache::default();
        let start = Instant::now() - Duration::from_secs(10);
        for i in 0..=LIMIT {
            let name = format!("User{i}");
            cache.insert(CharacterProfile {
                name: name.clone(),
                ..Default::default()
            });
            cache.entries[&name.to_lowercase()]
                .used
                .set(start + Duration::from_millis(i as u64));
        }
        let protected = HashSet::from(["user0".to_string()]);
        assert!(cache.get("user1").is_some());
        let now = Instant::now();
        assert!(cache.due(now));
        cache.sweep(now, &protected);
        assert_eq!(cache.entries.len(), LIMIT);
        assert!(cache.entries.contains_key("user1"));
        assert!(!cache.entries.contains_key("user2"));
        assert!(!cache.due(now));
        cache.sweep(now + IDLE, &protected);
        assert_eq!(cache.entries.len(), 1);
        assert!(cache.entries.contains_key("user0"));
        cache.sweep(now + 2 * IDLE, &HashSet::new());
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn comparison_protects_target_and_underlying_profile_until_closed() {
        use crate::profile::measurements::{ProfileCompareContext, ProfileCompareMode};
        let mut dialogs = CharacterDialogs::default();
        dialogs.active = ActiveModal::VisualizeMeasurement;
        dialogs.return_to_modal = Some(ActiveModal::ProfileViewer);
        dialogs.profile_target = "Alice".into();
        dialogs.visualize.profile_compare = Some(ProfileCompareContext {
            character_name: "Bob".into(),
            own_character_name: Some("Alice".into()),
            active_mode: ProfileCompareMode::Height,
            target_height: None,
            target_penis: None,
            target_volume: None,
            own_height: None,
            own_penis: None,
            own_volume: None,
        });
        let mut protected = HashSet::new();
        protect_dialogs(&dialogs, &mut protected);
        assert_eq!(protected, HashSet::from(["alice".into(), "bob".into()]));
        dialogs.active = ActiveModal::None;
        dialogs.return_to_modal = None;
        protected.clear();
        protect_dialogs(&dialogs, &mut protected);
        assert!(protected.is_empty());
    }
}

#[cfg(test)]
mod matching_tests {
    use super::*;

    #[test]
    fn report_cache_tracks_both_characters_settings_and_mappings() {
        let mut cache = ProfileCache::default();
        let insert = |cache: &mut ProfileCache, name: &str, orientation: &str| {
            cache.insert(CharacterProfile {
                name: name.into(),
                infotags: HashMap::from([
                    ("2".into(), orientation.into()),
                    ("3".into(), "1".into()),
                ]),
                ..Default::default()
            })
        };
        let settings = MatchingSettings::default();
        for (name, pref) in [("A", "4"), ("B", "5"), ("C", "6")] {
            insert(&mut cache, name, pref);
        }
        let get = |cache: &ProfileCache, viewer: &str| {
            cache.report(viewer, "B", None, &settings).unwrap()
        };
        let first = get(&cache, "A");
        assert_eq!(first.conflicts, 1);
        assert!(Arc::ptr_eq(&first, &get(&cache, "a")));
        assert_eq!(get(&cache, "C").conflicts, 0);
        insert(&mut cache, "C", "4");
        assert_eq!(get(&cache, "C").conflicts, 1);
        insert(&mut cache, "B", "4");
        let current = get(&cache, "C");
        cache.clear_matches();
        assert!(!Arc::ptr_eq(&current, &get(&cache, "C")));
        assert!(cache.report("B", "b", None, &settings).is_none());
        let mut disabled = settings.clone();
        disabled.disabled.push(fchat_storage::MatchCategory::Gender);
        assert_eq!(
            cache.report("C", "B", None, &disabled).unwrap().evaluated,
            0
        );
        disabled.enabled = false;
        assert!(cache.report("C", "B", None, &disabled).is_none());
    }
}
