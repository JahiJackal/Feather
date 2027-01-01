mod conversations;
mod drafts;
mod eicons;
mod history;
mod incoming;
mod logging;
mod outgoing;
mod preferences;
mod sync;
mod tick;
mod ws;

#[cfg(test)]
mod tests;

use crate::conversation::{channel_conv_key, Conversation, CONSOLE_KEY};
use crate::{GlobalAdCoordinator, NotificationEvent, SharedServerState};
use fchat_protocol::{
    ApiClient, Channel, ChannelRank, Character, ClientCommand, FriendPair, OpenRoomInfo,
    PublicChannelInfo, ServerCommand, ServerVars, Status,
};
use fchat_storage::{CharacterSettings, LogStore, SettingsStore};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub(super) const PIN_WATCHDOG_SECS: u64 = 90;
pub(super) const POST_THROTTLE_MS: u64 = 1250;
pub(super) const TYPING_PAUSE_SECS: u64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting { attempt: u32, wait_secs: u64 },
    FatalError(String),
}

#[derive(Debug)]
pub enum WsEvent {
    StatusChanged(ConnectionStatus),
    SocketOpened(u64),
    SocketCommand(u64, ServerCommand),
    AccountCharacters(Vec<String>),
    FriendsLoaded(Vec<FriendPair>),
    BookmarksLoaded(Vec<String>),
    TransportError(String),
}

#[derive(Debug, Clone)]
pub struct UserAdEntry {
    /// Channels `(channel_id, channel_name)` where this exact ad text was seen (newest first).
    pub channels: Vec<(String, String)>,
    pub time: chrono::DateTime<chrono::Utc>,
    pub text: String,
}

#[derive(Debug)]
pub(super) enum WsControl {
    Send(ClientCommand),
    Search(u64, fchat_protocol::FksRequest),
    Disconnect,
}

/// A message queued for background delivery while the post throttle is active.
#[derive(Debug, Clone)]
pub(super) struct PendingSend {
    pub(super) conv_key: String,
    pub(super) kind: crate::conversation::ConversationKind,
    pub(super) channel_id: Option<String>,
    pub(super) partner: Option<String>,
    pub(super) raw_text: String,
    pub(super) formatted: String,
    pub(super) is_ad: bool,
}

pub struct ChatSession {
    pub account: String,
    pub password: String,
    pub own_character: String,
    pub account_characters: Vec<String>,
    pub host: String,
    pub status: ConnectionStatus,
    pub reconnect_at: Option<Instant>,
    pub last_connection_error: Option<String>,
    pub vars: ServerVars,
    pub online_count: u64,
    /// Cross-tab shared online character table and bounded `user_ads` cache.
    pub shared: SharedServerState,
    pub channels: HashMap<String, Channel>,
    pub official_channels: Vec<PublicChannelInfo>,
    pub open_rooms: Vec<OpenRoomInfo>,
    pub ignore_list: Vec<String>,
    pub op_list: Vec<String>,
    pub friend_list: Vec<String>,
    pub character_friend_list: Vec<String>,
    /// Lowercase mirror of `character_friend_list` for O(1) per-character friend checks.
    pub character_friends_set: HashSet<String>,
    /// Cached mapping from `friend_name.to_lowercase()` -> sorted list of your own characters
    /// that are friends with that person (populated from `WsEvent::FriendsLoaded` & friend modal).
    pub friend_sources: HashMap<String, Vec<String>>,
    pub bookmark_list: Vec<String>,
    pub console: Conversation,
    pub private_convs: Vec<Conversation>,
    pub channel_convs: Vec<Conversation>,
    pub selected_key: String,
    pub nav_history: Vec<String>,
    pub nav_index: usize,
    pub char_settings: CharacterSettings,
    preferences: Option<std::sync::Mutex<preferences::Checkpoint>>,
    drafts: drafts::SessionDrafts,
    socket: Option<u64>,
    pub search_results: Vec<String>,
    pub search_in_progress: bool,
    pub search_error: Option<String>,
    pub pending_notifications: Vec<NotificationEvent>,
    pub pending_clipboard: Option<String>,
    pub unread_notes_count: usize,
    pub unread_notifications_count: usize,
    pub own_status: Status,
    pub own_status_msg: String,
    pub pre_idle_status: Option<Status>,

