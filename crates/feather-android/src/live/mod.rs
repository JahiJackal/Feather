pub(crate) mod ads;
pub(crate) mod avatar;
mod back;
mod chats;
mod conv_menu;
mod conversation;
mod directory;
#[cfg(test)]
mod feature_tests;
mod feed;
mod feed_ads;
mod input;
mod picker;
mod profile;
mod reorder;
mod search;
mod session;
#[cfg(test)]
mod session_tests;
pub(crate) use session::service_name;
pub use session::{notification_key, SharedSessions};
mod settings;
mod status;
#[cfg(test)]
mod tests;
mod upload;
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
    pub clear_character: TextCallback,
    pub status: StatusCallback,
    pub open_url: TextCallback,
    pub copy_text: TextCallback,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            notify: Arc::new(|_| {}),
            cancel: Arc::new(|_| {}),
            clear_character: Arc::new(|_| {}),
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
    Search,
    Settings,
    Feed,
    Status,
    Profile,
    Ads,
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
    foreground_count: Option<usize>,
}

pub struct Live {
    pub(crate) session_id: u64,
    pub media: crate::media::Media,
    session: Arc<Mutex<Session>>,
    bg: Background,
    ctx: Option<egui::Context>,
    screen: Screen,
    nav_stack: Vec<NavEntry>,
    status_editor: status::StatusEditor,
    profile: profile::ProfileState,
    conv_menu: Option<conv_menu::ConvMenu>,
    tools: conversation::Tools,
    upload: Option<upload::Upload>,
    library: picker::Library,
    picker: Option<picker::Picker>,
    resume_cursor: Option<i32>,
    hold: reorder::HoldTracker,
    bar_swipe_start: Option<egui::Pos2>,
    new_pm: bool,
    people_query: String,
    group: directory::Group,
    search: search::Search,
    ads: ads::AdsState,
    channel_cmd_open: bool,
    channel_cmd: String,
    refreshed: Instant,
    pending: Option<(String, Instant)>,
    query: String,
    notice: String,
    cache: HashMap<u64, Message>,
    scroll: bool,
    scroll_settle: u8,
    preserve_scroll: Option<(String, fchat_protocol::ChannelMode, f32, f32)>,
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
    pub fn own_character(&self) -> String {
        self.session.lock().unwrap().chat.own_character.clone()
    }

    pub fn apply_update(&mut self, update: &fchat_storage::sync_pins::SyncUpdate) {
        let mut session = self.session.lock().unwrap();
        update.apply_general(&mut session.settings);
        session.chat.apply_sync_update(update);
        self.ads.note_sync_update(&session.chat);
    }

    pub fn own_presence(&self) -> (String, fchat_protocol::Status) {
        let session = self.session.lock().unwrap();
        let chat = &session.chat;
        (
            chat.own_character.clone(),
            avatar::presence(chat, &chat.own_character),
        )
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
            self.conv_menu = None;
            self.select(&mut guard.chat, key);
            true
        } else {
            false
        }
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
            | Screen::Search
            | Screen::Friends
            | Screen::Settings
            | Screen::Ads => NavEntry::Screen(self.screen),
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
                        (self.bg.cancel)(&notification_key(&chat.own_character, &key));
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
        self.picker = None;
        self.resume_cursor = None;
        self.channel_cmd_open = false;
        self.channel_cmd.clear();
        self.tools = Default::default();
        if self.screen != Screen::Feed || chat.selected_key != key {
            self.push_nav(chat);
        }
        self.pending = None;
        self.notice.clear();
        self.cache.clear();
        chat.select_conversation(key);
        (self.bg.cancel)(&notification_key(&chat.own_character, key));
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
            Link::Eicon(name) => self.manage_eicon(chat, name, false),
            Link::Url(href) => (self.bg.open_url)(&href),
            Link::User(name) => self.open_profile(chat, &name, ctx),
            Link::Channel { id, .. } => self.join(chat, id),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<Field> {
        self.ctx = Some(ctx.clone());
        let session = self.session.clone();
        let mut guard = session.lock().unwrap();
        let Session { chat, settings, .. } = &mut *guard;
        self.library.refresh(settings);
        self.profile.poll(chat);
        if self.screen == Screen::Profile {
            let viewer = chat.own_character.clone();
            let prefs = self
                .profile
                .pending_settings
                .clone()
                .unwrap_or_else(|| settings.matching.clone());
            drop(guard);
            self.profile
                .prepare_pair(&viewer, &self.profile.current.to_lowercase(), &prefs, ctx);
            guard = session.lock().unwrap();
        }
        let Session { chat, settings, .. } = &mut *guard;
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
            // Keep scroll offsets and widget interaction IDs local to the character.
            let ui = &mut ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(ui.max_rect())
                    .id_salt(&chat.own_character),
            );
            if chat.character_save_failed()
                && crate::client::button(ui, "Character settings not saved · Retry")
            {
                chat.save_char_settings();
            }
            if self.picker.is_some() {
                prompt = self.picker_view(ui, chat, settings);
                return;
            }
            if self.upload_view(ui, chat) {
                return;
            }
            if matches!(
                self.screen,
                Screen::Chats | Screen::Friends | Screen::Settings
            ) {
                self.navigation(ui, chat);
            }
            prompt = match self.screen {
                Screen::Search => self.search_screen(ui, chat, settings),
                Screen::Friends => self.friends(ui, chat),
                Screen::Settings => {
                    self.settings_screen(ui, chat, settings);
                    None
                }
                Screen::Feed => self.conversation(ui, chat, settings),
                Screen::Chats => self.chats(ui, chat),
                Screen::Status => self.status_screen(ui, chat, settings),
                Screen::Profile => self.profile_screen(ui, chat, settings),
                Screen::Ads => self.ads_view(ui, chat, settings),
                _ => self.directory(ui, chat),
            };
        });
        if self.conv_menu.is_some() {
            self.show_conv_menu(ctx, chat);
            prompt = None;
        }
        if let Some(field) = &mut prompt {
            field.owner = Some(self.session_id);
            if matches!(
                field.prompt,
                Prompt::Message { .. } | Prompt::StatusMessage(_) | Prompt::AdBody(_)
            ) {
                if let Some(cursor) = self.resume_cursor.take() {
                    field.choice = Some((field.prompt.fields().2.to_owned(), cursor));
                }
            }
        }
        guard.visible_app = Some(Instant::now());
        if guard.chat.status == ConnectionStatus::Connected
            && self.screen == Screen::Feed
            && self.picker.is_none()
            && self.upload.is_none()
            && self.tools.chat_visible()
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
            (self.bg.clear_character)(&guard.chat.own_character);
        }
    }
}
