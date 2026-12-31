mod activity;
mod chat_view;
mod events;
mod frame;
mod tab_bar;
mod tabs;
mod tools_menu;
mod window_controls;
mod windows;
#[cfg(any(windows, test))]
pub(crate) mod windows_alt_codes;

use crate::app::events::BgResult;
use crate::app::tabs::{AppTab, ChatUi, TabMode};
use crate::fonts::apply_fonts;
use crate::login_view::LoginForm;
use crate::media::ImageCache;
use crate::modals::ModalStates;
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use crate::uploader::ImageUploadManager;
use fchat_core::GlobalAdCoordinator;
use fchat_protocol::{ApiClient, MappingList, DEFAULT_WS_URL};
use fchat_storage::{default_data_dir, LogStore, SettingsStore};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// F-Chat accepts up to five simultaneous character connections per account.
const MAX_TABS: usize = 5;
/// Automatically refresh the eicon index via incremental deltas every hour (matching Horizon).
const EICON_REFRESH_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Retry interval when an automatic eicon sync fails (e.g. offline at launch).
const EICON_RETRY_INTERVAL_EMPTY: Duration = Duration::from_secs(60);
const EICON_RETRY_INTERVAL_CACHED: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemberSortMode {
    Normal,
    Status,
    Gender,
}

pub struct FeatherApp {
    rt: tokio::runtime::Runtime,
    api: ApiClient,
    settings_store: SettingsStore,
    log_store: LogStore,
    syncing: crate::syncing::Sync,
    general: Preferences,
    ad_coordinator: GlobalAdCoordinator,
    /// Shared per-host server state (`characters` & `user_ads`) reused across all character tabs.
    shared_servers: HashMap<String, fchat_core::SharedServerState>,
    images: ImageCache,
    emoji_cache: std::sync::Arc<crate::emoji::cache::EmojiCache>,
    test_uploader: ImageUploadManager,

    tabs: Vec<AppTab>,
    active_tab_idx: usize,
    next_tab_id: usize,

    // UI transient state
    modals: ModalStates,
    feed_cache: crate::chat::feed::FeedCache,
    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    dev_tools: crate::dev_tools::DevToolsState,

    // Shared caches
    profiles: crate::profile::cache::ProfileCache,
    loading_profiles: HashSet<String>,
    auto_fetched_profiles: HashSet<String>,
    memos: HashMap<String, (u64, String)>,
    loading_memos: HashSet<String>,
    mappings: Option<MappingList>,
    eicon_index: fchat_protocol::EIconIndex,
    eicon_as_of: i64,
    eicon_syncing: bool,
    eicon_next_sync: Option<Instant>,
    site_counts_syncing: bool,
    site_counts_next_sync: Option<Instant>,
    last_site_counts: Option<fchat_protocol::SiteNoteCounts>,

    bg_tx: events::ResultSender,
    bg_rx: mpsc::UnboundedReceiver<BgResult>,
    egui_ctx: egui::Context,
    auto_login_triggered: bool,
    last_theme: Option<(ThemePalette, u32, fchat_storage::UiDensity)>,
    last_font_path: Option<Option<PathBuf>>,
    ime_preedit_active: bool,
    last_auto_backup_check: Instant,
    attention_requested: bool,
    last_window_title: String,
    integrated_titlebar_active: bool,
    suppress_close_confirm: bool,
    tray: Option<tray_icon::TrayIcon>,
    last_tray_chars: Vec<(usize, String)>,
}

