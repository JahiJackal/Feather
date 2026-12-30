mod chats;
mod conv_menu;
mod directory;
#[cfg(test)]
mod feature_tests;
mod feed;
mod profile;
mod reorder;
mod settings;
mod status;
#[cfg(test)]
mod tests;
pub(crate) mod widgets;

use crate::{
    chat::Message,
    client::page,
    input::{Field, Prompt},
    rich::Link,
};
use fchat_core::{
    channel_conv_key, ChatSession, ConnectionStatus, GlobalAdCoordinator, NotificationEvent,
    SharedServerState, CONSOLE_KEY,
};
use fchat_protocol::{ApiClient, ClientCommand};
use fchat_storage::{GeneralSettings, SettingsStore};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub type NotifyCallback = Arc<dyn Fn(&NotificationEvent) + Send + Sync>;
pub type CancelCallback = Arc<dyn Fn(&str) + Send + Sync>;
pub type StatusCallback = Arc<dyn Fn(&str, &str) + Send + Sync>;
pub type TextCallback = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone)]
pub struct Background {
    pub notify: NotifyCallback,
    pub cancel: CancelCallback,
    pub status: StatusCallback,
    pub open_url: TextCallback,
    pub copy_text: TextCallback,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            notify: Arc::new(|_| {}),
            cancel: Arc::new(|_| {}),
            status: Arc::new(|_, _| {}),
            open_url: Arc::new(|_| {}),
            copy_text: Arc::new(|_| {}),
        }
    }
}

pub(crate) fn connection_label(status: &ConnectionStatus) -> &'static str {
    match status {
        ConnectionStatus::Connected => "Connected",
        ConnectionStatus::Connecting => "Connecting…",
        ConnectionStatus::Reconnecting { .. } => "Reconnecting…",
        ConnectionStatus::Disconnected => "Disconnected",
        ConnectionStatus::FatalError(_) => "Connection failed",
    }
}

pub(crate) fn tick_delay(app_visible: Option<Instant>) -> Duration {
    if app_visible.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
        Duration::from_millis(120)
    } else {
        Duration::from_millis(750)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Chats,
    Channels,
    Rooms,
    Friends,
    Settings,
    Feed,
    Status,
    Profile,
}

#[derive(Clone, PartialEq)]
enum NavEntry {
    Screen(Screen),
    Feed(String),
    Profile(String),
}

struct Session {
    chat: ChatSession,
    settings: GeneralSettings,
    visible_feed: Option<Instant>,
    visible_app: Option<Instant>,
}

pub struct Live {
    pub media: crate::media::Media,
    session: Arc<Mutex<Session>>,
    bg: Background,
    ctx: Option<egui::Context>,
    screen: Screen,
    nav_stack: Vec<NavEntry>,
    status_editor: status::StatusEditor,
    profile: profile::ProfileState,
    conv_menu: Option<conv_menu::ConvMenu>,
    hold: reorder::HoldTracker,
    bar_swipe_start: Option<egui::Pos2>,
    new_pm: bool,
    people_query: String,
    group: directory::Group,
    refreshed: Instant,
    pending: Option<(String, Instant)>,
    query: String,
    notice: String,
    cache: HashMap<u64, Message>,
    scroll: bool,
    scroll_settle: u8,
    preserve_scroll: Option<(String, f32, f32)>,
    pub character_index: usize,
    pub character_count: usize,
    pub switch_character: isize,
    pub add_character_requested: bool,
    pub disconnect_character: bool,
    pub logout: bool,
    pub sync_requested: bool,
    pub activity: Option<String>,
}

