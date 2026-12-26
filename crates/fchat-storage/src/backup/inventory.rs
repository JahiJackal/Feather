use super::*;

// ─── Export & Automated Backup Engine ───────────────────────────────────────

#[derive(Debug, Clone)]
pub struct LocalCharacterBackupInfo {
    pub name: String,
    pub has_settings: bool,
    pub has_drafts: bool,
    pub log_file_count: usize,
    pub log_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LocalBackupInventory {
    pub characters: Vec<LocalCharacterBackupInfo>,
    pub total_log_files: usize,
    pub total_log_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct BackupExportOptions {
    pub selected_characters: HashSet<String>,
    pub include_general_settings: bool,
    pub include_logs: bool,
    pub include_drafts: bool,
    pub include_character_settings: bool,
}

impl BackupExportOptions {
    pub fn all_from_inventory(inv: &LocalBackupInventory) -> Self {
        Self {
            selected_characters: inv.characters.iter().map(|c| c.name.clone()).collect(),
            include_general_settings: true,
            include_logs: true,
            include_drafts: true,
            include_character_settings: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BackupExportReport {
    pub zip_path: PathBuf,
    pub characters_exported: usize,
    pub log_files_exported: usize,
    pub total_files: usize,
    pub archive_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct BackupArchiveEntry {
    pub filename: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_unix: i64,
}

fn is_non_character_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "cache" | "backups" | "dictionaries" | "logs" | "tmp" | "_"
    ) || name.starts_with('.')
}

/// Scan local `SettingsStore` and `LogStore` directories to build an export inventory.
pub fn inspect_local_backup_data(
    settings_store: &SettingsStore,
    log_store: &LogStore,
) -> LocalBackupInventory {
    let mut map: BTreeMap<String, LocalCharacterBackupInfo> = BTreeMap::new();

    // 1. Scan settings directories
    if let Ok(entries) = std::fs::read_dir(settings_store.data_dir()) {
        for entry in entries.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_non_character_dir(&name) {
                continue;
            }
            let has_settings = entry.path().join("character_settings.json").is_file();
            let has_drafts = entry.path().join("drafts.txt").is_file();
            if has_settings || has_drafts {
                let info = map
                    .entry(name.clone())
                    .or_insert_with(|| LocalCharacterBackupInfo {
                        name,
                        has_settings: false,
                        has_drafts: false,
                        log_file_count: 0,
                        log_bytes: 0,
                    });
                info.has_settings = has_settings;
                info.has_drafts = has_drafts;
            }
        }
    }

    // 2. Scan log directories
    if let Ok(entries) = std::fs::read_dir(log_store.root_dir()) {
        for entry in entries.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_non_character_dir(&name) {
                continue;
            }
            let logs_dir = entry.path().join("logs");
            if !logs_dir.is_dir() {
                continue;
            }
            let mut count = 0usize;
            let mut bytes = 0u64;
            if let Ok(files) = std::fs::read_dir(&logs_dir) {
                for f in files.flatten() {
                    let p = f.path();
                    if !p.is_file() {
                        continue;
                    }
                    let fname = f.file_name().to_string_lossy().into_owned();
                    if is_filesystem_artifact(&fname) {
                        continue;
                    }
                    let sz = f.metadata().map(|m| m.len()).unwrap_or(0);
                    bytes = bytes.saturating_add(sz);
                    if !fname.ends_with(".idx") {
                        count += 1;
                    }
                }
            }
            if count > 0 {
                let info = map
                    .entry(name.clone())
                    .or_insert_with(|| LocalCharacterBackupInfo {
                        name,
                        has_settings: false,
                        has_drafts: false,
                        log_file_count: 0,
                        log_bytes: 0,
                    });
                info.log_file_count += count;
                info.log_bytes = info.log_bytes.saturating_add(bytes);
            }
        }
    }

    let mut inv = LocalBackupInventory::default();
    for info in map.into_values() {
        inv.total_log_files += info.log_file_count;
        inv.total_log_bytes = inv.total_log_bytes.saturating_add(info.log_bytes);
        inv.characters.push(info);
    }
    inv
}
