use super::{ChatSession, ConnectionStatus, WsControl, WsEvent, PIN_WATCHDOG_SECS};
use fchat_protocol::{
    ApiClient, ClientCommand, ServerCommand, CLIENT_NAME, CLIENT_VERSION, DIE_ERRORS, FATAL_ERRORS,
};
use fchat_storage::GeneralSettings;
use futures_util::{SinkExt, StreamExt};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::{debug, info, warn};

impl ChatSession {
    pub(super) fn handle_ws_event(
        &mut self,
        evt: WsEvent,
        general: &GeneralSettings,
        window_focused: bool,
    ) {
        match evt {
            WsEvent::SocketOpened(id) => {
                self.retire_search();
                self.socket = Some(id);
            }
            WsEvent::SocketCommand(id, cmd) => {
                if self.socket == Some(id) {
                    self.handle_server_command(cmd, general, window_focused);
                }
            }
            WsEvent::StatusChanged(new_status) => {
                if new_status != ConnectionStatus::Connected {
                    self.retire_search();
                }
                if self.status == ConnectionStatus::Connected && new_status != self.status {
                    self.pending_join = None;
                    for conv in &mut self.channel_convs {
                        conv.confirmed_socket = None;
                        conv.mode_confirmed_socket = None;
                        conv.authoritative_mode = None;
                    }
                    let mut remaining =
                        std::collections::VecDeque::with_capacity(self.pending_sends.len());
                    let mut cancelled = Vec::new();
                    while let Some(pending) = self.pending_sends.pop_front() {
                        if pending.is_ad {
                            cancelled.push(pending);
                        } else {
                            remaining.push_back(pending);
                        }
                    }
                    self.pending_sends = remaining;
                    for pending in cancelled {
                        if let Some(conv) = self.conversation_mut(&pending.conv_key) {
                            conv.error_text =
                                Some("Queued post was cancelled when disconnected.".into());
                        }
                        self.recover_pending(pending);
                    }
                    self.flush_drafts();
                }
                if matches!(
                    new_status,
                    ConnectionStatus::Reconnecting { .. } | ConnectionStatus::Disconnected
                ) && self.status == ConnectionStatus::Connected
                {
                    self.joined_before_disconnect = self
                        .channel_convs
                        .iter()
                        .filter_map(|c| c.channel_id.clone())
                        .collect();
                    // Mark everyone offline only if this was the last connected tab on this host
                    self.shared.mark_tab_disconnected(&self.own_character);
                    self.add_console_event("Disconnected from F-Chat server.", true, general);
                }
                if let ConnectionStatus::Reconnecting { attempt, wait_secs } = &new_status {
                    self.reconnect_at = Some(Instant::now() + Duration::from_secs(*wait_secs));
                    self.add_console_event(
                        format!("Reconnecting (attempt {attempt}) in {wait_secs}s..."),
                        true,
                        general,
                    );
                } else {
                    self.reconnect_at = None;
                }
                if new_status == ConnectionStatus::Connected {
                    self.last_connection_error = None;
                }
                if let ConnectionStatus::FatalError(err) = &new_status {
                    self.last_connection_error = Some(err.clone());
                    self.add_console_event(format!("Fatal connection error: {err}"), true, general);
                }
                self.status = new_status;
            }
            WsEvent::TransportError(err) => {
                self.last_connection_error = Some(err.clone());
                self.add_console_event(format!("Connection error: {err}"), true, general);
            }
            WsEvent::AccountCharacters(names) => self.account_characters = names,
            WsEvent::FriendsLoaded(pairs) => {
                self.friend_list.clear();
                self.character_friend_list.clear();
                self.character_friends_set.clear();
                self.friend_sources.clear();
                let mut friend_keys = HashSet::new();
                for p in pairs {
                    let dl = p.dest.to_lowercase();
                    if friend_keys.insert(dl.clone()) {
                        self.friend_list.push(p.dest.clone());
                    }
                    let sources = self.friend_sources.entry(dl.clone()).or_default();
                    if !sources.iter().any(|s| s.eq_ignore_ascii_case(&p.source)) {
                        sources.push(p.source.clone());
                    }
                    if p.source.eq_ignore_ascii_case(&self.own_character)
                        && self.character_friends_set.insert(dl.clone())
                    {
                        self.character_friend_list.push(p.dest.clone());
                    }
                    self.with_character_mut(&p.dest, |ch| {
                        ch.is_friend = true;
                    });
                }
                for sources in self.friend_sources.values_mut() {
                    sources.sort_by_key(|s| s.to_lowercase());
                }
            }
            WsEvent::BookmarksLoaded(bookmarks) => {
                self.bookmark_list = bookmarks.clone();
                for b in bookmarks {
                    self.with_character_mut(&b, |ch| {
                        ch.is_bookmarked = true;
                    });
                }
            }
        }
    }
}

