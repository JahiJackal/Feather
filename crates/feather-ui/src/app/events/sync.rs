use crate::app::events::BgResult;
use crate::app::tabs::TabMode;
use crate::app::{
    FeatherApp, EICON_REFRESH_INTERVAL, EICON_RETRY_INTERVAL_CACHED, EICON_RETRY_INTERVAL_EMPTY,
};
use fchat_protocol::{EIconIndexData, MappingList};
use std::time::{Duration, Instant};

impl FeatherApp {
    pub(in crate::app) fn fetch_mappings(&self) {
        let api = self.api.clone();
        self.spawn_optional(
            async move { api.get_mapping_list().await.ok().map(BgResult::MappingsOk) },
        );
    }

    pub(in crate::app) fn sync_eicon_index(&mut self) {
        if self.eicon_syncing {
            return;
        }
        self.eicon_syncing = true;
        let api = self.api.clone();
        let store = self.settings_store.clone();
        let existing = self.eicon_index.clone();
        let since_ts = self.eicon_as_of;
        self.spawn_result(async move {
            match api.sync_eicon_index(existing, since_ts).await {
                Ok(data) => {
                    store.save_eicon_cache(data.as_of, &data.names);
                    BgResult::EIconIndexOk(data)
                }
                Err(e) => {
                    tracing::warn!("Failed to sync eicon index: {e}");
                    BgResult::EIconIndexErr
                }
            }
        });
    }

    pub(in crate::app) fn sync_site_counts(&mut self) {
        if self.site_counts_syncing {
            return;
        }
        let Some((account, password)) = self.active_credentials() else {
            return;
        };
        self.site_counts_syncing = true;
        self.spawn_result(async move {
            let res = fchat_protocol::fetch_site_note_counts(&account, &password)
                .await
                .map_err(|e| e.to_string());
            BgResult::SiteCountsLoaded(res)
        });
    }

    pub(in crate::app) fn spawn_update_check(&mut self, manual: bool) {
        self.spawn_update_check_ex(manual, false);
    }

    pub(in crate::app) fn spawn_update_check_ex(&mut self, manual: bool, ignore_version: bool) {
        if self.modals.update_checker.checking {
            return;
        }
        self.modals.update_checker.checking = true;
        self.modals.update_checker.last_checked = Some(Instant::now());
        if manual {
            self.modals.update_checker.manual_status = None;
        }
        self.spawn_result(async move {
            let res =
                crate::updater::check_latest_github_release_with_options(ignore_version).await;
            BgResult::UpdateCheckDone {
                manual,
                result: res,
            }
        });
    }

    pub(super) fn mappings_ok(&mut self, map: MappingList) {
        self.profiles.clear_matches();
        if self.general.matching.enabled {
            self.rt
                .spawn_blocking(fchat_core::matching::prepare_species);
        }
        self.mappings = Some(map);
    }

    pub(super) fn eicon_index_ok(&mut self, data: EIconIndexData) {
        // Cached picker results reference positions in the previous index.
        for dialogs in self.all_dialogs_mut() {
            dialogs.eicon_search = Default::default();
        }
        self.eicon_index = data.names;
        self.eicon_as_of = data.as_of;
        self.eicon_syncing = false;
        self.eicon_next_sync = Some(Instant::now() + EICON_REFRESH_INTERVAL);
    }

    pub(super) fn eicon_index_err(&mut self) {
        self.eicon_syncing = false;
        let retry = if self.eicon_index.is_empty() {
            EICON_RETRY_INTERVAL_EMPTY
        } else {
            EICON_RETRY_INTERVAL_CACHED
        };
        self.eicon_next_sync = Some(Instant::now() + retry);
    }

    pub(super) fn update_check_done(
        &mut self,
        manual: bool,
        result: Result<Option<crate::updater::ReleaseInfo>, String>,
    ) {
        self.modals.update_checker.checking = false;
        self.modals.update_checker.last_checked = Some(Instant::now());
        match result {
            Ok(Some(rel)) => {
                let tag = rel.tag_name.clone();
                self.modals.update_checker.available = Some(rel);
                let skipped = !manual
                    && self.general.dismissed_update_version.as_deref() == Some(tag.as_str());
                if !skipped {
                    self.modals.update_checker.modal_open = true;
                    if self.general.desktop_notifications {
                        let _ = notify_rust::Notification::new()
                            .summary("Feather Update Available")
                            .body(&format!(
                                "{tag} is now available on GitHub! Click to view the changelog."
                            ))
                            .show();
                    }
                }
                if manual {
                    self.modals.update_checker.manual_status =
                        Some((format!("Update {tag} available!"), false));
                }
            }
            Ok(None) => {
                if manual {
                    self.modals.update_checker.manual_status = Some((
                        format!("You're up to date (v{}).", fchat_protocol::CLIENT_VERSION),
                        false,
                    ));
                }
            }
            Err(err) => {
                if manual {
                    self.modals.update_checker.manual_status = Some((err, true));
                }
            }
        }
    }

    pub(super) fn update_install_progress(&mut self, phase: crate::updater::UpdateInstallPhase) {
        self.modals.update_checker.install_phase = phase;
    }

    pub(super) fn site_counts_loaded(
        &mut self,
        res: Result<fchat_protocol::SiteNoteCounts, String>,
    ) {
        self.site_counts_syncing = false;
        // Refresh every 15 minutes (matching Horizon's NoteChecker CHECK_FREQUENCY)
        self.site_counts_next_sync = Some(Instant::now() + Duration::from_secs(15 * 60));
        if let Ok(counts) = res {
            self.last_site_counts = Some(counts);
            for tab in &mut self.tabs {
                if let TabMode::Connected(sess) = &mut tab.mode {
                    sess.unread_notifications_count = counts.unread_messages;
                    sess.unread_notes_count = counts.unread_notes;
                }
            }
        }
    }

    pub(super) fn toggle_pin_eicon(&mut self, name: String, global: bool) {
        let trimmed = name.trim().to_string();
        if !trimmed.is_empty() {
            if global {
                if let Some(pos) = self
                    .general
                    .pinned_eicons
                    .iter()
                    .position(|p| p.eq_ignore_ascii_case(&trimmed))
                {
                    self.general.pinned_eicons.remove(pos);
                } else {
                    self.general.pinned_eicons.push(trimmed);
                }
            } else if let Some(TabMode::Connected(sess)) =
                self.tabs.get_mut(self.active_tab_idx).map(|t| &mut t.mode)
            {
                if let Some(pos) = sess
                    .char_settings
                    .favorite_eicons
                    .iter()
                    .position(|p| p.eq_ignore_ascii_case(&trimmed))
                {
                    sess.char_settings.favorite_eicons.remove(pos);
                } else {
                    sess.char_settings.favorite_eicons.push(trimmed);
                }
                sess.save_char_settings();
            }
        }
    }
}
