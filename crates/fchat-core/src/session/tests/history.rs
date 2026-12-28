use super::{channel_conv_key, ChannelMode, LogMessageType, TestHarness};
use crate::{ChatMessage, ConversationKind, MAX_RING_MESSAGES};
use fchat_storage::LogRecord;

fn seed(h: &TestHarness, key: &str, count: usize, kind: impl Fn(usize) -> LogMessageType) {
    let time = chrono::Utc::now();
    let records = (0..count)
        .map(|i| LogRecord {
            time,
            msg_type: kind(i),
            sender: "Alice".into(),
            text: format!("line {i}"),
        })
        .collect::<Vec<_>>();
    h.session
        .log_store
        .write_records("Alice", key, key, &records)
        .unwrap();
}

#[test]
fn older_pages_survive_live_appends_and_reopen_after_trimming() {
    let mut h = TestHarness::new("Alice");
    seed(&h, "bob", 607, |_| LogMessageType::Message);
    let s = &mut h.session;
    s.ensure_private_conversation("Bob");
    s.select_conversation("bob");
    let conv = s.active_conversation();
    assert_eq!(conv.visible_messages().len(), 100);
    let read = conv.last_read_id;
    let activity = conv.last_activity;
    assert!(s.load_older_messages());
    assert_eq!(s.active_conversation().last_read_id, read);
    assert_eq!(s.active_conversation().last_activity, activity);
    let msg = ChatMessage::new(
        s.alloc_msg_id(),
        LogMessageType::Message,
        "Bob",
        "live",
        false,
    );
    s.active_conversation_mut().push_message(msg.clone());
    h.general.log_messages = true;
    s.maybe_log("bob", "Bob", ConversationKind::Private, &msg, &h.general);
    for _ in 0..2 {
        while s.load_older_messages() {}
        let rows = s.active_conversation().visible_messages();
        assert_eq!(rows.len(), 608);
        for (i, row) in rows.iter().take(607).enumerate() {
            assert_eq!(row.text, format!("line {i}"));
            assert!(row.is_own);
        }
        assert_eq!(rows.back().unwrap().id, msg.id);
        s.active_conversation_mut().release_history();
        assert_eq!(
            s.active_conversation().visible_messages().len(),
            MAX_RING_MESSAGES
        );
    }
    s.active_conversation_mut().clear();
    assert!(!s.load_older_messages());
}

#[test]
fn channel_modes_advance_independently_across_empty_pages() {
    let mut h = TestHarness::new("Alice");
    seed(&h, &channel_conv_key("Room"), 201, |i| match i {
        0 => LogMessageType::Warn,
        1..=100 => LogMessageType::Ad,
        _ => LogMessageType::Message,
    });
    let key = h.join_channel("Room", "Room");
    let s = &mut h.session;
    s.select_conversation(&key);
    for (mode, count) in [
        (ChannelMode::Chat, 101),
        (ChannelMode::Ads, 101),
        (ChannelMode::Both, 201),
    ] {
        s.active_conversation_mut().view_mode = mode;
        assert!(s.load_older_messages());
        assert!(s.load_older_messages());
        assert!(!s.load_older_messages());
        let rows = s.active_conversation().visible_messages();
        assert_eq!(rows.len(), count);
        assert_eq!(rows[0].text, "line 0");
    }
}

#[test]
fn evicted_live_record_can_be_read_past_unlogged_events() {
    let mut h = TestHarness::new("Alice");
    let s = &mut h.session;
    s.ensure_private_conversation("Bob");
    s.select_conversation("bob");
    h.general.log_messages = true;
    let msg = ChatMessage::new(
        s.alloc_msg_id(),
        LogMessageType::Message,
        "Bob",
        "first",
        false,
    );
    s.active_conversation_mut().push_message(msg.clone());
    s.maybe_log("bob", "Bob", ConversationKind::Private, &msg, &h.general);
    for _ in 0..=MAX_RING_MESSAGES {
        let event = ChatMessage::new(s.alloc_msg_id(), LogMessageType::Event, "", "status", false);
        s.active_conversation_mut().push_message(event);
    }
    assert!(s.load_older_messages());
    assert_eq!(s.active_conversation().visible_messages()[0].text, "first");
    assert!(!s.load_older_messages());
}
