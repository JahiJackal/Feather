//! Full profiles are disposable. Appearance overrides and memos live separately.
use crate::modals::{ActiveModal, CharacterDialogs};
use fchat_protocol::CharacterProfile;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const LIMIT: usize = 100;
const IDLE: Duration = Duration::from_secs(30 * 60);
const SWEEP: Duration = Duration::from_secs(60);

struct Entry {
    profile: CharacterProfile,
    used: Cell<Instant>,
}

#[derive(Default)]
pub(crate) struct ProfileCache {
    entries: HashMap<String, Entry>,
    next_sweep: Option<Instant>,
}

impl ProfileCache {
    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn insert(&mut self, profile: CharacterProfile) {
        self.entries.insert(
            profile.name.to_lowercase(),
            Entry {
                profile,
                used: Cell::new(Instant::now()),
            },
        );
    }

    pub fn get(&self, key: &str) -> Option<&CharacterProfile> {
        let entry = self.entries.get(key)?;
        entry.used.set(Instant::now());
        Some(&entry.profile)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut CharacterProfile> {
        let entry = self.entries.get_mut(key)?;
        entry.used.set(Instant::now());
        Some(&mut entry.profile)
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
