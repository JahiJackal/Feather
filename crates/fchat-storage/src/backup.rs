use crate::logs::{
    parse_binary_log_bytes, read_index_header_name, LogMessageType, LogRecord, LogStore,
};
use crate::settings::{AdEntry, ChannelGroup, ChatLayoutMode, GeneralSettings, SettingsStore};
use chrono::{TimeZone, Utc};
use fchat_protocol::ChannelMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

mod character;
mod export;
mod general;
use general::*;
mod horizon;
mod import;
mod inventory;
mod log_restore;
pub mod sync_logs;
pub mod sync_pins;
#[cfg(test)]
mod tests;

use character::apply_character_setting;
pub use export::*;
pub use horizon::*;
pub use import::import_horizon_backup;
pub use inventory::*;

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("Failed to open archive: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid ZIP archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("This ZIP appears to be a Logs Viewer export (plain .txt/.html files), not a Horizon Backup archive. Use Horizon's Settings → Import/Export → Export Data to create a backup ZIP.")]
    LogViewerExportNotSupported,
    #[error("Archive does not contain any Horizon backup data (no manifest, settings, or character folders found).")]
    NotAHorizonBackup,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HorizonManifestIncludes {
    #[serde(rename = "generalSettings", default)]
    pub general_settings: bool,
    #[serde(default)]
    pub logs: bool,
    #[serde(default)]
    pub drafts: bool,
    #[serde(rename = "characterSettings", default)]
    pub character_settings: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub eicons: bool,
    #[serde(default)]
    pub recents: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(rename = "jsonLogs", default)]
    pub json_logs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HorizonManifest {
    pub version: u32,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    pub app: String,
    #[serde(rename = "expectedFiles", default)]
    pub expected_files: usize,
    #[serde(default)]
    pub characters: Vec<String>,
    #[serde(default)]
    pub includes: HorizonManifestIncludes,
    #[serde(rename = "logDirectory", skip_serializing_if = "Option::is_none")]
    pub log_directory: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BackupCharacterInfo {
    pub name: String,
    pub selected: bool,
    pub has_logs: bool,
    pub has_drafts: bool,
    pub log_file_count: usize,
    pub has_settings: bool,
    pub has_pinned: bool,
    pub has_eicons: bool,
    pub has_recents: bool,
    pub has_hidden: bool,
    pub has_ads: bool,
}

#[derive(Debug, Clone)]
pub struct BackupInspection {
    pub zip_path: PathBuf,
    pub manifest: Option<HorizonManifest>,
    pub has_general_settings: bool,
    pub has_global_char_settings: bool,
    pub characters: Vec<BackupCharacterInfo>,
    pub total_entries: usize,
}

#[derive(Debug, Clone)]
pub struct BackupImportOptions {
    pub selected_characters: HashSet<String>,
    pub include_general_settings: bool,
    pub include_logs: bool,
    pub include_drafts: bool,
    pub include_character_settings: bool,
    pub include_pinned: bool,
    pub include_eicons: bool,
    pub include_recents: bool,
    pub include_hidden: bool,
    pub include_ads: bool,
    /// When true, merges imported messages with existing logs & deduplicates chronologically.
    /// When false, overwrites existing log files for imported conversations.
    pub merge_logs: bool,
}

impl BackupImportOptions {
    pub fn all_from_inspection(insp: &BackupInspection) -> Self {
        Self {
            selected_characters: insp
                .characters
                .iter()
                .filter(|c| c.selected)
                .map(|c| c.name.clone())
                .collect(),
            include_general_settings: insp.has_general_settings || insp.has_global_char_settings,
            include_logs: insp.characters.iter().any(|c| c.has_logs),
            include_drafts: insp.characters.iter().any(|c| c.has_drafts),
            include_character_settings: insp.characters.iter().any(|c| c.has_settings),
            include_pinned: insp.characters.iter().any(|c| c.has_pinned),
            include_eicons: insp.characters.iter().any(|c| c.has_eicons),
            include_recents: insp.characters.iter().any(|c| c.has_recents),
            include_hidden: insp.characters.iter().any(|c| c.has_hidden),
            include_ads: insp.characters.iter().any(|c| c.has_ads),
            merge_logs: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BackupImportReport {
    pub characters_imported: usize,
    pub log_conversations_imported: usize,
    pub log_messages_imported: usize,
    pub settings_updated: usize,
    pub drafts_imported: usize,
    pub general_settings_imported: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct JsonLogMessage {
    time: i64,
    #[serde(rename = "type")]
    msg_type: u8,
    #[serde(default)]
    sender: String,
    #[serde(default)]
    text: String,
}

#[derive(Debug, Deserialize)]
struct JsonLogObject {
    name: Option<String>,
    messages: Vec<JsonLogMessage>,
}

fn is_filesystem_artifact(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.starts_with('.')
        || low == "thumbs.db"
        || low == "thumbs.db.json"
        || low == "desktop.ini"
        || low == "desktop.ini.json"
}

fn normalize_zip_path(raw: &str) -> Option<String> {
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') || norm.contains("..") {
        return None;
    }
    Some(norm)
}

fn looks_like_date_export(name: &str) -> bool {
    let base = name.rsplit('/').next().unwrap_or(name);
    let stem = base
        .strip_suffix(".txt")
        .or_else(|| base.strip_suffix(".html"))
        .or_else(|| base.strip_suffix(".TXT"))
        .or_else(|| base.strip_suffix(".HTML"));
    if let Some(s) = stem {
        let b = s.as_bytes();
        return b.len() == 10
            && b[4] == b'-'
            && b[7] == b'-'
            && b[0..4].iter().all(u8::is_ascii_digit)
            && b[5..7].iter().all(u8::is_ascii_digit)
            && b[8..10].iter().all(u8::is_ascii_digit);
    }
    false
}

/// Inspect a Horizon Backup `.zip` archive without modifying anything on disk.
pub fn inspect_horizon_backup(zip_path: &Path) -> Result<BackupInspection, BackupError> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;

    let mut manifest: Option<HorizonManifest> = None;
    let mut has_general_settings = false;
    let mut has_global_char_settings = false;
    let mut char_map: BTreeMap<String, BackupCharacterInfo> = BTreeMap::new();
    let mut looks_like_log_viewer = false;
    let total_entries = archive.len();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(norm) = normalize_zip_path(entry.name()) else {
            continue;
        };

        if norm == "manifest.json" {
            let mut s = String::new();
            if entry.read_to_string(&mut s).is_ok() {
                if let Ok(m) = serde_json::from_str::<HorizonManifest>(&s) {
                    if m.app == "horizon" || m.app == "fchat-rs" || m.app == "feather" {
                        manifest = Some(m);
                    }
                }
            }
            continue;
        }

        if norm == "settings" || norm == "fchat_rs_general_settings.json" {
            has_general_settings = true;
            continue;
        }

        if looks_like_date_export(&norm) {
            looks_like_log_viewer = true;
        }

        if let Some(rest) = norm.strip_prefix("characters/") {
            let mut parts = rest.splitn(3, '/');
            let Some(char_name) = parts.next() else {
                continue;
            };
            let Some(category) = parts.next() else {
                continue;
            };
            let sub = parts.next().unwrap_or("");

            if char_name == "_" {
                if category == "settings" {
                    has_global_char_settings = true;
                }
                continue;
            }
            if is_filesystem_artifact(char_name) {
                continue;
            }

            let info =
                char_map
                    .entry(char_name.to_string())
                    .or_insert_with(|| BackupCharacterInfo {
                        name: char_name.to_string(),
                        selected: true,
                        has_logs: false,
                        has_drafts: false,
                        log_file_count: 0,
                        has_settings: false,
                        has_pinned: false,
                        has_eicons: false,
                        has_recents: false,
                        has_hidden: false,
                        has_ads: false,
                    });

            match category {
                "drafts.txt" if sub.is_empty() => info.has_drafts = true,
                "logs" => {
                    let fname = sub.rsplit('/').next().unwrap_or(sub);
                    if !fname.is_empty()
                        && !is_filesystem_artifact(fname)
                        && !fname.ends_with(".idx")
                    {
                        info.has_logs = true;
                        info.log_file_count += 1;
                    }
                }
                "settings" => match sub {
                    "pinned" => info.has_pinned = true,
                    "favoriteEIcons" => info.has_eicons = true,
                    "recentEIcons" => info.has_eicons = true,
                    "recent" | "recentChannels" => info.has_recents = true,
                    "hiddenUsers" => info.has_hidden = true,
                    "ads" => info.has_ads = true,
                    _ if !sub.is_empty() => info.has_settings = true,
                    _ => {}
                },
                "fchat_rs_settings.json" => {
                    // Older Feather builds kept one-time imports in character settings.
                    if let Ok(cs) =
                        serde_json::from_reader::<_, crate::CharacterSettings>(&mut entry)
                    {
                        info.has_drafts |= !cs.imported_drafts.is_empty();
                    }
                    info.has_settings = true;
                    info.has_pinned = true;
                    info.has_eicons = true;
                    info.has_recents = true;
                    info.has_hidden = true;
                    info.has_ads = true;
                }
                _ => {}
            }
        }
    }

    if manifest.is_none()
        && !has_general_settings
        && !has_global_char_settings
        && char_map.is_empty()
    {
        if looks_like_log_viewer {
            return Err(BackupError::LogViewerExportNotSupported);
        }
        return Err(BackupError::NotAHorizonBackup);
    }

    Ok(BackupInspection {
        zip_path: zip_path.to_path_buf(),
        manifest,
        has_general_settings,
        has_global_char_settings,
        characters: char_map.into_values().collect(),
        total_entries,
    })
}

fn merge_log_records(existing: Vec<LogRecord>, incoming: Vec<LogRecord>) -> Vec<LogRecord> {
    // Keep every existing message, even identical messages sent within a second.
    let mut combined = existing;
    let key = |r: &LogRecord| {
        (
            r.time.timestamp(),
            r.msg_type as u8,
            r.sender.clone(),
            r.text.clone(),
        )
    };
    let mut seen: HashSet<_> = combined.iter().map(key).collect();
    combined.extend(incoming.into_iter().filter(|r| seen.insert(key(r))));
    combined.sort_by_key(|r| r.time.timestamp());
    combined
}
