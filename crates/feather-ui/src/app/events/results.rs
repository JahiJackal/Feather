use crate::app::FeatherApp;
use fchat_protocol::{CharacterProfile, EIconIndexData, MappingList};
use fchat_storage::{BackupImportReport, BackupInspection, GeneralSettings};
use std::path::PathBuf;

pub(in crate::app) enum BgResult {
    LoginOk {
        tab_id: usize,
        account: String,
        password: String,
        host: String,
        characters: Vec<(String, u64)>,
        default_character: Option<String>,
    },
    LoginErr {
        tab_id: usize,
        error: String,
    },
    ProfileOk(CharacterProfile),
    ProfileErr {
        name: String,
        error: String,
    },
    ProfileFriendsLoaded {
        tab_id: usize,
        request_id: uuid::Uuid,
        result: Result<Vec<String>, String>,
    },
    BookmarkResult {
        tab_id: usize,
        name: String,
        add: bool,
        result: Result<(), String>,
    },
    GuestbookLoaded {
        tab_id: usize,
        character_id: u64,
        page: u32,
        result: Result<fchat_protocol::GuestbookPage, String>,
    },
    MemoOk {
        tab_id: usize,
        name: String,
        target_id: u64,
        note: String,
    },
    MemoErr {
        tab_id: usize,
        name: String,
        error: String,
    },
    MappingsOk(MappingList),
    EIconIndexOk(EIconIndexData),
    EIconIndexErr,
    ReportSubmitted {
        tab_id: usize,
        log_id: Option<u64>,
        report_text: String,
        channel: String,
    },
    PickedHorizonFolder(PathBuf),
    HorizonScanned {
        welcome: bool,
        sources: Result<Vec<fchat_storage::HorizonSource>, String>,
    },
    HorizonProgress(usize),
    HorizonImported(Result<BackupImportReport, String>, GeneralSettings),
    PickedBackupFile(PathBuf),
    PickedLogDir(PathBuf),
    PickedFontFile(PathBuf),
    PickedEiconMakerInput(PathBuf),
    PickedEiconMakerOutputDir(PathBuf),
    ThemeImported(Option<Result<fchat_storage::CustomTheme, String>>),
    ThemeExported(Option<Result<String, String>>),
    UploaderImported(Result<fchat_storage::ShareXUploaderConfig, String>),
    ImportedSpellcheckDict(Result<fchat_storage::SpellcheckLanguage, String>),
    BackupInventoryLoaded {
        inventory: fchat_storage::LocalBackupInventory,
        existing_backups: Vec<fchat_storage::BackupArchiveEntry>,
    },
    PickedExportBackupDest {
        path: PathBuf,
        options: fchat_storage::BackupExportOptions,
    },
    BackupExported(Result<fchat_storage::BackupExportReport, String>),
    PickedAutoBackupDir(PathBuf),
    AutoBackupFinished {
        result: Result<fchat_storage::BackupExportReport, String>,
        manual: bool,
    },
    UploadPicked {
        tab_id: usize,
        conv_key: String,
        file: PathBuf,
        settings: Box<fchat_storage::ImageUploaderSettings>,
    },
    BackupInspected(Result<BackupInspection, String>),
    BackupImported {
        result: Result<BackupImportReport, String>,
        updated_general: GeneralSettings,
    },
    CharacterFriendsLoaded {
        tab_id: usize,
        target_name: String,
        target_id: u64,
        status_msg: Option<String>,
        result: Result<(fchat_protocol::CharacterFriendsData, Vec<(String, u64)>), String>,
    },
    UpdateCheckDone {
        manual: bool,
        result: Result<Option<crate::updater::ReleaseInfo>, String>,
    },
    UpdateInstallProgress(crate::updater::UpdateInstallPhase),
    SiteCountsLoaded(Result<fchat_protocol::SiteNoteCounts, String>),
}