impl Live {
    pub fn new(
        root: &Path,
        account: String,
        password: String,
        character: String,
    ) -> Self {
        let settings = GeneralSettings {
            save_login: false,
            log_messages: true,
            log_channels: true,
            log_ads: false,
            ..Default::default()
        };
        let store = SettingsStore::new(root);
        let profile = profile::ProfileState::new(account.clone(), password.clone());
        let chat = ChatSession::new(
            account,
            password,
            character,
            settings.host.clone(),
            crate::syncing::logs(root),
            store,
            GlobalAdCoordinator::new(),
            SharedServerState::new(),
        );
        Self {
            media: Default::default(),
            session: Arc::new(Mutex::new(Session {
                chat,
                settings,
                visible_feed: None,
                visible_app: Some(Instant::now()),
            })),
            bg: Background::default(),
            ctx: None,
            screen: Screen::Chats,
            nav_stack: Vec::new(),
            status_editor: status::StatusEditor::default(),
            profile,
            conv_menu: None,
            hold: reorder::HoldTracker::default(),
            bar_swipe_start: None,
            new_pm: false,
            people_query: String::new(),
            group: directory::Group::default(),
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

    pub fn own_character(&self) -> String {
        self.session.lock().unwrap().chat.own_character.clone()
    }

    pub fn apply_update(&mut self, update:&fchat_storage::sync_pins::SyncUpdate) {
        let mut session=self.session.lock().unwrap();
        update.apply_general(&mut session.settings);
        session.chat.apply_sync_update(update);
    }

    pub fn connection_info(&self) -> (String, &'static str) {
        let session = self.session.lock().unwrap();
        (
            session.chat.own_character.clone(),
            connection_label(&session.chat.status),
        )
    }

    pub fn open_conversation(&mut self, key: &str) -> bool {
        let session = self.session.clone();
        let mut guard = session.lock().unwrap();
        if key == CONSOLE_KEY || guard.chat.conversation(key).is_some() {
            self.select(&mut guard.chat, key);
            true
        } else {
            false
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
                    } = &mut *guard;
                    delay = tick_delay(*visible_app);
                    let focused =
                        visible_feed.is_some_and(|t| t.elapsed() < Duration::from_secs(1));
                    let changed = chat.tick(settings, focused);
                    let notes = std::mem::take(&mut chat.pending_notifications);
                    let label = connection_label(&chat.status);
                    let character = if label != last_status {
                        Some(chat.own_character.clone())
                    } else {
                        None
                    };
                    (changed, notes, character, label)
                };
                for note in &notes {
                    (bg.notify)(note);
                }
                if let Some(character) = character {
                    last_status = status_label;
                    (bg.status)(&character, status_label);
                }
                if changed {
                    ctx.request_repaint();
                }
            }
        });
    }

    pub(super) fn push_nav(&mut self, chat: &ChatSession) {
        let entry = match self.screen {
            Screen::Feed => NavEntry::Feed(chat.selected_key.clone()),
            Screen::Profile if !self.profile.current.is_empty() => {
                NavEntry::Profile(self.profile.current.clone())
            }
            Screen::Chats
            | Screen::Channels
            | Screen::Rooms
            | Screen::Friends
            | Screen::Settings => NavEntry::Screen(self.screen),
            _ => return,
        };
        if self.nav_stack.last() != Some(&entry) {
            self.nav_stack.push(entry);
        }
    }

    pub(super) fn go_back(&mut self, chat: &mut ChatSession, ctx: &egui::Context) {
        while let Some(entry) = self.nav_stack.pop() {
            match entry {
                NavEntry::Screen(screen) => {
                    self.screen = screen;
                    return;
                }
                NavEntry::Feed(key) => {
                    if key == CONSOLE_KEY || chat.conversation(&key).is_some() {
                        self.pending = None;
                        self.notice.clear();
                        self.cache.clear();
                        chat.select_conversation(&key);
                        (self.bg.cancel)(&key);
                        self.new_pm = false;
                        self.screen = Screen::Feed;
                        self.scroll = false;
                        self.scroll_settle = 2;
                        self.preserve_scroll = None;
                        return;
                    }
                }
                NavEntry::Profile(name) => {
                    self.profile.current = name.clone();
                    self.profile.ast_cache = None;
                    self.profile.close_viewer();
                    self.profile.editing_memo = false;
                    self.profile.fetch(&name, false, ctx.clone());
                    self.screen = Screen::Profile;
                    return;
                }
            }
        }
        self.screen = Screen::Chats;
    }

    fn select(&mut self, chat: &mut ChatSession, key: &str) {
        if self.screen != Screen::Feed || chat.selected_key != key {
            self.push_nav(chat);
        }
        self.pending = None;
        self.notice.clear();
        self.cache.clear();
        chat.select_conversation(key);
        (self.bg.cancel)(key);
        self.new_pm = false;
        self.screen = Screen::Feed;
        self.scroll = true;
        self.scroll_settle = 2;
        self.preserve_scroll = None;
    }

    fn join(&mut self, chat: &mut ChatSession, id: String) {
        let key = channel_conv_key(&id);
        if chat.conversation(&key).is_some() {
            self.select(chat, &key);
        } else if chat.status == ConnectionStatus::Connected && self.pending.is_none() {
            chat.send_protocol(ClientCommand::Jch { channel: id });
            self.pending = Some((key, Instant::now()));
            self.notice.clear();
        }
    }

    fn handle_link(&mut self, chat: &mut ChatSession, link: Link, ctx: &egui::Context) {
        match link {
            Link::Url(href) => (self.bg.open_url)(&href),
            Link::User(name) => self.open_profile(chat, &name, ctx),
            Link::Channel { id, .. } => self.join(chat, id),
        }
    }

    pub fn finish(&mut self, prompt: Prompt, value: &str) {
        let session = self.session.clone();
        let mut guard = session.lock().unwrap();
        let Session { chat, settings, .. } = &mut *guard;
        match prompt {
            Prompt::Message { key, .. } => {
                let Some(text) = value.strip_prefix('S').or_else(|| value.strip_prefix('D')) else {
                    return;
                };
                let active = chat.selected_key == key;
                let Some(conv) = chat.conversation_mut(&key) else {
                    self.notice = "Conversation closed. Nothing was sent.".into();
                    return;
                };
                conv.entered_chat = text.into();
                if value.starts_with('D') {
                    if chat.status == ConnectionStatus::Connected {
                        chat.notify_pm_input_changed(&key);
                    }
                } else if value.starts_with('S')
                    && active
                    && !conv.is_sending_ads
                    && chat.status == ConnectionStatus::Connected
                {
                    chat.send_input(&key, settings);
                    self.scroll = true;
                } else if value.starts_with('S') {
                    chat.flush_drafts();
                    self.notice = "Not sent. Your draft was kept.".into();
                }
            }
            Prompt::StatusMessage(_) => {
                if let Some(text) = value.strip_prefix('D') {
                    self.status_editor.message = text.into();
                } else if let Some(text) = value.strip_prefix('S') {
                    self.status_editor.message = text.into();
                    self.apply_status(chat);
                }
            }
            Prompt::Memo(_) => {
                if let Some(text) = value.strip_prefix('D') {
                    self.profile.memo_draft = text.into();
                } else if let Some(text) = value.strip_prefix('S') {
                    self.profile.memo_draft = text.into();
                    if let Some(ctx) = self.ctx.clone() {
                        self.profile.save_memo(ctx);
                    }
                }
            }
            Prompt::Private => {
                if let Some(name) = value.strip_prefix('S').map(str::trim) {
                    if name.is_empty()
                        || name == CONSOLE_KEY
                        || name.starts_with('#')
                        || name.eq_ignore_ascii_case(&chat.own_character)
                    {
                        self.notice = "Choose another character.".into();
                        return;
                    }
                    let key = chat.ensure_private_conversation(name);
                    self.select(chat, &key);
                }
            }
            Prompt::People(_) => {
                if let Some(query) = value.strip_prefix('S') {
                    self.people_query = query.trim().to_lowercase();
                }
            }
            Prompt::Filter(_) => {
                if let Some(query) = value.strip_prefix('S') {
                    self.query = query.trim().to_lowercase();
                }
            }
            _ => {}
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<Field> {
        self.ctx = Some(ctx.clone());
        let session = self.session.clone();
        let mut guard = session.lock().unwrap();
        let chat = &mut guard.chat;
        self.profile.poll(chat);
        if let Some((key, since)) = self.pending.clone() {
            if chat.conversation(&key).is_some() {
                self.select(chat, &key);
            } else if since.elapsed() > Duration::from_secs(12)
                || chat.status != ConnectionStatus::Connected
            {
                self.pending = None;
                self.notice = "Join not confirmed. Check the console.".into();
            }
        }
        let mut prompt = None;
        page(ctx, |ui| {
            if matches!(self.screen, Screen::Chats | Screen::Friends | Screen::Settings) {
                self.navigation(ui, chat);
            }
            prompt = match self.screen {
                Screen::Friends => self.friends(ui, chat),
                Screen::Settings => {
                    self.settings_screen(ui, chat);
                    None
                }
                Screen::Feed => self.feed(ui, chat),
                Screen::Chats => self.chats(ui, chat),
                Screen::Status => self.status_screen(ui, chat),
                Screen::Profile => self.profile_screen(ui, chat),
                _ => self.directory(ui, chat),
            };
        });
        if self.conv_menu.is_some() {
            self.show_conv_menu(ctx, chat);
            prompt = None;
        }
        guard.visible_app = Some(Instant::now());
        if guard.chat.status == ConnectionStatus::Connected
            && self.screen == Screen::Feed
            && ctx.input(|i| i.focused)
        {
            guard.visible_feed = Some(Instant::now());
        } else {
            guard.visible_feed = None;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        prompt
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.session.lock() {
            guard.chat.disconnect();
        }
    }
}
