//! Ordinary saves and sync share the same write lock and atomic replacements.
use super::{CharacterSettings, GeneralSettings, SettingsStore};
use crate::character_dir;
use serde::{de::DeserializeOwned, Serialize};
use std::{fs, io, path::Path, sync::Mutex};

pub(crate) static SETTINGS_WRITES: Mutex<()> = Mutex::new(());

fn read<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Invalid {}: {e}",
                    path.file_name().unwrap().to_string_lossy()
                ),
            )
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

// Caller holds SETTINGS_WRITES, including across sync's read / compare / replace.
pub(crate) fn write_json_atomic(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Invalid settings path"))?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut temp, value)?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

// Preserve fields written by a newer client, including nested object fields.
fn patch(raw: &mut serde_json::Value, before: &serde_json::Value, after: serde_json::Value) {
    use serde_json::Value;
    if before == &after {
        return;
    }
    if let (Some(old), Some(new)) = (before.as_object(), after.as_object()) {
        if !raw.is_object() {
            *raw = Value::Object(Default::default());
        }
        let out = raw.as_object_mut().unwrap();
        for key in old.keys() {
            if !new.contains_key(key) {
                out.remove(key);
            }
        }
        for (key, value) in new {
            if old.get(key) != Some(value) {
                patch(
                    out.entry(key.clone()).or_insert(Value::Null),
                    old.get(key).unwrap_or(&Value::Null),
                    value.clone(),
                );
            }
        }
    } else {
        *raw = after;
    }
}

fn snapshot<T: DeserializeOwned + Default>(path: &Path) -> io::Result<(serde_json::Value, T)> {
    match fs::read(path) {
        Ok(bytes) => Ok((
            serde_json::from_slice(&bytes)?,
            serde_json::from_slice(&bytes)?,
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok((serde_json::json!({}), T::default())),
        Err(e) => Err(e),
    }
}

impl SettingsStore {
    pub fn try_load_general(&self) -> io::Result<GeneralSettings> {
        read(&self.data_dir.join("general_settings.json"))
    }

    pub fn load_general(&self) -> GeneralSettings {
        self.try_load_general().unwrap_or_default()
    }

    /// Read and patch the latest snapshot under the same lock as sync.
    pub fn edit_general(
        &self,
        change: impl FnOnce(&mut GeneralSettings),
    ) -> io::Result<GeneralSettings> {
        let _lock = SETTINGS_WRITES.lock().unwrap();
        let path = self.data_dir.join("general_settings.json");
        let (mut raw, mut settings) = snapshot::<GeneralSettings>(&path)?;
        let before = serde_json::to_value(&settings)?;
        change(&mut settings);
        patch(&mut raw, &before, serde_json::to_value(&settings)?);
        write_json_atomic(&path, &raw)?;
        Ok(settings)
    }

    pub fn save_general(&self, settings: &GeneralSettings) -> io::Result<()> {
        let _lock = SETTINGS_WRITES.lock().unwrap();
        write_json_atomic(&self.data_dir.join("general_settings.json"), settings)
    }

    fn char_settings_path(&self, character: &str) -> std::path::PathBuf {
        character_dir(&self.data_dir, character).join("character_settings.json")
    }

    pub fn try_load_character(&self, character: &str) -> io::Result<CharacterSettings> {
        read(&self.char_settings_path(character))
    }

    pub fn load_character(&self, character: &str) -> CharacterSettings {
        self.try_load_character(character).unwrap_or_default()
    }

    /// Refuse to replace corrupt files or race a sync that has not reached the UI yet.
    pub fn save_character_if_current(
        &self,
        character: &str,
        before: &CharacterSettings,
        next: &CharacterSettings,
    ) -> io::Result<()> {
        let _lock = SETTINGS_WRITES.lock().unwrap();
        let path = self.char_settings_path(character);
        let (mut raw, disk) = snapshot::<CharacterSettings>(&path)?;
        if disk == *next {
            return Ok(());
        }
        if disk != *before {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "Character settings changed on disk",
            ));
        }
        patch(
            &mut raw,
            &serde_json::to_value(before)?,
            serde_json::to_value(next)?,
        );
        write_json_atomic(&path, &raw)
    }

    pub fn try_save_character(
        &self,
        character: &str,
        settings: &CharacterSettings,
    ) -> io::Result<()> {
        let _lock = SETTINGS_WRITES.lock().unwrap();
        write_json_atomic(&self.char_settings_path(character), settings)
    }

    pub fn save_character(&self, character: &str, settings: &CharacterSettings) {
        if let Err(e) = self.try_save_character(character, settings) {
            tracing::warn!("Could not save character settings: {e}");
        }
    }
}
