pub mod backup;
pub mod drafts;
pub mod logs;
pub mod settings;

pub use backup::*;
pub use logs::*;
pub use settings::*;

use directories::ProjectDirs;
use std::path::PathBuf;

/// Resolve the application data directory.
/// Supports portable mode (`feather-data/`, `fchat-rs-data/`, or legacy `horizon-data/` next to
/// the executable), and preserves any existing `fchat-rs` or `horizon-rs` user data directory
/// automatically so settings, logs, and presets carry over seamlessly.
pub fn default_data_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(dir) = WINDOWS_DATA_DIR.get() {
        return dir.clone();
    }
    if let Some(dir) = existing_portable_dir() {
        return dir;
    }
    if let Some(proj) = ProjectDirs::from("net", "feather", "feather") {
        let new_dir = proj.data_dir().to_path_buf();
        if !new_dir.exists() {
            for (org, app) in [("fchat-rs", "fchat-rs"), ("fchat-horizon", "horizon-rs")] {
                if let Some(legacy) = ProjectDirs::from("net", org, app) {
                    if legacy.data_dir().is_dir() {
                        return legacy.data_dir().to_path_buf();
                    }
                }
            }
        }
        return new_dir;
    }
    PathBuf::from("./feather-data")
}

#[cfg(windows)]
static WINDOWS_DATA_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Called once at startup before settings, logs, caches or backup jobs are opened.
#[cfg(windows)]
pub fn set_windows_data_dir(root: PathBuf) {
    WINDOWS_DATA_DIR
        .set(root)
        .expect("Data directory already selected");
}

pub fn existing_portable_dir() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["feather-data", "fchat-rs-data", "horizon-data"] {
                let portable = dir.join(name);
                // Electron Horizon uses horizon-data/data next to its executable.
                // Keep that folder available as a migration source, never a fresh Feather home.
                if name == "horizon-data"
                    && portable.join("data").is_dir()
                    && !portable.join("general_settings.json").is_file()
                    && !portable.join(".first-launch").is_file()
                {
                    continue;
                }
                if portable.is_dir() {
                    return Some(portable);
                }
            }
        }
    }
    None
}

/// Sanitize a character or conversation key for safe filesystem paths.
pub fn safe_path_component(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect()
}