impl FeatherApp {
    pub(in crate::app) fn poll_background(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.bg_rx.try_recv() {
            match msg {
                BgResult::LoginOk {
                    tab_id,
                    account,
                    password,
                    host,
                    characters,
                    default_character,
                } => self.login_ok(
                    tab_id,
                    account,
                    password,
                    host,
                    characters,
                    default_character,
                ),
                BgResult::LoginErr { tab_id, error } => self.login_err(tab_id, error),
                BgResult::ProfileOk(prof) => self.profile_ok(prof),
                BgResult::ProfileErr { name, error } => self.profile_err(name, error),
                BgResult::ProfileFriendsLoaded {
                    tab_id,
                    request_id,
                    result,
                } => {
                    if let Some(dialogs) = crate::app::tabs::AppTab::dialogs_for(
                        &mut self.tabs,
                        &mut self.modals.character,
                        tab_id,
                    ) {
                        dialogs.profile_friends.complete(request_id, result);
                    }
                }
                BgResult::BookmarkResult {
                    tab_id,
                    name,
                    add,
                    result,
                } => self.bookmark_result(tab_id, name, add, result),
                BgResult::GuestbookLoaded {
                    tab_id,
                    character_id,
                    page,
                    result,
                } => self.guestbook_loaded(tab_id, character_id, page, result),
                BgResult::MemoOk {
                    tab_id,
                    name,
                    target_id,
                    note,
                } => self.memo_ok(tab_id, name, target_id, note),
                BgResult::MemoErr {
                    tab_id,
                    name,
                    error,
                } => self.memo_err(tab_id, name, error),
                BgResult::MappingsOk(map) => self.mappings_ok(map),
                BgResult::EIconIndexOk(data) => self.eicon_index_ok(data),
                BgResult::EIconIndexErr => self.eicon_index_err(),
                BgResult::ReportSubmitted {
                    tab_id,
                    log_id,
                    report_text,
                    channel,
                } => self.report_submitted(tab_id, log_id, report_text, channel),
                BgResult::PickedHorizonFolder(path) => self.scan_horizon(Some(path), false),
                BgResult::HorizonScanned { welcome, sources } => {
                    self.horizon_scanned(welcome, sources)
                }
                BgResult::HorizonProgress(done) => self.modals.horizon.progress = Some(done),
                BgResult::HorizonImported(result, general) => {
                    self.horizon_imported(result, general)
                }
                BgResult::PickedBackupFile(path) => self.picked_backup_file(path),
                BgResult::PickedLogDir(path) => {
                    self.modals.custom_log_dir_buf = path.to_string_lossy().into_owned();
                }
                BgResult::PickedFontFile(path) => {
                    self.general.custom_font_path = Some(path);
                }
                BgResult::PickedEiconMakerInput(path) => {
                    self.modals.eicon_maker.set_input_path(path);
                }
                BgResult::PickedEiconMakerOutputDir(dir) => {
                    self.modals.eicon_maker.set_output_dir(dir);
                }
                BgResult::ThemeImported(result) => {
                    self.modals.theme_editor.imported(&mut self.general, result);
                    ctx.request_repaint();
                }
                BgResult::ThemeExported(result) => self.modals.theme_editor.finished(result),
                BgResult::UploaderImported(result) => self.uploader_imported(result),
                BgResult::ImportedSpellcheckDict(res) => self.imported_spellcheck_dict(ctx, res),
                BgResult::BackupInventoryLoaded {
                    inventory,
                    existing_backups,
                } => self.backup_inventory_loaded(inventory, existing_backups),
                BgResult::PickedExportBackupDest { path, options } => {
                    self.picked_export_backup_dest(path, options)
                }
                BgResult::BackupExported(res) => self.backup_exported(res),
                BgResult::PickedAutoBackupDir(dir) => self.picked_auto_backup_dir(dir),
                BgResult::AutoBackupFinished { result, manual } => {
                    self.auto_backup_finished(result, manual)
                }
                BgResult::UploadPicked {
                    tab_id,
                    conv_key,
                    file,
                    settings,
                } => self.upload_picked(ctx, tab_id, conv_key, file, *settings),
                BgResult::BackupInspected(res) => self.backup_inspected(res),
                BgResult::BackupImported {
                    result,
                    updated_general,
                } => self.backup_imported(result, updated_general),
                BgResult::CharacterFriendsLoaded {
                    tab_id,
                    target_name,
                    target_id,
                    status_msg,
                    result,
                } => self.character_friends_loaded(
                    tab_id,
                    target_name,
                    target_id,
                    status_msg,
                    result,
                ),
                BgResult::UpdateCheckDone { manual, result } => {
                    self.update_check_done(manual, result)
                }
                BgResult::UpdateInstallProgress(phase) => self.update_install_progress(phase),
                BgResult::SiteCountsLoaded(res) => self.site_counts_loaded(res),
            }
        }
    }
}
