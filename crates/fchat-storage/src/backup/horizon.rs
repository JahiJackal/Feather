//! Discover Horizon's Electron userData/data folder and its optional separate logDirectory.
//! Scanning reads only the settings needed to locate the data and inventories file names.
use super::*;
use std::{fs, io};

mod copy;
#[cfg(test)]
mod tests;

pub use copy::import_horizon_folder;

#[derive(Debug)]
pub struct HorizonSource {
    pub settings_dir: PathBuf,
    pub data_dir: PathBuf,
    pub characters: Vec<HorizonCharacter>,
    pub log_bytes: u64,
    pub warnings: Vec<String>,
    general: bool,
    global: bool,
}

#[derive(Debug)]
pub struct HorizonCharacter {
    pub name: String,
    logs: Vec<String>,
    settings: Vec<String>,
    drafts: bool,
}

impl HorizonSource {
    pub fn conversations(&self) -> usize {
        self.characters.iter().map(|c| c.logs.len()).sum()
    }

    pub fn file_count(&self) -> usize {
        self.characters
            .iter()
            .map(|c| c.logs.len() + c.settings.len() + usize::from(c.drafts))
            .sum::<usize>()
            + usize::from(self.general)
            + usize::from(self.global)
    }
}

/// General preferences are only saved after an edit. A separate marker also
/// covers skipping the welcome prompt and closing without ever signing in.
pub fn first_feather_launch(dir: &Path) -> bool {
    if dir.join("general_settings.json").exists() || fs::create_dir_all(dir).is_err() {
        return false;
    }
    if File::create_new(dir.join(".first-launch")).is_err() {
        return false;
    }
    !fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        e.path().join("character_settings.json").is_file() || e.path().join("logs").is_dir()
    })
}

pub fn detect_horizon_data_dirs() -> Vec<PathBuf> {
    let mut dirs = horizon_dirs();
    // The existing Settings log directory picker also supports vanilla F-Chat.
    if let Some(base) = directories::BaseDirs::new() {
        let vanilla = base.config_dir().join("fchat/data");
        if vanilla.is_dir() {
            dirs.push(vanilla);
        }
    }
    dirs
}

fn horizon_dirs() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(base) = directories::BaseDirs::new() {
        #[cfg(target_os = "macos")]
        let config = base.data_dir();
        #[cfg(not(target_os = "macos"))]
        let config = base.config_dir();
        for name in ["Horizon", "horizon", "horizon-electron", "fchat-horizon"] {
            roots.push(config.join(name).join("data"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.join("horizon-data/data"));
        }
    }
    let mut seen = HashSet::new();
    roots.retain(|p| p.is_dir() && p.canonicalize().is_ok_and(|k| seen.insert(k)));
    roots
}

pub fn discover_horizon_sources() -> Vec<HorizonSource> {
    let mut seen = HashSet::new();
    let mut sources: Vec<_> = horizon_dirs()
        .into_iter()
        .filter_map(|p| inspect_horizon_folder(&p).ok())
        .filter(|s| {
            seen.insert(
                s.data_dir
                    .canonicalize()
                    .unwrap_or_else(|_| s.data_dir.clone()),
            )
        })
        .collect();
    sources.sort_by_key(|s| std::cmp::Reverse(s.file_count()));
    sources
}

