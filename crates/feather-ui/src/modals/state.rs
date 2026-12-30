use crate::fonts::SystemFont;
use crate::modals::ActiveModal;
use fchat_protocol::Status;
use fchat_storage::{
    BackupArchiveEntry, BackupExportOptions, BackupExportReport, BackupImportOptions,
    BackupImportReport, BackupInspection, LocalBackupInventory,
};
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Default)]
pub struct ModalStates {
    pub character: CharacterDialogs,
    // Settings
    pub settings_tab: usize,
    pub settings_search: String,
    pub settings_search_focus_req: bool,
    pub settings_search_target: Option<&'static str>,
    pub theme_editor: crate::settings::theme::ThemeEditor,
    pub hl_words_buf: String,
    pub hl_users_buf: String,
    pub disallowed_tags_buf: String,
    pub custom_log_dir_buf: String,
    pub detected_horizon_dirs: Vec<PathBuf>,
    pub font_search: String,
    pub show_all_fonts: bool,
    pub system_fonts: Vec<SystemFont>,
    pub font_error: Option<String>,
    pub sxcu_paste_buf: String,
    pub sxcu_status: Option<(String, bool)>,
    pub spellcheck_status: Option<(String, bool)>,
    pub uploader_test_busy: bool,
    pub uploader_test_result: Option<Result<String, String>>,
    #[cfg(windows)]
    pub windows_install_info: Option<crate::settings::installation::WindowsInstallInfo>,

    // Import, Export & Automated Backups modal
    pub horizon: crate::backup_modal::HorizonImport,
    pub backup_tab: usize, // Horizon, restore ZIP, export ZIP, automatic backups
    pub backup_inventory_loaded: bool,
    pub backup_path_input: String,
    pub backup_inspection: Option<BackupInspection>,
    pub backup_options: Option<BackupImportOptions>,
    pub backup_error: Option<String>,
    pub backup_in_progress: bool,
    pub backup_report: Option<BackupImportReport>,
    pub local_backup_inventory: Option<LocalBackupInventory>,
    pub export_options: Option<BackupExportOptions>,
    pub export_in_progress: bool,
    pub export_report: Option<BackupExportReport>,
    pub export_error: Option<String>,
    pub auto_backup_in_progress: bool,
    pub auto_backup_status: Option<(String, bool)>,
    pub existing_backups: Vec<BackupArchiveEntry>,

    pub update_checker: crate::updater::UpdateCheckerState,
    pub eicon_maker: crate::eicon_maker::EiconMakerState,
    pub bbcode_editor: crate::bbcode_editor::BbcodeEditorState,
}

impl std::ops::Deref for ModalStates {
    type Target = CharacterDialogs;
    fn deref(&self) -> &Self::Target {
        &self.character
    }
}
impl std::ops::DerefMut for ModalStates {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.character
    }
}

#[derive(Default)]
pub struct CharacterDialogs {
    pub tab_id: usize,
    pub active: ActiveModal,
    /// Optional modal to keep rendered underneath and return to when closing ProfileViewer / UserMenu
    /// (e.g. keeps Character Search open behind a profile opened from search results).
    pub return_to_modal: Option<ActiveModal>,
    /// Pending character-tab close awaiting confirmation: `(tab_id, tab_title)`.
    pub pending_close_tab: Option<(usize, String)>,

    // Channel browser
    pub chan_tab_private: bool,
    pub chan_filter: String,
    pub chan_next_refresh: Option<std::time::Instant>,
    pub new_room_name: String,

    // Character search
    pub search_genders: HashSet<String>,
    pub search_orientations: HashSet<String>,
    pub search_languages: HashSet<String>,
    pub search_furryprefs: HashSet<String>,
    pub search_roles: HashSet<String>,
    pub search_positions: HashSet<String>,
    pub search_kink_query: String,
    pub search_selected_kinks: Vec<(u64, String)>,
    pub search_filter_queries: [String; 6],
    pub search_show_results: bool,
    pub search_show_history: bool,
    pub search_results_filter: String,
    pub search_looking_only: bool,
    pub search_mappings_requested: bool,

    pub fpm_ui: crate::settings::fpm_tab::FpmSettingsUiState,

