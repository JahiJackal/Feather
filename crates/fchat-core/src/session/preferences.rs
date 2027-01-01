use super::{CharacterSettings, ChatSession};

pub(super) struct Checkpoint {
    pub(super) saved: CharacterSettings,
    failed: bool,
}

impl ChatSession {
    /// Opt in when the host can surface save errors and replay sync updates.
    pub fn track_character_saves(&mut self) {
        self.preferences = Some(std::sync::Mutex::new(Checkpoint {
            saved: self.char_settings.clone(),
            failed: false,
        }));
    }

    pub fn character_save_failed(&self) -> bool {
        self.preferences
            .as_ref()
            .is_some_and(|p| p.lock().unwrap().failed)
    }

    pub fn save_char_settings(&self) {
        let _ = self.try_save_char_settings();
    }

    /// Persist character settings and report any I/O or stale-checkpoint failure.
    pub fn try_save_char_settings(&self) -> Result<(), String> {
        let Some(state) = &self.preferences else {
            return self
                .settings_store
                .try_save_character(&self.own_character, &self.char_settings)
                .map_err(|e| e.to_string());
        };
        let mut state = state.lock().unwrap();
        match self.settings_store.save_character_if_current(
            &self.own_character,
            &state.saved,
            &self.char_settings,
        ) {
            Ok(()) => {
                state.failed = false;
                state.saved.clone_from(&self.char_settings);
                Ok(())
            }
            Err(e) => {
                state.failed = true;
                Err(e.to_string())
            }
        }
    }
}
