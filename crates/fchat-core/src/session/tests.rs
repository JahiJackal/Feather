mod channel_lists;
mod drafts;
mod horizon;

use super::conversations::{merge_saved_order, move_item_relative};
use super::{ChatSession, ConnectionStatus, WsControl, WsEvent, POST_THROTTLE_MS};
use crate::conversation::{channel_conv_key, UnreadState, CONSOLE_KEY};
use crate::{GlobalAdCoordinator, SharedServerState};
use fchat_protocol::{
    ChannelMode, ChannelRank, ClientCommand, Gender, IgnPayload, ServerCommand, Status,
    TypingStatus,
};
use fchat_storage::{GeneralSettings, LogMessageType, LogStore, SettingsStore};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

struct TestHarness {
    session: ChatSession,
    ctrl_rx: mpsc::UnboundedReceiver<WsControl>,
    evt_tx: mpsc::UnboundedSender<WsEvent>,
    general: GeneralSettings,
    dir: PathBuf,
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        self.session.flush_drafts();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl TestHarness {
    fn new(own_character: &str) -> Self {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "feather-session-test-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let log_store = LogStore::new(dir.join("logs"));
        let settings_store = SettingsStore::new(dir.join("settings"));
        let mut session = ChatSession::new(
            "acct".into(),
            "pw".into(),
            own_character.into(),
            "wss://example.invalid".into(),
            log_store,
            settings_store,
            GlobalAdCoordinator::new(),
            SharedServerState::new(),
        );
        let (ctrl_tx, ctrl_rx) = mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = mpsc::unbounded_channel();
        session.ws_tx = Some(ctrl_tx);
        session.ws_rx = Some(evt_rx);
        session.status = ConnectionStatus::Connected;
        session.was_connected = true;
        session.shared.mark_tab_connected(own_character);

        let mut general = GeneralSettings::default();
        general.log_messages = false;
        general.log_channels = false;
        general.log_ads = false;

        Self {
            session,
            ctrl_rx,
            evt_tx,
            general,
            dir,
        }
    }

    fn drain_sent(&mut self) -> Vec<ClientCommand> {
        let mut out = Vec::new();
        while let Ok(ctrl) = self.ctrl_rx.try_recv() {
            if let WsControl::Send(cmd) = ctrl {
                out.push(cmd);
            }
        }
        out
    }

    fn join_channel(&mut self, channel: &str, title: &str) -> String {
        let own = self.session.own_character.clone();
        self.session.handle_server_command(
            ServerCommand::Jch {
                channel: channel.into(),
                character: own,
                title: title.into(),
            },
            &self.general,
            true,
        );
        channel_conv_key(channel)
    }
}

#[test]
fn test_move_item_relative_up_and_down() {
    let mut v = vec!["a", "b", "c", "d"];
    // Drag "d" before "b" -> ["a", "d", "b", "c"]
    assert!(move_item_relative(&mut v, |x| *x == "d", |x| *x == "b", false));
    assert_eq!(v, vec!["a", "d", "b", "c"]);

    // Drag "a" after "b" -> ["d", "b", "a", "c"]
    assert!(move_item_relative(&mut v, |x| *x == "a", |x| *x == "b", true));
    assert_eq!(v, vec!["d", "b", "a", "c"]);

    // Drag "b" after "d" is a no-op (already right after "d")
    assert!(!move_item_relative(&mut v, |x| *x == "b", |x| *x == "d", true));
    assert_eq!(v, vec!["d", "b", "a", "c"]);
}

#[test]
fn test_merge_saved_order_preserves_closed_items() {
    let cur = vec!["c".to_string(), "a".to_string()];
    let prev = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let merged = merge_saved_order(&cur, &prev, 10);
    assert_eq!(merged, vec!["c", "a", "b"]);
}

#[test]
fn test_throttle_queues_rapid_sends_and_drains_in_order() {
    let mut h = TestHarness::new("Alice");
    let key = h.join_channel("frontpage", "Frontpage");

    // First message sends immediately.
    h.session.conversation_mut(&key).unwrap().entered_chat = "first".into();
    h.session.send_input(&key, &h.general);

    // Second and third messages hit the post throttle and queue in FIFO order.
    h.session.conversation_mut(&key).unwrap().entered_chat = "second".into();
    h.session.send_input(&key, &h.general);
    h.session.conversation_mut(&key).unwrap().entered_chat = "third".into();
    h.session.send_input(&key, &h.general);

    assert_eq!(h.session.pending_sends.len(), 2);
    assert!(h.session.conversation(&key).unwrap().entered_chat.is_empty());
    let sent = h.drain_sent();
    assert_eq!(sent.len(), 1);
    assert!(matches!(&sent[0], ClientCommand::Msg { message, .. } if message == "first"));

    // While still throttled, tick() must not flush queued sends.
    assert!(!h.session.process_pending_sends(&h.general));
    assert_eq!(h.session.pending_sends.len(), 2);

    // Expire throttle -> sends "second", leaves "third" queued.
    h.session.last_post_at = Some(Instant::now() - Duration::from_millis(POST_THROTTLE_MS + 50));
    assert!(h.session.tick(&h.general, true));
    let sent = h.drain_sent();
    assert_eq!(sent.len(), 1);
    assert!(matches!(&sent[0], ClientCommand::Msg { message, .. } if message == "second"));
    assert_eq!(h.session.pending_sends.len(), 1);

    // Expire throttle again -> sends "third".
    h.session.last_post_at = Some(Instant::now() - Duration::from_millis(POST_THROTTLE_MS + 50));
    assert!(h.session.tick(&h.general, true));
    let sent = h.drain_sent();
    assert_eq!(sent.len(), 1);
    assert!(matches!(&sent[0], ClientCommand::Msg { message, .. } if message == "third"));
    assert!(h.session.pending_sends.is_empty());
}

#[test]
fn test_disconnect_and_reconnect_with_queued_messages() {
    let mut h = TestHarness::new("Alice");
    let key = h.join_channel("frontpage", "Frontpage");

    h.session.conversation_mut(&key).unwrap().entered_chat = "one".into();
    h.session.send_input(&key, &h.general);
    h.session.conversation_mut(&key).unwrap().entered_chat = "two".into();
    h.session.send_input(&key, &h.general);
    let _ = h.drain_sent();
    assert_eq!(h.session.pending_sends.len(), 1);

    // Unexpected drop into Reconnecting pauses draining even after throttle window passes.
    h.session.handle_ws_event(
        WsEvent::StatusChanged(ConnectionStatus::Reconnecting {
            attempt: 1,
            wait_secs: 10,
        }),
        &h.general,
        true,
    );
    h.session.last_post_at = Some(Instant::now() - Duration::from_millis(POST_THROTTLE_MS + 50));
    assert!(!h.session.process_pending_sends(&h.general));
    assert_eq!(h.session.pending_sends.len(), 1);
    assert!(h.session.reconnect_remaining_secs() > 0);

    // Reconnecting via self NLN resumes draining queued sends.
    h.session.handle_server_command(
        ServerCommand::Nln {
            identity: "Alice".into(),
            gender: Gender::Female,
            status: Status::Online,
        },
        &h.general,
        true,
    );
    assert_eq!(h.session.status, ConnectionStatus::Connected);
    let _ = h.drain_sent(); // CHA / ORS
    assert!(h.session.process_pending_sends(&h.general));
    let sent = h.drain_sent();
    assert!(matches!(&sent[0], ClientCommand::Msg { message, .. } if message == "two"));

    // Explicit disconnect() clears any queued messages.
    h.session.conversation_mut(&key).unwrap().entered_chat = "three".into();
    h.session.send_input(&key, &h.general);
    assert_eq!(h.session.pending_sends.len(), 1);
    h.session.disconnect();
    assert_eq!(h.session.status, ConnectionStatus::Disconnected);
    assert!(h.session.pending_sends.is_empty());
}

#[test]
fn test_reconnect_restores_status_and_rejoins_channels() {
    let mut h = TestHarness::new("Alice");
    h.join_channel("frontpage", "Frontpage");
    h.join_channel("rp_lounge", "RP Lounge");
    h.session.own_status = Status::Looking;
    h.session.own_status_msg = "Open for RP!".into();

    // Drop connection -> saves joined channels.
    h.evt_tx
        .send(WsEvent::StatusChanged(ConnectionStatus::Reconnecting {
            attempt: 1,
            wait_secs: 10,
        }))
        .unwrap();
    assert!(h.session.tick(&h.general, true));
    assert_eq!(h.session.joined_before_disconnect.len(), 2);

    // Reconnect via self NLN -> restores STA and queues both channels.
    h.evt_tx
        .send(WsEvent::ServerCmd(ServerCommand::Nln {
            identity: "Alice".into(),
            gender: Gender::Female,
            status: Status::Online,
        }))
        .unwrap();
    assert!(h.session.tick(&h.general, true));

    let sent = h.drain_sent();
    assert!(sent.iter().any(|c| matches!(
        c,
        ClientCommand::Sta { status: Status::Looking, statusmsg } if statusmsg == "Open for RP!"
    )));
    // First channel joins on the same tick; second joins after 100ms stagger.
    assert!(sent
        .iter()
        .any(|c| matches!(c, ClientCommand::Jch { channel } if channel == "frontpage")));
    h.session.last_join_sent = Some(Instant::now() - Duration::from_millis(200));
    assert!(h.session.tick(&h.general, true));
    let sent2 = h.drain_sent();
    assert!(sent2
        .iter()
        .any(|c| matches!(c, ClientCommand::Jch { channel } if channel == "rp_lounge")));
}

#[test]
fn test_incoming_msg_highlights_unread_ignore_and_op_warn() {
    let mut h = TestHarness::new("Alice");
    let key = h.join_channel("frontpage", "Frontpage");
    h.session.selected_key = CONSOLE_KEY.to_string();

    // Make Bob a channel op and Eve ignored.
    h.session.handle_server_command(
        ServerCommand::Col {
            channel: "frontpage".into(),
            oplist: vec!["Owner".into(), "Bob".into()],
        },
        &h.general,
        true,
    );
    h.session.handle_server_command(
        ServerCommand::Ign(IgnPayload::Add("Eve".into())),
        &h.general,
        true,
    );

    // Ignored user's message is dropped.
    h.session.handle_server_command(
        ServerCommand::Msg {
            character: "Eve".into(),
            message: "hey Alice".into(),
            channel: "frontpage".into(),
        },
        &h.general,
        true,
    );
    assert!(h.session.conversation(&key).unwrap().chat_messages.is_empty());

    // Op warning mentioning Alice sets Warn type, highlight, unread mention, and notification.
    h.session.handle_server_command(
        ServerCommand::Msg {
            character: "Bob".into(),
            message: "/warn Please check with Alice".into(),
            channel: "frontpage".into(),
        },
        &h.general,
        true,
    );
    let conv = h.session.conversation(&key).unwrap();
    assert_eq!(conv.chat_messages.len(), 1);
    let msg = &conv.chat_messages[0];
    assert_eq!(msg.msg_type, LogMessageType::Warn);
    assert!(msg.is_highlight);
    assert_eq!(conv.unread, UnreadState::Mention);
    assert_eq!(h.session.total_unread_mentions(), 1);
    assert_eq!(h.session.pending_notifications.len(), 1);
}

#[test]
fn test_incoming_pri_opens_pm_notifies_and_notifies_ignored() {
    let mut h = TestHarness::new("Alice");
    h.session.handle_server_command(
        ServerCommand::Ign(IgnPayload::Add("Troll".into())),
        &h.general,
        true,
    );

    // Ignored PM is dropped and sends IgnNotify.
    h.session.handle_server_command(
        ServerCommand::Pri {
            character: "Troll".into(),
            message: "spam".into(),
        },
        &h.general,
        true,
    );
    assert!(h.session.conversation("troll").is_none());
    let sent = h.drain_sent();
    assert!(matches!(&sent[0], ClientCommand::IgnNotify { character } if character == "Troll"));

    // Normal PM opens conversation, marks mention unread, and pushes notification.
    h.session.handle_server_command(
        ServerCommand::Pri {
            character: "Bob".into(),
            message: "/me waves".into(),
        },
        &h.general,
        true,
    );
    let conv = h.session.conversation("bob").unwrap();
    assert_eq!(conv.visible_messages().len(), 1);
    assert_eq!(conv.visible_messages()[0].msg_type, LogMessageType::Action);
    assert_eq!(conv.visible_messages()[0].text, "waves");
    assert_eq!(conv.unread, UnreadState::Mention);
    assert_eq!(conv.typing_status, TypingStatus::Clear);
    assert_eq!(h.session.pending_notifications.len(), 1);
}

#[test]
fn test_incoming_lrp_filters_vanished_and_records_visible_ad() {
    let mut h = TestHarness::new("Alice");
    let key = h.join_channel("rp_lounge", "RP Lounge");
    h.general.vanished_users.push("Ghost".into());

    // Vanished user's ad is suppressed.
    h.session.handle_server_command(
        ServerCommand::Lrp {
            character: "Ghost".into(),
            message: "hidden ad".into(),
            channel: "rp_lounge".into(),
        },
        &h.general,
        true,
    );
    assert_eq!(h.session.ad_count_by_character("Ghost"), 0);
    assert!(h.session.conversation(&key).unwrap().ad_messages.is_empty());

    // Normal user's ad is stored in conversation and shared ad cache.
    h.session.handle_server_command(
        ServerCommand::Lrp {
            character: "Bob".into(),
            message: "Looking for adventure!".into(),
            channel: "rp_lounge".into(),
        },
        &h.general,
        true,
    );
    assert_eq!(h.session.ad_count_by_character("Bob"), 1);
    assert_eq!(h.session.conversation(&key).unwrap().ad_messages.len(), 1);
}

#[test]
fn test_presence_updates_status_cards_and_clears_channel_members() {
    let mut h = TestHarness::new("Alice");
    h.general.pm_status_messages = true;
    h.join_channel("frontpage", "Frontpage");
    let pm_key = h.session.ensure_private_conversation("Bob");

    h.session.handle_server_command(
        ServerCommand::Ich {
            users: vec!["Alice".into(), "Bob".into()],
            channel: "frontpage".into(),
            mode: ChannelMode::Both,
        },
        &h.general,
        true,
    );
    assert_eq!(h.session.shared_channels_with("Bob").len(), 1);

    // Status change appends PM event and deduplicates identical repeats.
    for _ in 0..2 {
        h.session.handle_server_command(
            ServerCommand::Sta {
                status: Status::Busy,
                character: "Bob".into(),
                statusmsg: "In a scene".into(),
            },
            &h.general,
            true,
        );
    }
    let pm = h.session.conversation(&pm_key).unwrap();
    assert_eq!(pm.visible_messages().len(), 1);
    assert!(pm.visible_messages()[0].text.contains("Busy"));

    // Sign out removes Bob from channel roster and appends sign-out card.
    h.session.handle_server_command(
        ServerCommand::Fln {
            character: "Bob".into(),
        },
        &h.general,
        true,
    );
    assert!(h.session.shared_channels_with("Bob").is_empty());
    let bob = h.session.get_character_cloned("Bob").unwrap();
    assert_eq!(bob.status, Status::Offline);
    assert_eq!(bob.status_text.capacity(), 0);
    assert_eq!(
        h.session.conversation(&pm_key).unwrap().visible_messages().len(),
        2
    );
}

#[test]
fn test_channel_ops_kick_and_navigation() {
    let mut h = TestHarness::new("Alice");
    let ch1 = h.join_channel("ch1", "Channel One");
    let ch2 = h.join_channel("ch2", "Channel Two");

    h.session.handle_server_command(
        ServerCommand::Ich {
            users: vec!["Alice".into(), "Bob".into()],
            channel: "ch1".into(),
            mode: ChannelMode::Chat,
        },
        &h.general,
        true,
    );
    h.session.handle_server_command(
        ServerCommand::Coa {
            character: "Bob".into(),
            channel: "ch1".into(),
        },
        &h.general,
        true,
    );
    assert!(h.session.is_op_in_channel("ch1", "Bob"));
    assert_eq!(
        h.session.channels["ch1"].members["Bob"].rank,
        ChannelRank::Op
    );
    h.session.handle_server_command(
        ServerCommand::Cor {
            character: "Bob".into(),
            channel: "ch1".into(),
        },
        &h.general,
        true,
    );
    assert!(!h.session.is_op_in_channel("ch1", "Bob"));

    // Navigation history back/forward + mark_all_read.
    h.session.select_conversation(&ch1);
    h.session.select_conversation(&ch2);
    assert_eq!(h.session.selected_key, ch2);
    h.session.navigate_back();
    assert_eq!(h.session.selected_key, ch1);
    h.session.navigate_forward();
    assert_eq!(h.session.selected_key, ch2);

    // Kicking self removes channel and falls back to console.
    h.session.handle_server_command(
        ServerCommand::Cku {
            operator: "Owner".into(),
            channel: "ch2".into(),
            character: "Alice".into(),
        },
        &h.general,
        true,
    );
    assert!(h.session.conversation(&ch2).is_none());
    assert_eq!(h.session.selected_key, CONSOLE_KEY);

    h.session.console.mark_unread(true);
    assert!(h.session.has_any_unread());
    h.session.mark_all_read();
    assert!(!h.session.has_any_unread());
}
