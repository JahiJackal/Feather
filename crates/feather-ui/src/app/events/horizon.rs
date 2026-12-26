use super::BgResult;
use crate::app::{tabs::TabMode, FeatherApp};
use crate::modals::ActiveModal;
use crate::settings::preferences::Preferences;
use fchat_storage::{BackupImportReport, GeneralSettings, HorizonSource};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

impl FeatherApp {
    pub(in crate::app) fn scan_horizon(&mut self, folder: Option<PathBuf>, welcome: bool) {
        let state = &mut self.modals.horizon;
        if state.scanning || state.running() {
            return;
        }
        state.scanning = true;
        state.report = None;
        state.error = None;
        self.spawn_blocking_result(move || {
            let sources = match folder {
                Some(path) => fchat_storage::inspect_horizon_folder(&path)
                    .map(|src| vec![src])
                    .map_err(|e| e.to_string()),
                None => Ok(fchat_storage::discover_horizon_sources()),
            };
            BgResult::HorizonScanned { welcome, sources }
        });
    }

    pub(super) fn horizon_scanned(
        &mut self,
        welcome: bool,
        result: Result<Vec<HorizonSource>, String>,
    ) {
        let state = &mut self.modals.horizon;
        state.scanning = false;
        state.selected = 0;
        state.sources.clear();
        match result {
            Ok(sources) => state.sources = sources.into_iter().map(Arc::new).collect(),
            Err(err) => state.error = Some(err),
        }
        if welcome
            && !state.sources.is_empty()
            && self.modals.active == ActiveModal::None
            && matches!(&self.tabs[self.active_tab_idx].mode,TabMode::Login(form) if !form.logging_in)
        {
            self.modals.horizon.welcome = true;
            self.modals.backup_inventory_loaded = true;
            self.modals.backup_tab = 0;
            self.modals.active = ActiveModal::ImportBackup;
        }
    }

    pub(super) fn import_horizon(&mut self) {
        if self.modals.backup_in_progress
            || self.modals.export_in_progress
            || self.modals.auto_backup_in_progress
        {
            return;
        }
        let state = &mut self.modals.horizon;
        if state.running() || state.scanning {
            return;
        }
        let Some(source) = state.sources.get(state.selected).cloned() else {
            return;
        };
        if let Some(name) = self
            .tabs
            .iter()
            .filter_map(|tab| tab.connected_character())
            .find(|name| {
                source
                    .characters
                    .iter()
                    .any(|c| c.name.eq_ignore_ascii_case(name))
            })
        {
            state.error = Some(format!(
                "Log out of {name} in Feather so new messages don’t arrive during the copy. Then reopen Manage Data and choose Import from Horizon."
            ));
            return;
        }
        state.progress = Some(0);
        state.report = None;
        state.error = None;
        let logs = self.log_store.clone();
        let settings = self.settings_store.clone();
        let mut general = self.general.clone();
        let tx = self.bg_tx.clone();
        self.spawn_blocking_result(move || {
            let mut last = Instant::now();
            let result = fchat_storage::import_horizon_folder(
                &source,
                &logs,
                &settings,
                &mut general,
                |done| {
                    if last.elapsed() >= Duration::from_millis(100) {
                        tx.send(BgResult::HorizonProgress(done));
                        last = Instant::now();
                    }
                },
            )
            .map_err(|e| e.to_string());
            BgResult::HorizonImported(result, general)
        });
    }

    pub(super) fn horizon_imported(
        &mut self,
        result: Result<BackupImportReport, String>,
        general: GeneralSettings,
    ) {
        self.modals.horizon.progress = None;
        match result {
            Ok(report) => {
                if report.general_settings_imported {
                    if let TabMode::Login(form) = &mut self.tabs[self.active_tab_idx].mode {
                        if form.account.is_empty() && form.password.is_empty() && !form.logging_in {
                            form.account.clone_from(&general.account);
                        }
                    }
                    self.general = Preferences::new(general);
                }
                self.modals.horizon.sources.clear();
                self.modals.horizon.report = Some(report);
                self.invalidate_log_views();
                self.modals.export_options = None;
                self.refresh_backup_inventory();
            }
            Err(err) => self.modals.horizon.error = Some(err),
        }
    }
}
