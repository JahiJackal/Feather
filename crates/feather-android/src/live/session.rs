use super::*;

// F-Chat character names are single-line. Keep the full conversation key intact.
pub fn notification_key(character: &str, key: &str) -> String {
    format!("{character}\n{key}")
}

pub(crate) fn service_name(name: &str, count: usize) -> String {
    if count > 1 {
        format!("{name} (+{})", count - 1)
    } else {
        name.to_owned()
    }
}

/// Owned by one signed-in account. Each host has its own presence and ad cache.
#[derive(Default)]
pub struct SharedSessions {
    ads: GlobalAdCoordinator,
    library: picker::SharedLibrary,
    mappings: profile::Mappings,
    servers: HashMap<String, SharedServerState>,
}

impl SharedSessions {
    pub fn create(
        &mut self,
        root: &Path,
        account: String,
        password: String,
        character: String,
    ) -> Live {
        let store = SettingsStore::new(root);
        let settings = GeneralSettings {
            save_login: false,
            log_messages: true,
            log_channels: true,
            log_ads: false,
            auto_login: false,
            ..store.load_general()
        };
        let profile = profile::ProfileState::new(
            account.clone(),
            password.clone(),
            self.mappings.clone(),
            store.clone(),
        );
        let mut chat = ChatSession::new(
            account,
            password,
            character,
            settings.host.clone(),
            crate::syncing::logs(root),
            store.clone(),
            self.ads.clone(),
            self.servers
                .entry(settings.host.clone())
                .or_default()
                .clone(),
        );
        chat.track_character_saves();
        static NEXT_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Live {
            session_id: NEXT_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            media: Default::default(),
            session: Arc::new(Mutex::new(Session {
                chat,
                settings,
                visible_feed: None,
                foreground_count: None,
                visible_app: Some(Instant::now()),
            })),
            bg: Background::default(),
            ctx: None,
            screen: Screen::Chats,
            nav_stack: Vec::new(),
            status_editor: status::StatusEditor::default(),
            profile,
            conv_menu: None,
            tools: Default::default(),
            upload: None,
            picker: None,
            library: picker::Library::new(self.library.clone(), store),
            resume_cursor: None,
            hold: reorder::HoldTracker::default(),
            bar_swipe_start: None,
            new_pm: false,
            people_query: String::new(),
            group: directory::Group::default(),
            search: Default::default(),
            ads: Default::default(),
            channel_cmd_open: false,
            channel_cmd: String::new(),
            refreshed: Instant::now(),
            pending: None,
            query: String::new(),
            notice: String::new(),
            cache: HashMap::new(),
            scroll: false,
            scroll_settle: 0,
            preserve_scroll: None,
            character_index: 0,
            character_count: 1,
            switch_character: 0,
            add_character_requested: false,
            disconnect_character: false,
            logout: false,
            sync_requested: false,
            activity: None,
        }
    }
}

impl Live {
    #[cfg(test)]
    pub fn new(root: &Path, account: String, password: String, character: String) -> Self {
        SharedSessions::default().create(root, account, password, character)
    }

    pub fn set_foreground(&self, count: Option<usize>, visible: bool) {
        let mut session = self.session.lock().unwrap();
        session.foreground_count = count;
        if !visible {
            session.visible_feed = None;
        }
    }

    pub fn connect(
        &mut self,
        runtime: &tokio::runtime::Runtime,
        api: ApiClient,
        ctx: egui::Context,
        bg: Background,
    ) {
        self.bg = bg.clone();
        self.ctx = Some(ctx.clone());
        self.profile
            .attach(runtime.handle().clone(), api.clone(), ctx.clone());
        self.session
            .lock()
            .unwrap()
            .chat
            .connect(runtime.handle(), api);
        let weak = Arc::downgrade(&self.session);
        // NativeActivity stops rendering when paused. Keep draining the desktop
        // transport while the foreground service keeps this process alive, slowing
        // the poll cadence when backgrounded to save battery.
        runtime.spawn(async move {
            let mut last_status = "";
            let mut delay = Duration::from_millis(120);
            loop {
                tokio::time::sleep(delay).await;
                let Some(session) = weak.upgrade() else { break };
                let (changed, notes, character, status_label) = {
                    let mut guard = session.lock().unwrap();
                    let Session {
                        chat,
                        settings,
                        visible_feed,
                        visible_app,
                        foreground_count,
                    } = &mut *guard;
                    delay = tick_delay(*visible_app);
                    let focused =
                        visible_feed.is_some_and(|t| t.elapsed() < Duration::from_secs(1));
                    let changed = chat.tick(settings, focused);
                    let notes = std::mem::take(&mut chat.pending_notifications);
                    let label = connection_label(&chat.status);
                    let character = if label != last_status {
                        foreground_count.map(|count| service_name(&chat.own_character, count))
                    } else {
                        None
                    };
                    (changed, notes, character, label)
                };
                for note in &notes {
                    (bg.notify)(note);
                }
                last_status = status_label;
                if let Some(character) = character {
                    (bg.status)(&character, status_label);
                }
                if changed {
                    ctx.request_repaint();
                }
            }
        });
    }
}