    pub(super) next_msg_id: u64,
    pub(super) last_post_at: Option<Instant>,
    pub(super) pending_sends: VecDeque<PendingSend>,
    pub(super) join_queue: VecDeque<String>,
    pub(super) pending_join: Option<String>,
    pub(super) last_join_sent: Option<Instant>,
    pub(super) was_connected: bool,
    pub(super) joined_before_disconnect: Vec<String>,
    pub(super) ws_tx: Option<mpsc::UnboundedSender<WsControl>>,
    pub(super) ws_rx: Option<mpsc::UnboundedReceiver<WsEvent>>,
    pub(super) log_store: LogStore,
    pub(super) settings_store: SettingsStore,
    pub(super) ad_coordinator: GlobalAdCoordinator,
}

impl ChatSession {
    pub fn new(
        account: String,
        password: String,
        own_character: String,
        host: String,
        log_store: LogStore,
        settings_store: SettingsStore,
        ad_coordinator: GlobalAdCoordinator,
        shared: SharedServerState,
    ) -> Self {
        let char_settings = settings_store.load_character(&own_character);
        let mut session = Self {
            account,
            password,
            own_character: own_character.clone(),
            account_characters: Vec::new(),
            host,
            status: ConnectionStatus::Disconnected,
            reconnect_at: None,
            last_connection_error: None,
            vars: ServerVars::default(),
            online_count: 0,
            shared,
            channels: HashMap::new(),
            official_channels: Vec::new(),
            open_rooms: Vec::new(),
            ignore_list: Vec::new(),
            op_list: Vec::new(),
            friend_list: Vec::new(),
            character_friend_list: Vec::new(),
            character_friends_set: HashSet::new(),
            friend_sources: HashMap::new(),
            bookmark_list: Vec::new(),
            console: Conversation::console(),
            private_convs: Vec::new(),
            channel_convs: Vec::new(),
            selected_key: CONSOLE_KEY.to_string(),
            nav_history: vec![CONSOLE_KEY.to_string()],
            nav_index: 0,
            char_settings,
            preferences: None,
            drafts: Default::default(),
            socket: None,
            search_results: Vec::new(),
            search_in_progress: false,
            search_error: None,
            pending_notifications: Vec::new(),
            pending_clipboard: None,
            unread_notes_count: 0,
            unread_notifications_count: 0,
            own_status: Status::Online,
            own_status_msg: String::new(),
            pre_idle_status: None,
            next_msg_id: 1,
            last_post_at: None,
            pending_sends: VecDeque::new(),
            join_queue: VecDeque::new(),
            pending_join: None,
            last_join_sent: None,
            was_connected: false,
            joined_before_disconnect: Vec::new(),
            ws_tx: None,
            ws_rx: None,
            log_store,
            settings_store,
            ad_coordinator,
        };
        session.reload_drafts();
        // Pre-populate pinned PM conversations
        let pinned_pms = session.char_settings.pinned_private.clone();
        for partner in pinned_pms {
            session.ensure_private_conversation(&partner);
        }
        session
    }

    pub(super) fn alloc_msg_id(&mut self) -> u64 {
        let id = self.next_msg_id;
        self.next_msg_id += 1;
        id
    }