pub(super) async fn run_ws_loop(
    api: ApiClient,
    account: String,
    password: String,
    character: String,
    host: String,
    mut ctrl_rx: mpsc::UnboundedReceiver<WsControl>,
    evt_tx: mpsc::UnboundedSender<WsEvent>,
) {
    let backoff_secs = [0u64, 10, 30, 60];
    let mut attempt: u32 = 0;
    let mut invalid_ticket: Option<String> = None;

    loop {
        if attempt > 0 {
            let wait = backoff_secs[(attempt as usize).min(backoff_secs.len() - 1)];
            let _ = evt_tx.send(WsEvent::StatusChanged(ConnectionStatus::Reconnecting {
                attempt,
                wait_secs: wait,
            }));
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
                ctrl = ctrl_rx.recv() => {
                    if matches!(ctrl, None | Some(WsControl::Disconnect)) {
                        let _ = evt_tx.send(WsEvent::StatusChanged(ConnectionStatus::Disconnected));
                        return;
                    }
                }
            }
        }

        let _ = evt_tx.send(WsEvent::StatusChanged(ConnectionStatus::Connecting));
        let ticket = match api
            .get_ticket(&account, &password, invalid_ticket.as_deref())
            .await
        {
            Ok(res) => {
                invalid_ticket = None;
                let names = res.characters.into_keys().collect();
                let _ = evt_tx.send(WsEvent::AccountCharacters(names));
                res.ticket
            }
            Err(e) => {
                let _ = evt_tx.send(WsEvent::TransportError(format!("Ticket error: {e}")));
                attempt += 1;
                continue;
            }
        };

        let ws_stream = match tokio_tungstenite::connect_async(&host).await {
            Ok((stream, _)) => stream,
            Err(e) => {
                let _ = evt_tx.send(WsEvent::TransportError(format!(
                    "WebSocket connect error: {e}"
                )));
                attempt += 1;
                continue;
            }
        };

        info!("WebSocket connected to {host} for character {character}");
        let (mut write, mut read) = ws_stream.split();

        let idn = ClientCommand::Idn {
            account: account.clone(),
            ticket: ticket.clone(),
            character: character.clone(),
            cname: format!("{CLIENT_NAME} ({})", std::env::consts::OS),
            cversion: CLIENT_VERSION.to_string(),
        };
        if let Ok(frame) = idn.encode() {
            if let Err(e) = write.send(WsMessage::Text(frame.into())).await {
                let _ = evt_tx.send(WsEvent::TransportError(format!("IDN send failed: {e}")));
                attempt += 1;
                continue;
            }
        }

        // The control and event queues outlive individual sockets during automatic retries.
        static NEXT_SOCKET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let socket = NEXT_SOCKET.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _ = evt_tx.send(WsEvent::SocketOpened(socket));
        let mut last_pin = Instant::now();
        let mut watchdog = tokio::time::interval(Duration::from_secs(10));
        let mut clean_disconnect = false;
        let mut fatal_die: Option<String> = None;

        loop {
            tokio::select! {
                _ = watchdog.tick() => {
                    if last_pin.elapsed() > Duration::from_secs(PIN_WATCHDOG_SECS) {
                        warn!("PIN watchdog expired (>90s) for {character}; reconnecting");
                        break;
                    }
                }
                ctrl = ctrl_rx.recv() => {
                    match ctrl {
                        None | Some(WsControl::Disconnect) => {
                            clean_disconnect = true;
                            let _ = write.close().await;
                            break;
                        }
                        Some(WsControl::Search(id, request)) => {
                            if id != socket { continue; }
                            let Ok(frame) = ClientCommand::Fks(request).encode() else { break };
                            if write.send(WsMessage::Text(frame.into())).await.is_err() { break; }
                        }
                        Some(WsControl::Send(cmd)) => {
                            if let Ok(frame) = cmd.encode() {
                                if let Err(e) = write.send(WsMessage::Text(frame.into())).await {
                                    warn!("WS write error: {e}");
                                    break;
                                }
                            }
                        }
                    }
                }
                incoming = read.next() => {
                    match incoming {
                        Some(Ok(WsMessage::Text(text))) => {
                            let s: &str = text.as_ref();
                            match ServerCommand::decode(s) {
                                Ok(ServerCommand::Pin) => {
                                    last_pin = Instant::now();
                                    if let Err(e) = write.send(WsMessage::Text("PIN".into())).await {
                                        warn!("PIN reply failed: {e}");
                                        break;
                                    }
                                }
                                Ok(cmd) => {
                                    if let ServerCommand::Nln { ref identity, .. } = cmd {
                                        if identity.eq_ignore_ascii_case(&character) {
                                            attempt = 0;
                                        }
                                    }
                                    if let ServerCommand::Err { number, ref message } = cmd {
                                        if number == 4 {
                                            invalid_ticket = Some(ticket.clone());
                                        }
                                        if DIE_ERRORS.contains(&number) {
                                            fatal_die = Some(format!("Error #{number}: {message}"));
                                            let _ = evt_tx.send(WsEvent::SocketCommand(socket, cmd));
                                            break;
                                        }
                                        if FATAL_ERRORS.contains(&number) {
                                            let _ = evt_tx.send(WsEvent::SocketCommand(socket, cmd));
                                            break;
                                        }
                                    }
                                    let _ = evt_tx.send(WsEvent::SocketCommand(socket, cmd));
                                }
                                Err(e) => {
                                    debug!("Frame decode warning: {e}");
                                }
                            }
                        }
                        Some(Ok(WsMessage::Ping(payload))) => {
                            let _ = write.send(WsMessage::Pong(payload)).await;
                        }
                        Some(Ok(WsMessage::Close(_))) | None => {
                            break;
                        }
                        Some(Err(e)) => {
                            let _ = evt_tx.send(WsEvent::TransportError(format!("WS read error: {e}")));
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }

        if clean_disconnect {
            let _ = evt_tx.send(WsEvent::StatusChanged(ConnectionStatus::Disconnected));
            return;
        }
        if let Some(msg) = fatal_die {
            let _ = evt_tx.send(WsEvent::StatusChanged(ConnectionStatus::FatalError(msg)));
            return;
        }
        attempt += 1;
    }
}