impl FeatherApp {
    pub fn new(ctx: &egui::Context) -> Self {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let data_dir = default_data_dir();
        crate::updater::install::cleanup_old_windows_binary();
        let settings_store = SettingsStore::new(data_dir.clone());
        let general = settings_store.load_general();
        crate::spellcheck::sync_dictionaries(
            general.spellcheck_en_us_enabled,
            &general.spellcheck_languages,
            Some(ctx.clone()),
        );
        let log_root = general
            .custom_log_dir
            .clone()
            .unwrap_or_else(|| data_dir.clone());
        let log_store = LogStore::new(log_root);
        let syncing = crate::syncing::Sync::start(ctx, data_dir.clone(), log_store.clone());
        let api = ApiClient::new();
        let images = ImageCache::new(
            api.http().clone(),
            rt.handle().clone(),
            data_dir.join("cache"),
        );
        let emoji_cache = std::sync::Arc::new(crate::emoji::cache::EmojiCache::new(
            data_dir.clone(),
            rt.handle().clone(),
        ));
        let (bg_tx, bg_rx) = events::ResultSender::channel(ctx);

        let saved_pw = if general.save_login && !general.account.is_empty() {
            settings_store
                .load_password(&general.account)
                .unwrap_or_default()
        } else {
            String::new()
        };

        let initial_tab = AppTab {
            ui: ChatUi::default(),
            parked: None,
            id: 1,
            mode: TabMode::Login(LoginForm {
                account: general.account.clone(),
                password: saved_pw,
                host: if general.host.is_empty() {
                    DEFAULT_WS_URL.to_string()
                } else {
                    general.host.clone()
                },
                save_login: general.save_login,
                auto_login: general.auto_login,
                logging_in: false,
                error: None,
            }),
        };

        // Register bundled fonts (including the `bold` family) and theme BEFORE Frame 0 begins
        let init_font_err = match apply_fonts(ctx, general.custom_font_path.as_deref()) {
            Ok(()) => None,
            Err(e) => {
                let _ = apply_fonts(ctx, None);
                Some(e)
            }
        };
        let palette = ThemePalette::for_settings(&general);
        let init_theme_key = (
            palette,
            (general.font_size * 10.0) as u32,
            general.ui_density,
        );
        palette.apply_to_egui_with_density(ctx, general.font_size, general.ui_density);
        let init_font_path = general.custom_font_path.clone();

        let (cached_eicon_as_of, cached_eicons) =
            settings_store.load_eicon_cache().unwrap_or_default();
        let mut modals = ModalStates::default();
        modals.tab_id = initial_tab.id;
        modals.font_error = init_font_err;
        let mut app = Self {
            rt,
            api,
            settings_store,
            log_store,
            syncing,
            general: Preferences::new(general),
            ad_coordinator: GlobalAdCoordinator::new(),
            shared_servers: HashMap::new(),
            images,
            emoji_cache,
            test_uploader: ImageUploadManager::new(),
            tabs: vec![initial_tab],
            active_tab_idx: 0,
            next_tab_id: 2,
            modals,
            feed_cache: Default::default(),
            #[cfg(any(debug_assertions, feature = "dev-tools"))]
            dev_tools: crate::dev_tools::DevToolsState::default(),
            profiles: Default::default(),
            loading_profiles: HashSet::new(),
            auto_fetched_profiles: HashSet::new(),
            memos: HashMap::new(),
            loading_memos: HashSet::new(),
            mappings: None,
            eicon_index: cached_eicons,
            eicon_as_of: cached_eicon_as_of,
            eicon_syncing: false,
            eicon_next_sync: None,
            site_counts_syncing: false,
            site_counts_next_sync: None,
            last_site_counts: None,
            bg_tx,
            bg_rx,
            egui_ctx: ctx.clone(),
            auto_login_triggered: false,
            last_theme: Some(init_theme_key),
            last_font_path: Some(init_font_path),
            ime_preedit_active: false,
            last_auto_backup_check: Instant::now() - Duration::from_secs(50),
            attention_requested: false,
            last_window_title: "Feather".to_string(),
            // Synchronized to the real window on the first update.
            integrated_titlebar_active: false,
            suppress_close_confirm: false,
            tray: crate::load_app_icon()
                .and_then(|ic| crate::tray::build_tray(ic.rgba, ic.width, ic.height)),
            last_tray_chars: Vec::new(),
        };

        // Pre-fetch F-List mapping list and sync eicon index automatically in background
        if fchat_storage::first_feather_launch(app.settings_store.data_dir()) {
            app.scan_horizon(None, true);
        }
        app.fetch_mappings();
        app.sync_eicon_index();
        if app.general.check_for_updates {
            app.spawn_update_check(false);
        }
        app
    }
}

impl eframe::App for FeatherApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let palette = self.prepare_frame(ctx, frame);
        self.tick_sessions(ctx);
        let top = self.render_tab_bar(ctx, &palette);
        let actions = self.render_active_tab(ctx, &palette, top);
        self.render_dialogs(ctx, &palette, actions);
        self.render_overlays(ctx, &palette);
        let sync = self.syncing.frame(ctx, &palette, &self.log_store);
        if sync.logs_changed {
            self.invalidate_log_views();
        }
        for pins in sync.pins_updated {
            self.apply_synced_pins(&pins);
        }
        self.finish_frame(ctx);
        activity::paint(
            ctx,
            &palette,
            self.modals.auto_backup_in_progress,
            sync.activity.as_deref(),
        );
    }
}
