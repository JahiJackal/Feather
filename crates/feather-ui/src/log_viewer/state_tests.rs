use super::state::{classify_conversation, LogViewerState, LoggedConvKind};
use chrono::Utc;
use fchat_core::CONSOLE_KEY;
use fchat_storage::{LogMessageType, LogRecord, LogStore};

fn make_record(sender: &str, text: &str) -> LogRecord {
    LogRecord {
        time: Utc::now(),
        msg_type: LogMessageType::Message,
        sender: sender.into(),
        text: text.into(),
    }
}

#[test]
fn classify_conversation_kinds() {
    assert_eq!(classify_conversation(CONSOLE_KEY), LoggedConvKind::Console);
    assert_eq!(classify_conversation("#frontpage"), LoggedConvKind::Channel);
    assert_eq!(classify_conversation("alice"), LoggedConvKind::Private);
}

#[test]
fn visible_window_starts_at_newest_messages() {
    let mut st = LogViewerState::default();
    st.reset_feed_view();
    assert_eq!(st.visible_window(50), (0, 0));
    assert_eq!(st.visible_window(500), (300, 300));

    st.load_older(500);
    assert_eq!(st.visible_window(500), (100, 100));

    st.load_all(500);
    assert_eq!(st.visible_window(500), (0, 0));
}

#[test]
fn filtered_characters_matches_case_insensitively() {
    let mut st = LogViewerState {
        cached_chars: vec![
            "Aurelia Vance".into(),
            "Cinder Vale".into(),
            "Vespera Nightshade".into(),
        ],
        char_filter: "val".into(),
        ..Default::default()
    };
    assert_eq!(st.filtered_characters(), vec!["Cinder Vale".to_string()]);

    st.char_filter = "  V ".into();
    assert_eq!(
        st.filtered_characters(),
        vec!["Aurelia Vance", "Cinder Vale", "Vespera Nightshade"]
    );

    st.select_character("Cinder Vale".into());
    assert!(st.char_filter.is_empty());
}

#[test]
fn filtered_indices_matches_sender_and_text_case_insensitively() {
    let mut st = LogViewerState {
        records: vec![
            make_record("Alice", "Hello world"),
            make_record("Bob", "Good morning"),
            make_record("Charlie", "ALICE called"),
        ],
        search: "alice".into(),
        ..Default::default()
    };
    assert_eq!(st.filtered_indices(), vec![0, 2]);

    st.search.clear();
    assert_eq!(st.filtered_indices(), vec![0, 1, 2]);
}

#[test]
fn step_day_navigates_newest_first_days() {
    let mut st = LogViewerState {
        days: vec![200, 199, 198],
        day: Some(199),
        ..Default::default()
    };
    st.step_day(true);
    assert_eq!(st.day, Some(200));
    st.step_day(true);
    assert_eq!(st.day, Some(200)); // clamped at newest

    st.step_day(false);
    assert_eq!(st.day, Some(199));
    st.step_day(false);
    assert_eq!(st.day, Some(198));
    st.step_day(false);
    assert_eq!(st.day, Some(198)); // clamped at oldest
}

#[test]
fn sync_with_store_loads_days_newest_first_and_starts_at_bottom() {
    let dir = std::env::temp_dir().join(format!("feather_lv_test_{}", uuid::Uuid::new_v4()));
    let store = LogStore::new(&dir);
    let t1 = chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap();
    let t2 = chrono::DateTime::from_timestamp(1_700_200_000, 0).unwrap();
    store
        .append(
            "Alice",
            "bob",
            "Bob",
            &LogRecord {
                time: t1,
                msg_type: LogMessageType::Message,
                sender: "Bob".into(),
                text: "Older".into(),
            },
        )
        .unwrap();
    store
        .append(
            "Alice",
            "bob",
            "Bob",
            &LogRecord {
                time: t2,
                msg_type: LogMessageType::Message,
                sender: "Alice".into(),
                text: "Newer".into(),
            },
        )
        .unwrap();

    let mut st = LogViewerState::default();
    st.open_for("Alice".into(), "bob".into());
    st.sync_with_store(&store, Some("Alice"));

    assert_eq!(st.records.len(), 2);
    assert_eq!(st.records[0].text, "Older");
    assert_eq!(st.records[1].text, "Newer");
    assert!(st.scroll_to_bottom);
    assert!(st.days.len() >= 2);
    assert!(st.days[0] > st.days[1]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn general_open_falls_back_but_header_shortcut_can_switch_to_the_only_history() {
    let dir = tempfile::tempdir().unwrap();
    let store = LogStore::new(dir.path());
    store
        .append("Alice", "bob", "Bob", &make_record("Bob", "hello"))
        .unwrap();
    let mut st = LogViewerState::default();
    st.open_general(Some("Other"));
    st.sync_with_store(&store, Some("Other"));
    assert_eq!(st.character, "Alice");
    assert_eq!(st.records.len(), 1);
    assert!(!st.has_character_switcher());

    st.open_for("Other".into(), "bob".into());
    st.sync_with_store(&store, Some("Other"));
    assert_eq!(st.character, "Other");
    assert!(st.records.is_empty());
    assert!(st.has_character_switcher());
    st.open_general(Some("Other"));
    st.sync_with_store(&store, None);
    assert_eq!(st.character, "Alice");
    assert_eq!(st.records.len(), 1);

    st.invalidate();
    st.sync_with_store(&LogStore::new(dir.path().join("empty")), None);
    assert!(st.cached_convs.is_empty());
    assert!(st.records.is_empty());
    assert!(st.matches.is_empty());
}

#[test]
fn search_and_copy_refresh_together_on_same_length_reload() {
    let mut st = LogViewerState {
        records: vec![make_record("Alice", "hello"), make_record("Bob", "hi")],
        ..Default::default()
    };
    st.search = "hello".into();
    st.refresh_search();
    assert_eq!(st.matches, [0]);
    assert!(st.format_copy_dump().contains("Alice: hello"));
    st.records[0].text = "other".into();
    st.reset_feed_view();
    assert!(st.format_copy_dump().is_empty());
}

#[test]
fn sidebar_filter_reloads_when_only_the_conversation_list_changes() {
    let dir = tempfile::tempdir().unwrap();
    let store = LogStore::new(dir.path());
    store
        .append("Alice", "bob", "Bob", &make_record("Bob", "hello"))
        .unwrap();
    store
        .append("Alice", "#bob", "Bob's room", &make_record("Bob", "hello"))
        .unwrap();
    let mut st = LogViewerState::default();
    st.open_general(None);
    st.sync_with_store(&store, None);
    st.conv_filter = "BOB".into();
    st.refresh_conversation_filter();
    assert_eq!(st.conversation_counts, (1, 1));
    assert_eq!(st.conversation_matches.len(), 2);
    st.conv_kind_filter = super::state::ConvFilterKind::Channels;
    st.refresh_conversation_filter();
    assert_eq!(st.conversation_matches.len(), 1);
    store
        .append(
            "Alice",
            "#another",
            "Another Bob",
            &make_record("Bob", "hello"),
        )
        .unwrap();
    st.invalidate();
    st.sync_with_store(&store, None);
    st.refresh_conversation_filter();
    assert_eq!(st.conversation_counts, (1, 2));
    assert_eq!(st.conversation_matches.len(), 2);
}