pub(super) fn regular_file(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

fn real_dir(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

fn read_json(path: &Path) -> io::Result<Value> {
    if !regular_file(path) {
        return Err(io::Error::other("Expected a regular settings file"));
    }
    serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)
}

fn folder_root(path: &Path) -> PathBuf {
    for rel in ["horizon-data/data", "data"] {
        let candidate = path.join(rel);
        if regular_file(&candidate.join("settings")) || real_dir(&candidate.join("_/settings")) {
            return candidate;
        }
    }
    path.to_owned()
}

pub fn inspect_horizon_folder(folder: &Path) -> io::Result<HorizonSource> {
    let settings_dir = folder_root(folder);
    let general_path = settings_dir.join("settings");
    let mut data_dir = settings_dir.clone();
    let mut warnings = Vec::new();
    let mut general = false;
    if regular_file(&general_path) {
        match read_json(&general_path) {
            Ok(value) if value.is_object() => {
                general = [
                    "account",
                    "logDirectory",
                    "use12HourTime",
                    "showSeconds",
                    "horizonAutoLogin",
                    "customDictionary",
                ]
                .iter()
                .any(|k| value.get(k).is_some());
                if let Some(dir) = value
                    .get("logDirectory")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    let base = settings_dir.parent().unwrap_or(&settings_dir);
                    let candidate = base.join(dir);
                    let portable = base.file_name().is_some_and(|n| n == "horizon-data");
                    // Portable Horizon redirects its installed default back to the portable folder.
                    let redirect = portable
                        && horizon_dirs()
                            .iter()
                            .any(|p| p == &candidate && p != &settings_dir);
                    if redirect {
                        data_dir = settings_dir.clone();
                    } else if candidate.is_dir() {
                        data_dir = candidate;
                    } else {
                        warnings.push(format!(
                            "Cannot find {}. Checking the local data folder instead.",
                            candidate.display()
                        ));
                    }
                }
            }
            _ => warnings.push("Could not read Horizon’s general settings.".into()),
        }
    }
    let global = real_dir(&data_dir.join("_"))
        && real_dir(&data_dir.join("_/settings"))
        && regular_file(&data_dir.join("_/settings/settings"));
    let mut characters = Vec::new();
    let mut log_bytes = 0u64;
    for entry in fs::read_dir(&data_dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.file_type()?.is_dir()
            || name == "_"
            || is_filesystem_artifact(&name)
            || name != crate::safe_path_component(&name)
        {
            continue;
        }
        let dir = entry.path();
        let mut character = HorizonCharacter {
            name,
            logs: Vec::new(),
            settings: Vec::new(),
            drafts: regular_file(&dir.join("drafts.txt")),
        };
        for category in ["settings", "logs"] {
            let path = dir.join(category);
            if !real_dir(&path) {
                continue;
            }
            for file in fs::read_dir(path)? {
                let file = file?;
                let Ok(key) = file.file_name().into_string() else {
                    continue;
                };
                if !file.file_type()?.is_file()
                    || is_filesystem_artifact(&key)
                    || key != crate::safe_path_component(&key)
                {
                    continue;
                }
                if category == "settings" {
                    if matches!(
                        key.as_str(),
                        "settings"
                            | "pinned"
                            | "conversationSettings"
                            | "channelGroups"
                            | "favoriteEIcons"
                            | "recentEIcons"
                            | "recent"
                            | "recentChannels"
                            | "hiddenUsers"
                            | "ads"
                            | "modes"
                            | "statusHistory"
                            | "statusPins"
                            | "searchHistory"
                            | "globalExclusions"
                            | "hideNonMatchingAds"
                            | "hideProfileComparisonSummary"
                            | "hideProfileAnalysis"
                            | "characterEmojiMarkers"
                    ) {
                        character.settings.push(key);
                    }
                } else if !key.ends_with(".idx") {
                    let bytes = file.metadata()?.len();
                    if bytes > 0 {
                        character.logs.push(key);
                        log_bytes = log_bytes.saturating_add(bytes);
                    }
                }
            }
        }
        if character.drafts || !character.settings.is_empty() || !character.logs.is_empty() {
            characters.push(character);
        }
    }
    if !general && !global && characters.is_empty() {
        return Err(io::Error::other(
            "No Horizon data found. Choose the data folder that contains your character folders.",
        ));
    }
    characters.sort_by_key(|c| c.name.to_lowercase());
    Ok(HorizonSource {
        data_dir,
        settings_dir,
        general,
        global,
        characters,
        log_bytes,
        warnings,
    })
}
