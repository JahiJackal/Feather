//! Track mutable access without scanning the settings on ordinary chat frames.
use fchat_storage::{GeneralSettings, SettingsStore};
use std::ops::{Deref, DerefMut};
use std::time::{Duration, Instant};

pub struct Preferences {
    current: GeneralSettings,
    saved: GeneralSettings,
    needs_check: bool,
    retry_at: Option<Instant>,
}

impl Preferences {
    /// Both startup and successful backup import provide an already persisted value.
    pub fn new(current: GeneralSettings) -> Self {
        Self {
            saved: current.clone(),
            current,
            needs_check: false,
            retry_at: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn needs_check(&self) -> bool {
        self.needs_check
    }

    pub fn autosave(&mut self, store: &SettingsStore) {
        if !self.needs_check
            || self
                .retry_at
                .is_some_and(|deadline| Instant::now() < deadline)
        {
            return;
        }
        self.flush(store);
    }

    /// Also used before quitting or relaunching to bypass the failure backoff.
    pub fn flush(&mut self, store: &SettingsStore) {
        if !self.needs_check {
            return;
        }
        self.retry_at = None;
        // egui controls borrow fields mutably even if the user didn't change them.
        if self.current != self.saved {
            if let Err(error) = store.save_general(&self.current) {
                tracing::warn!("Failed to save general settings: {error}");
                self.retry_at = Some(Instant::now() + Duration::from_secs(5));
                return;
            }
            self.saved.clone_from(&self.current);
        }
        self.needs_check = false;
    }
}

impl Deref for Preferences {
    type Target = GeneralSettings;

    fn deref(&self) -> &Self::Target {
        &self.current
    }
}

impl DerefMut for Preferences {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.needs_check = true;
        &mut self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn store() -> SettingsStore {
        SettingsStore::new(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()))
    }

    #[test]
    fn reads_unchanged_widgets_and_reverted_edits_do_not_create_a_file() {
        let store = store();
        let mut prefs = Preferences::new(GeneralSettings::default());
        for _ in 0..100 {
            let _ = prefs.theme;
            assert!(!prefs.needs_check);
            prefs.autosave(&store);
        }
        let widget: &mut GeneralSettings = &mut prefs;
        assert!(widget.show_avatars);
        assert!(prefs.needs_check);
        prefs.autosave(&store);
        assert!(!prefs.needs_check);
        prefs.show_avatars = false;
        prefs.show_avatars = true;
        prefs.autosave(&store);
        assert!(!store.data_dir().exists());
    }

    #[test]
    fn message_dividers_default_off_and_remember_the_saved_choice() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());
        assert!(!store.try_load_general().unwrap().show_user_message_dividers);

        fs::write(dir.path().join("general_settings.json"), "{}").unwrap();
        let mut prefs = Preferences::new(store.try_load_general().unwrap());
        assert!(!prefs.show_user_message_dividers);
        for enabled in [true, false] {
            prefs.show_user_message_dividers = enabled;
            prefs.autosave(&store);
            let saved = store.try_load_general().unwrap();
            assert_eq!(saved.show_user_message_dividers, enabled);
        }
    }

    #[test]
    fn nested_edits_persist_together_and_unchanged_frames_do_not_rewrite() {
        let store = store();
        let mut prefs = Preferences::new(GeneralSettings::default());
        prefs.auto_backup.last_backup_unix = Some(42);
        assert!(!prefs.keep_chat_focus_in_eicon_picker);
        prefs.keep_chat_focus_in_eicon_picker = true;
        prefs
            .eicon_mosaics
            .push("[eicon]a[/eicon]\n[eicon]b[/eicon]".into());
        prefs.pinned_eicons.push("cat".into());
        prefs.custom_dictionary.push("Feather".into());
        prefs.set_character_prefix("Alice", "A");
        prefs.autosave(&store);
        assert_eq!(store.load_general(), *prefs);
        assert!(!prefs.needs_check);
        let path = store.data_dir().join("general_settings.json");
        fs::remove_file(&path).unwrap();
        prefs.autosave(&store);
        prefs.flush(&store);
        assert!(!path.exists());
        fs::remove_dir(store.data_dir()).unwrap();
    }

    #[test]
    fn failed_write_remains_pending_and_shutdown_retries_latest_edits() {
        let store = store();
        fs::write(store.data_dir(), "blocked").unwrap();
        let mut prefs = Preferences::new(GeneralSettings::default());
        prefs.font_size = 22.0;
        prefs.autosave(&store);
        assert!(prefs.needs_check);
        assert!(prefs.retry_at.is_some());
        fs::remove_file(store.data_dir()).unwrap();
        prefs.font_size = 23.0;
        prefs.flush(&store);
        assert_eq!(store.load_general().font_size, 23.0);
        assert!(!prefs.needs_check);
        fs::remove_file(store.data_dir().join("general_settings.json")).unwrap();
        fs::remove_dir(store.data_dir()).unwrap();
    }
}
