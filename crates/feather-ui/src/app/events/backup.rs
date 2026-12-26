use crate::app::events::BgResult;
use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::settings::preferences::Preferences;
use chrono::Local;
use fchat_storage::{
    default_data_dir, import_horizon_backup, inspect_horizon_backup, BackupImportOptions,
    BackupImportReport, BackupInspection, GeneralSettings,
};
use std::path::PathBuf;

pub(super) fn import_conflict<'a>(
    connected: impl Iterator<Item = &'a str>,
    selected: impl Iterator<Item = &'a str> + Clone,
) -> Option<String> {
    for name in connected {
        if selected
            .clone()
            .any(|other| other.eq_ignore_ascii_case(name))
        {
            return Some(format!("Log out of {name} in Feather before importing its history. Then reopen Manage Data and try again."));
        }
    }
    None
}

impl FeatherApp {
    pub(in crate::app) fn inspect_backup_path(&self, path: PathBuf) {
        self.spawn_blocking_result(move || {
            let res = inspect_horizon_backup(&path).map_err(|e| e.to_string());
            BgResult::BackupInspected(res)
        });
    }

    fn flush_chat_drafts(&mut self) {
        for tab in &mut self.tabs {
            if let TabMode::Connected(session) = &mut tab.mode {
                session.flush_drafts();
            }
        }
    }

    pub(in crate::app) fn refresh_backup_inventory(&mut self) {
        self.flush_chat_drafts();
        let settings_store = self.settings_store.clone();
        let log_store = self.log_store.clone();
        let backup_dir = self
            .general
            .auto_backup
            .backup_dir
            .clone()
            .unwrap_or_else(|| default_data_dir().join("backups"));
        self.spawn_blocking_result(move || {
            let inventory = fchat_storage::inspect_local_backup_data(&settings_store, &log_store);
            let existing_backups = fchat_storage::list_existing_backups(&backup_dir);
            BgResult::BackupInventoryLoaded {
                inventory,
                existing_backups,
            }
        });
    }

    pub(in crate::app) fn trigger_auto_backup(&mut self, manual: bool) {
        if self.modals.auto_backup_in_progress || self.modals.importing_data() {
            return;
        }
        self.flush_chat_drafts();
        self.modals.auto_backup_in_progress = true;
        if manual {
            self.modals.auto_backup_status = None;
        }
        let settings_store = self.settings_store.clone();
        let log_store = self.log_store.clone();
        let general_clone = self.general.clone();
        let backup_dir = self
            .general
            .auto_backup
            .backup_dir
            .clone()
            .unwrap_or_else(|| default_data_dir().join("backups"));
        self.spawn_blocking_result(move || {
            let result = fchat_storage::run_auto_backup(
                &settings_store,
                &log_store,
                &general_clone,
                &backup_dir,
            )
            .map_err(|e| e.to_string());
            BgResult::AutoBackupFinished { result, manual }
        });
    }

    pub(super) fn picked_backup_file(&mut self, path: PathBuf) {
        self.modals.backup_path_input = path.to_string_lossy().into_owned();
        self.modals.backup_report = None;
        self.modals.backup_error = None;
        self.inspect_backup_path(path);
    }

    pub(super) fn backup_inventory_loaded(
        &mut self,
        inventory: fchat_storage::LocalBackupInventory,
        existing_backups: Vec<fchat_storage::BackupArchiveEntry>,
    ) {
        if self.modals.export_options.is_none() {
            self.modals.export_options = Some(
                fchat_storage::BackupExportOptions::all_from_inventory(&inventory),
            );
        }
        self.modals.local_backup_inventory = Some(inventory);
        self.modals.existing_backups = existing_backups;
    }

    pub(super) fn picked_export_backup_dest(
        &mut self,
        path: PathBuf,
        options: fchat_storage::BackupExportOptions,
    ) {
        if self.modals.importing_data() {
            self.modals.export_error =
                Some("Wait for the import to finish before exporting.".into());
            return;
        }
        self.flush_chat_drafts();
        self.modals.export_in_progress = true;
        self.modals.export_error = None;
        self.modals.export_report = None;
        let log_store = self.log_store.clone();
        let settings_store = self.settings_store.clone();
        let general_clone = self.general.clone();
        self.spawn_blocking_result(move || {
            let result = fchat_storage::export_backup(
                &path,
                &options,
                &log_store,
                &settings_store,
                &general_clone,
            )
            .map_err(|e| e.to_string());
            BgResult::BackupExported(result)
        });
    }

    pub(super) fn backup_exported(
        &mut self,
        res: Result<fchat_storage::BackupExportReport, String>,
    ) {
        self.modals.export_in_progress = false;
        match res {
            Ok(rep) => {
                self.modals.export_report = Some(rep);
                self.modals.export_error = None;
                self.refresh_backup_inventory();
            }
            Err(err) => {
                self.modals.export_error = Some(err);
            }
        }
    }

