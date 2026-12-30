use crate::app::events::BgResult;
use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::modals::ModalAction;

impl FeatherApp {
    pub(in crate::app) fn sync_log_store(&mut self) {
        let root = self
            .general
            .custom_log_dir
            .as_deref()
            .unwrap_or_else(|| self.settings_store.data_dir());
        if self.log_store.root_dir() == root {
            return;
        }
        self.log_store = fchat_storage::LogStore::new(root);
        for tab in &mut self.tabs {
            if let TabMode::Connected(sess) = &mut tab.mode {
                sess.set_log_store(self.log_store.clone());
            }
        }
        self.invalidate_log_views();
    }

    pub(in crate::app) fn execute_modal_actions(
        &mut self,
        ctx: &egui::Context,
        actions: Vec<ModalAction>,
    ) {
        let tab_id = self.tabs[self.active_tab_idx].id;
        for act in actions {
            match act {
                ModalAction::FetchProfile(name) => self.fetch_profile(name),
                ModalAction::FetchProfileFriends {
                    character_id,
                    request_id,
                } => self.fetch_profile_friends(tab_id, character_id, request_id),
                ModalAction::FetchGuestbook { character_id, page } => {
                    self.fetch_guestbook(tab_id, character_id, page)
                }
                ModalAction::FetchMemo(name) => self.fetch_memo(name),
                ModalAction::OpenProfile(name) => self.open_profile_modal(name),
                ModalAction::OpenUserMenu(name) => self.open_user_menu(ctx, name),
                ModalAction::JoinChannel(ch) => self.join_channel(ch),
                ModalAction::OpenUrl(url) => {
                    let _ = open::that(url);
                }
                ModalAction::OpenMediaLightbox(url) => {
                    self.modals.media_lightbox_url = Some(url);
                    self.modals.media_lightbox_zoom = None;
                }
                ModalAction::ToggleCategory(category, item) => {
                    item.toggle_saved(&mut self.general, &category);
                }
                ModalAction::SaveMosaic(code) => {
                    crate::chat::eicon_picker::save_mosaic(&mut self.general, code);
                }
                ModalAction::TogglePinEIcon { name, global } => self.toggle_pin_eicon(name, global),
                ModalAction::VisualizeMeasurement {
                    label,
                    cm,
                    width_cm,
                    subject,
                    owner,
                    preferred_shape,
                    image_url,
                } => self.visualize_measurement(
                    label,
                    cm,
                    width_cm,
                    subject,
                    owner,
                    preferred_shape,
                    image_url,
                ),
                ModalAction::OpenProfileCompare {
                    character_name,
                    initial_mode,
                } => self.open_profile_compare(character_name, initial_mode),
                ModalAction::OpenVisualiserSnapshot(payload) => {
                    if let Some(snap) =
                        crate::visualiser::share::decode_visualiser_snapshot(&payload)
                    {
                        if self.modals.active != crate::modals::ActiveModal::None
                            && self.modals.active
                                != crate::modals::ActiveModal::VisualizeMeasurement
                        {
                            self.modals.return_to_modal = Some(self.modals.active);
                        }
                        crate::visualiser::share::apply_snapshot_to_state(
                            &mut self.modals.visualize,
                            snap,
                        );
                        self.modals.active = crate::modals::ActiveModal::VisualizeMeasurement;
                    }
                }
                ModalAction::SaveGeneralSettings => self.sync_log_store(),
                ModalAction::ConfirmLogout => self.confirm_logout(),
                ModalAction::ConfirmCloseTab => self.confirm_close_tab(),
                ModalAction::ConfirmQuit => self.shutdown(ctx, super::Shutdown::Quit),
                ModalAction::OpenPath(path) => {
                    let _ = open::that_detached(path);
                }
                #[cfg(windows)]
                ModalAction::LaunchWindowsInstaller => {
                    #[cfg(not(feature = "portable"))]
                    self.shutdown(ctx, super::Shutdown::Install);
                }
                ModalAction::ScanHorizon => self.scan_horizon(None, false),
                ModalAction::PickHorizonFolder => self.pick_path(
                    rfd::AsyncFileDialog::new()
                        .set_title("Choose Horizon’s data folder")
                        .pick_folder(),
                    BgResult::PickedHorizonFolder,
                ),
                ModalAction::ImportHorizon => self.import_horizon(),
                ModalAction::PickBackupFile => {
                    self.pick_path(
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose a backup archive (.zip)")
                            .add_filter("Backup ZIP", &["zip"])
                            .pick_file(),
                        BgResult::PickedBackupFile,
                    );
                }
                ModalAction::PickLogDir => {
                    self.pick_path(
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose Horizon Log Directory")
                            .pick_folder(),
                        BgResult::PickedLogDir,
                    );
                }
                ModalAction::PickFontFile => {
                    self.pick_path(
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose UI Font (.ttf / .otf)")
                            .add_filter("Fonts", &["ttf", "otf"])
                            .pick_file(),
                        BgResult::PickedFontFile,
                    );
                }
                ModalAction::ImportTheme => self.import_theme(),
                ModalAction::ExportTheme => self.export_theme(),
                ModalAction::PickSxcuFile => self.pick_uploader(),
                ModalAction::PickSpellcheckDict => self.pick_spellcheck_dict(),
                ModalAction::TestImageUploader(provider_override) => {
                    self.test_image_uploader(ctx, provider_override)
                }
                ModalAction::PickImageToUpload(conv_key) => {
                    self.pick_image_to_upload(tab_id, conv_key)
                }
                ModalAction::PickEiconMakerInput => {
                    let dialog = rfd::AsyncFileDialog::new()
                        .set_title("Select GIF or Image for Eicon Studio")
                        .add_filter("Supported media", &["gif", "png", "jpg", "jpeg", "webp"])
                        .add_filter("GIF animations", &["gif"])
                        .add_filter("Static images", &["png", "jpg", "jpeg", "webp"]);
                    self.pick_path(dialog.pick_file(), BgResult::PickedEiconMakerInput);
                }
                ModalAction::PickEiconMakerOutputDir => {
                    self.pick_path(
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose Eicon Studio Output Folder")
                            .pick_folder(),
                        BgResult::PickedEiconMakerOutputDir,
                    );
                }
                ModalAction::CheckForUpdates => {
                    self.spawn_update_check(true);
                }
                ModalAction::RefreshSiteCounts => {
                    self.sync_site_counts();
                }
                ModalAction::InspectBackup(path) => self.inspect_backup(path),
                ModalAction::RunBackupImport { path, options } => {
                    self.run_backup_import(path, options)
                }
                ModalAction::RefreshBackupInventory => {
                    self.refresh_backup_inventory();
                }
                ModalAction::PickExportBackupDest(options) => self.pick_export_backup_dest(options),
                ModalAction::PickAutoBackupDir => {
                    self.pick_path(
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose Automated Backup Folder")
                            .pick_folder(),
                        BgResult::PickedAutoBackupDir,
                    );
                }
                ModalAction::RunAutoBackupNow => {
                    self.trigger_auto_backup(true);
                }
                ModalAction::FetchMappings => self.fetch_mappings(),
                ModalAction::SaveMemo {
                    target_name,
                    target_id,
                    note,
                } => self.save_memo(target_name, target_id, note),
                ModalAction::ToggleBookmark { name, add } => {
                    self.toggle_bookmark(tab_id, name, add)
                }
                ModalAction::CharacterFriends {
                    target_name,
                    target_id,
                    change,
                } => self.change_friend(tab_id, target_name, target_id, change),
                ModalAction::SubmitReport {
                    character,
                    report_text,
                    channel,
                    report_user,
                } => self.submit_report(character, report_text, channel, report_user),
            }
        }
    }
}