    /// Seconds remaining until the next automatic reconnect attempt (0 if not waiting).
    pub fn reconnect_remaining_secs(&self) -> u64 {
        let Some(at) = self.reconnect_at else {
            return 0;
        };
        let rem = at.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            0
        } else {
            rem.as_secs() + u64::from(rem.subsec_nanos() > 0)
        }
    }

    /// Connect this character tab to F-Chat using the shared `ApiClient` & Tokio runtime.
    pub fn connect(&mut self, rt: &tokio::runtime::Handle, api: ApiClient) {
        self.disconnect();
        let (ctrl_tx, ctrl_rx) = mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = mpsc::unbounded_channel();
        self.ws_tx = Some(ctrl_tx);
        self.ws_rx = Some(evt_rx);
        self.status = ConnectionStatus::Connecting;
        self.reconnect_at = None;
        self.last_connection_error = None;

        let account = self.account.clone();
        let password = self.password.clone();
        let character = self.own_character.clone();
        let host = self.host.clone();

        // Fetch friends & bookmarks via HTTP API concurrently with WS handshake
        let api_fb = api.clone();
        let acc_fb = account.clone();
        let pw_fb = password.clone();
        let evt_fb = evt_tx.clone();
        rt.spawn(async move {
            if let Ok(friends) = api_fb.get_friends(&acc_fb, &pw_fb).await {
                let _ = evt_fb.send(WsEvent::FriendsLoaded(friends));
            }
            if let Ok(bookmarks) = api_fb.get_bookmarks(&acc_fb, &pw_fb).await {
                let _ = evt_fb.send(WsEvent::BookmarksLoaded(bookmarks));
            }
        });

        rt.spawn(ws::run_ws_loop(
            api, account, password, character, host, ctrl_rx, evt_tx,
        ));
    }

    pub fn disconnect(&mut self) {
        self.retire_search();
        while let Some(pending) = self.pending_sends.pop_back() {
            self.recover_pending(pending);
        }
        self.flush_drafts();
        if let Some(tx) = self.ws_tx.take() {
            let _ = tx.send(WsControl::Disconnect);
        }
        self.pending_join = None;
        self.ws_rx = None;
        self.status = ConnectionStatus::Disconnected;
        self.shared.mark_tab_disconnected(&self.own_character);
    }

    pub fn start_search(&mut self, request: fchat_protocol::FksRequest) -> bool {
        let (Some(socket), Some(tx)) = (self.socket, &self.ws_tx) else {
            return false;
        };
        if self.status != ConnectionStatus::Connected
            || self.search_in_progress
            || tx.send(WsControl::Search(socket, request)).is_err()
        {
            return false;
        }
        self.search_in_progress = true;
        self.search_error = None;
        self.search_results.clear();
        true
    }

    fn retire_search(&mut self) {
        self.socket = None;
        if std::mem::take(&mut self.search_in_progress) {
            self.search_error = Some("Disconnected during search. Retry when connected.".into());
        }
    }

    pub fn send_protocol(&mut self, cmd: ClientCommand) {
        if let ClientCommand::Fks(request) = cmd {
            self.start_search(request);
            return;
        }
        self.try_send_protocol(cmd);
    }

    fn try_send_protocol(&mut self, cmd: ClientCommand) -> bool {
        let Some(tx) = &self.ws_tx else {
            return false;
        };
        // ERR #26 omits the channel ID. Keep manual and automatic joins in
        // the same queue so only one channel can be awaiting a reply.
        if let ClientCommand::Jch { channel } = cmd {
            if self.pending_join.is_some() {
                self.join_queue.push_back(channel);
                return true;
            }
            let join = ClientCommand::Jch {
                channel: channel.clone(),
            };
            if tx.send(WsControl::Send(join)).is_err() {
                return false;
            }
            self.pending_join = Some(channel);
            self.last_join_sent = Some(Instant::now());
            return true;
        }
        tx.send(WsControl::Send(cmd)).is_ok()
    }

    /// Record an RP ad posted by `character` in `channel_id` (shared across all tabs).
    pub fn record_user_ad(
        &mut self,
        character: &str,
        channel_id: &str,
        channel_name: &str,
        time: chrono::DateTime<chrono::Utc>,
        text: &str,
    ) {
        self.shared
            .record_user_ad(character, channel_id, channel_name, time, text);
    }

    /// Return all recent RP ads seen from `character` across all tabs (newest first).
    pub fn ads_by_character(&self, character: &str) -> Vec<UserAdEntry> {
        self.shared.ads_by_character(character)
    }

    /// Return the count of cached RP ads for `character` without cloning.
    pub fn ad_count_by_character(&self, character: &str) -> usize {
        self.shared.ad_count_by_character(character)
    }

    /// Return joined channels that `character` is also currently in: `(channel_id, channel_name, member_count)`.
    pub fn shared_channels_with(&self, character: &str) -> Vec<(String, String, usize)> {
        let mut out: Vec<(String, String, usize)> = self
            .channel_convs
            .iter()
            .filter_map(|conv| {
                let cid = conv.channel_id.as_deref()?;
                let ch = self.channels.get(&cid.to_lowercase())?;
                let present = ch.members.contains_key(character)
                    || ch.members.keys().any(|k| k.eq_ignore_ascii_case(character));
                if present {
                    Some((cid.to_string(), conv.name.clone(), ch.members.len()))
                } else {
                    None
                }
            })
            .collect();
        out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        out
    }

    pub fn characters_read(&self) -> std::sync::RwLockReadGuard<'_, HashMap<String, Character>> {
        self.shared.characters_read()
    }

    pub fn characters_write(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, Character>> {
        self.shared.characters_write()
    }

    pub fn with_character<R>(&self, name: &str, f: impl FnOnce(&Character) -> R) -> Option<R> {
        self.shared.with_character(name, f)
    }

    pub fn get_character_cloned(&self, name: &str) -> Option<Character> {
        self.shared.get_character_cloned(name)
    }

    pub fn with_character_mut<R>(&self, name: &str, f: impl FnOnce(&mut Character) -> R) -> R {
        self.shared.with_character_mut(name, f)
    }

    pub fn is_character_friend(&self, name: &str) -> bool {
        self.character_friends_set.contains(&name.to_lowercase())
    }

    pub fn set_character_friend(&mut self, name: &str, is_friend: bool) {
        let low = name.to_lowercase();
        if is_friend {
            if self.character_friends_set.insert(low) {
                self.character_friend_list.push(name.to_string());
            }
        } else if self.character_friends_set.remove(&low) {
            self.character_friend_list
                .retain(|n| !n.eq_ignore_ascii_case(name));
        }
    }

    pub fn is_op_in_channel(&self, channel_id: &str, character: &str) -> bool {
        if self
            .with_character(character, |c| c.is_chat_op)
            .unwrap_or(false)
        {
            return true;
        }
        self.channels
            .get(&channel_id.to_lowercase())
            .map(|ch| ch.member_rank(character) > ChannelRank::Member)
            .unwrap_or(false)
    }

    /// Launch an ad campaign from Ad Center / Ad Launcher across target channels.
    pub fn launch_ad_campaign(
        &mut self,
        selected_tags: &[String],
        target_channel_ids: &[String],
        random_order: bool,
        timeout_mins: u64,
        interval_mins: u64,
    ) {
        let tag_set: HashSet<String> = selected_tags.iter().map(|t| t.to_lowercase()).collect();
        let matching_ads: Vec<String> = self
            .char_settings
            .ads
            .iter()
            .filter(|a| !a.disabled && !a.content.trim().is_empty())
            .filter(|a| {
                tag_set.is_empty() || a.tags.iter().any(|t| tag_set.contains(&t.to_lowercase()))
            })
            .map(|a| a.content.clone())
            .collect();

        let lfrp_flood = self.vars.lfrp_flood.max(600.0) as u64;
        for cid in target_channel_ids {
            let key = channel_conv_key(cid);
            if let Some(conv) = self.channel_convs.iter_mut().find(|c| c.key == key) {
                conv.ad_runner.start(
                    matching_ads.clone(),
                    random_order,
                    Duration::from_secs(timeout_mins * 60),
                    interval_mins * 60,
                    lfrp_flood,
                );
            }
        }
    }

    pub fn stop_all_ads(&mut self) {
        for conv in &mut self.channel_convs {
            conv.ad_runner.stop();
        }
    }

    pub fn has_active_ads(&self) -> bool {
        self.channel_convs.iter().any(|c| c.ad_runner.active)
    }

    pub fn is_ignored(&self, name: &str) -> bool {
        self.ignore_list
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
    }

    /// Return the names of your *other* characters (excluding the currently logged-in character)
    /// who are friends with `target_name`.
    pub fn other_friend_characters(&self, target_name: &str) -> Vec<&str> {
        let Some(sources) = self.friend_sources.get(&target_name.to_lowercase()) else {
            return Vec::new();
        };
        sources
            .iter()
            .filter(|s| !s.eq_ignore_ascii_case(&self.own_character))
            .map(String::as_str)
            .collect()
    }
}