    pub(super) fn picked_auto_backup_dir(&mut self, dir: PathBuf) {
        self.general.auto_backup.backup_dir = Some(dir);
        self.refresh_backup_inventory();
    }

    pub(super) fn auto_backup_finished(
        &mut self,
        result: Result<fchat_storage::BackupExportReport, String>,
        manual: bool,
    ) {
        self.modals.auto_backup_in_progress = false;
        match result {
            Ok(rep) => {
                self.general.auto_backup.last_backup_unix = Some(chrono::Utc::now().timestamp());
                if manual {
                    self.modals.auto_backup_status = Some((
                        format!(
                            "Backup saved: {}",
                            rep.zip_path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("backup.zip")
                        ),
                        false,
                    ));
                }
                self.refresh_backup_inventory();
            }
            Err(err) => {
                if manual {
                    self.modals.auto_backup_status = Some((format!("Backup failed: {err}"), true));
                }
            }
        }
    }

    pub(super) fn backup_inspected(&mut self, res: Result<BackupInspection, String>) {
        match res {
            Ok(insp) => {
                let opts = BackupImportOptions::all_from_inspection(&insp);
                self.modals.backup_inspection = Some(insp);
                self.modals.backup_options = Some(opts);
                self.modals.backup_error = None;
            }
            Err(err) => {
                self.modals.backup_inspection = None;
                self.modals.backup_options = None;
                self.modals.backup_error = Some(err);
            }
        }
    }

    pub(super) fn backup_imported(
        &mut self,
        result: Result<BackupImportReport, String>,
        updated_general: GeneralSettings,
    ) {
        self.modals.backup_in_progress = false;
        match result {
            Ok(rep) => {
                if rep.general_settings_imported {
                    self.general = Preferences::new(updated_general);
                    self.sync_log_store();
                }
                self.modals.backup_report = Some(rep);
                self.modals.backup_error = None;
                // Refresh LogViewer cache so newly imported logs appear immediately
                self.invalidate_log_views();
                // Reload active character settings in any connected tabs
                for tab in &mut self.tabs {
                    if let TabMode::Connected(sess) = &mut tab.mode {
                        sess.char_settings =
                            self.settings_store.load_character(&sess.own_character);
                        sess.flush_drafts();
                        sess.reload_drafts();
                    }
                }
                self.modals.export_options = None;
                self.refresh_backup_inventory();
            }
            Err(err) => {
                self.modals.backup_error = Some(err);
            }
        }
    }

    pub(super) fn inspect_backup(&mut self, path: PathBuf) {
        self.modals.backup_report = None;
        self.modals.backup_error = None;
        self.inspect_backup_path(path);
    }

    pub(super) fn run_backup_import(&mut self, path: PathBuf, options: BackupImportOptions) {
        if self.modals.importing_data()
            || self.modals.export_in_progress
            || self.modals.auto_backup_in_progress
        {
            self.modals.backup_error =
                Some("Wait for the current backup or import to finish.".into());
            return;
        }
        self.modals.backup_report = None;
        if options.include_logs {
            if let Some(message) = import_conflict(
                self.tabs.iter().filter_map(|tab| tab.connected_character()),
                options.selected_characters.iter().map(String::as_str),
            ) {
                self.modals.backup_error = Some(message);
                return;
            }
        }
        self.flush_chat_drafts();
        self.modals.backup_in_progress = true;
        self.modals.backup_error = None;
        let log_store = self.log_store.clone();
        let settings_store = self.settings_store.clone();
        let mut general_clone = self.general.clone();
        self.spawn_blocking_result(move || {
            let result = import_horizon_backup(
                &path,
                &options,
                &log_store,
                &settings_store,
                &mut general_clone,
            )
            .map_err(|e| e.to_string());
            BgResult::BackupImported {
                result,
                updated_general: general_clone,
            }
        });
    }

    pub(super) fn pick_export_backup_dest(&mut self, options: fchat_storage::BackupExportOptions) {
        self.pick_path(
            rfd::AsyncFileDialog::new()
                .set_title("Save Feather Backup Archive (.zip)")
                .set_file_name(format!(
                    "feather-backup-{}.zip",
                    Local::now().format("%Y-%m-%d")
                ))
                .add_filter("Feather Backup ZIP", &["zip"])
                .save_file(),
            move |path| BgResult::PickedExportBackupDest { path, options },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_checks_all_tabs_but_only_selected_characters() {
        let connected = ["Alice", "Bob"];
        assert!(import_conflict(connected.into_iter(), ["Carol"].into_iter()).is_none());
        assert!(
            import_conflict(connected.into_iter(), ["Carol", "bob"].into_iter())
                .unwrap()
                .contains("Bob")
        );
    }
}