    // Profile viewer
    pub profile_target: String,
    pub profile_history: Vec<String>,
    pub profile_history_idx: usize,
    pub profile_tab: usize, // 0=Overview, 1=Info, 2=Images, 3=Guestbook, 4=Friends
    pub profile_friends: crate::profile::viewer::friends::FriendsState,
    pub profile_guestbook: crate::guestbook_tab::ProfileGuestbookState,
    pub profile_memo_draft: String,
    pub profile_memo_loaded_for: String,
    pub expanded_kinks: HashSet<String>,
    pub expand_all_kinks: bool,
    pub compare_kinks: bool,
    pub gallery_lightbox_idx: Option<usize>,
    pub gallery_lightbox_zoom: Option<f32>,
    pub gallery_selected_tab: Option<crate::profile::gallery_tabs::SelectedGallery>,
    pub gallery_tab_for_char: String,
    /// Standalone media lightbox (opened when clicking an inline DM embed or profile inline image).
    pub media_lightbox_url: Option<String>,
    pub media_lightbox_zoom: Option<f32>,
    /// Inline friend-request status message for the currently open profile: `(target_low, msg, is_error)`.
    pub profile_friend_status: Option<(String, String, bool)>,
    /// Multi-character Friend Management modal state.
    pub friend_modal: crate::friend_modal::FriendModalState,
    /// GitHub Releases update checker state.
    // Log viewer
    pub log_viewer: crate::log_viewer::LogViewerState,

    // Status switcher
    pub status_draft: Status,
    pub status_toolbar: crate::bbcode::editor::Toolbar,
    pub status_msg_draft: String,

    // Quick jump
    pub quick_jump_query: String,
    pub quick_jump_focus_req: bool,

    // Ad center / launcher
    pub ad_edit_id: Option<String>,
    pub ad_edit_tags: String,
    pub ad_toolbar: crate::bbcode::editor::Toolbar,
    pub ad_edit_content: String,
    pub launcher_campaign_id: Option<String>,
    pub launcher_name: String,
    pub launcher_use_specific_ads: bool,
    pub launcher_ad_ids: HashSet<String>,
    pub launcher_tags: HashSet<String>,
    pub launcher_channels: HashSet<String>,
    pub launcher_random: bool,
    pub launcher_timeout_mins: u64,
    pub launcher_interval_mins: u64,
    pub launcher_error: Option<String>,
    pub launcher_notice: Option<String>,

    // Eicon picker
    pub eicon_focus_pending: bool,
    pub eicon_scroll_reset_pending: bool,
    pub eicon_mosaics_tab: bool,
    pub eicon_categories: crate::chat::eicon_picker::Categories,
    pub eicon_query: String,
    pub mosaic_query: String,
    pub eicon_search: crate::chat::eicon_picker::Search,

    // Manage channel
    pub manage_desc_draft: String,
    pub manage_target_user: String,
    pub manage_timeout_mins: u32,
    pub manage_loaded_chan: String,

    // Report dialog
    pub report_user: String,
    pub report_text: String,

    // Add PM partner
    pub pm_partner_input: String,

    // User menu
    pub user_menu_target: String,
    pub user_menu_timeout_mins: u32,
    pub user_menu_pos: Option<egui::Pos2>,
    pub user_menu_opened_frame: u64,

    // Per-conversation settings
    pub conv_settings_key: String,
    pub conv_settings_hl_words: String,
    pub conv_settings_hl_users: String,

    // DM helper modals: Ads, Shared Channels, Memo
    pub user_ads_target: String,
    pub shared_channels_target: String,
    pub memo_target: String,
    pub memo_draft: String,
    pub memo_loaded_for: String,
    pub memo_error: Option<String>,

    // Recent conversations modal
    pub recent_tab: usize, // 0=Private Messages, 1=Channels
    pub recent_filter: String,

    // Measurement Visualiser modal
    pub visualize: crate::visualize_modal::VisualizeState,

    // Vanish user confirmation modal
    pub vanish_target: String,

    // Character name prefix modal
    pub prefix_target: String,
    pub prefix_input: String,
    pub prefix_focus_requested: bool,
}

impl CharacterDialogs {
    pub(crate) fn dismiss(&mut self) {
        if self.active == ActiveModal::ConfirmCloseTab {
            self.pending_close_tab = None;
        }
        self.active = self.return_to_modal.take().unwrap_or_default();
    }

    pub fn widget_id(&self, salt: impl std::hash::Hash) -> egui::Id {
        egui::Id::new(("character", self.tab_id, salt))
    }
}

// Nested BBCode layouts and window helpers receive a context but no tab reference.
// Scope their persistent IDs to the session regardless of the nesting depth.
pub(crate) fn set_tab_scope(ctx: &egui::Context, tab_id: usize) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("active_ui_tab"), tab_id));
}

pub(crate) fn scoped_id(ctx: &egui::Context, salt: impl std::hash::Hash) -> egui::Id {
    let owner = ctx
        .data(|d| d.get_temp::<usize>(egui::Id::new("active_ui_tab")))
        .unwrap_or_default();
    egui::Id::new(("character", owner, salt))
}
