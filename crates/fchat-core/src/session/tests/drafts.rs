use super::{ChatSession, ConnectionStatus, Duration, Instant, TestHarness, WsEvent};

fn reopen(h: &TestHarness, name: &str) -> ChatSession {
    ChatSession::new(
        "test".into(),
        String::new(),
        name.into(),
        "wss://example.invalid".into(),
        h.session.log_store.clone(),
        h.session.settings_store.clone(),
        h.session.ad_coordinator.clone(),
        h.session.shared.clone(),
    )
}

#[test]
fn autosave_survives_restart_without_any_shutdown_hook() {
    let mut h = TestHarness::new("Owner");
    let key = h.session.ensure_private_conversation("Other");
    let text = "Hello 🪶\n[b]unfinished[/b]  ";
    h.session.conversation_mut(&key).unwrap().entered_chat = text.into();
    h.session.console.entered_chat = "/status ".into();
    h.session.tick(&h.general, true);
    // Read via a fresh session before the original can disconnect, drop or flush on close.
    for _ in 0..2 {
        let mut recovered = reopen(&h, "Owner");
        assert_eq!(recovered.console.entered_chat, "/status ");
        recovered.ensure_private_conversation("Other");
        assert_eq!(recovered.conversation(&key).unwrap().entered_chat, text);
    }
    let mut other = reopen(&h, "Elsewhere");
    other.ensure_private_conversation("Other");
    assert_eq!(other.conversation(&key).unwrap().entered_chat, "");
    assert!(h.drain_sent().is_empty());
}

#[test]
fn closing_and_rejoining_before_next_save_keeps_both_inputs() {
    let mut h = TestHarness::new("Owner");
    let key = h.join_channel("Lobby", "Lobby");
    let conv = h.session.conversation_mut(&key).unwrap();
    conv.entered_chat = "chat".into();
    conv.entered_ad = "ad".into();
    h.session.close_conversation(&key);
    h.join_channel("Lobby", "Lobby");
    let conv = h.session.conversation_mut(&key).unwrap();
    assert_eq!(conv.entered_chat, "chat");
    assert_eq!(conv.entered_ad, "ad");
    conv.entered_chat.clear();
    h.session.disconnect();
    h.session.reload_drafts();
    h.join_channel("Lobby", "Lobby");
    let conv = h.session.conversation(&key).unwrap();
    assert_eq!(conv.entered_chat, "");
    assert_eq!(conv.entered_ad, "ad");
}

#[test]
fn disconnect_and_failed_send_keep_text_and_success_removes_it() {
    let mut h = TestHarness::new("Owner");
    let key = h.session.ensure_private_conversation("Other");
    h.session.conversation_mut(&key).unwrap().entered_chat = "hello".into();
    h.session.handle_ws_event(
        WsEvent::StatusChanged(ConnectionStatus::Disconnected),
        &h.general,
        true,
    );
    h.session.send_input(&key, &h.general);
    let mut recovered = reopen(&h, "Owner");
    recovered.ensure_private_conversation("Other");
    assert_eq!(recovered.conversation(&key).unwrap().entered_chat, "hello");
    h.session.status = ConnectionStatus::Connected;
    h.session.send_input(&key, &h.general);
    assert!(h
        .session
        .settings_store
        .load_drafts("Owner")
        .unwrap()
        .is_empty());
}

#[test]
fn queued_send_cannot_erase_newer_text_or_an_ad() {
    let mut h = TestHarness::new("Owner");
    let key = h.join_channel("Lobby", "Lobby");
    h.session.last_post_at = Some(Instant::now());
    h.session.conversation_mut(&key).unwrap().entered_chat = "queued".into();
    h.session.send_input(&key, &h.general);
    let conv = h.session.conversation_mut(&key).unwrap();
    conv.entered_chat = "next".into();
    conv.entered_ad = "other buffer".into();
    conv.is_sending_ads = true;
    h.session.last_post_at = Some(Instant::now() - Duration::from_secs(3));
    assert!(h.session.process_pending_sends(&h.general));
    let conv = h.session.conversation(&key).unwrap();
    assert_eq!(conv.entered_chat, "next");
    assert_eq!(conv.entered_ad, "other buffer");
    h.session.flush_drafts();
}

#[test]
fn opt_out_preserves_existing_files_without_loading_or_writing_new_drafts() {
    let h = TestHarness::new("Owner");
    let mut settings = h.general.clone();
    settings.save_drafts = false;
    h.session.settings_store.save_general(&settings).unwrap();
    h.session
        .settings_store
        .import_drafts("Owner", br#"{"_":{"key":"_","message":"old"}}"#)
        .unwrap();
    let mut off = reopen(&h, "Owner");
    assert!(off.console.entered_chat.is_empty());
    off.console.entered_chat = "private".into();
    drop(off);
    settings.save_drafts = true;
    h.session.settings_store.save_general(&settings).unwrap();
    assert_eq!(reopen(&h, "Owner").console.entered_chat, "old");
}

#[test]
fn autosaved_text_survives_process_exit_without_drop() {
    const CHILD_DIR: &str = "FEATHER_DRAFT_TEST_CHILD_DIR";
    if let Some(dir) = std::env::var_os(CHILD_DIR) {
        let dir = std::path::PathBuf::from(dir);
        let mut session = ChatSession::new(
            "test".into(),
            String::new(),
            "Owner".into(),
            "wss://example.invalid".into(),
            super::LogStore::new(dir.join("logs")),
            super::SettingsStore::new(dir.join("settings")),
            super::GlobalAdCoordinator::new(),
            super::SharedServerState::new(),
        );
        session.console.entered_chat = "/unfinished".into();
        session.tick(&super::GeneralSettings::default(), false);
        // Skip all Rust destructors, including ChatSession's final flush.
        std::process::exit(0);
    }
    let h = TestHarness::new("Owner");
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "session::tests::drafts::autosaved_text_survives_process_exit_without_drop",
        ])
        .env(CHILD_DIR, &h.dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(reopen(&h, "Owner").console.entered_chat, "/unfinished");
}

#[test]
fn closed_transport_keeps_unsent_input_even_before_status_changes() {
    let mut h = TestHarness::new("Owner");
    let key = h.session.ensure_private_conversation("Other");
    h.ctrl_rx.close();
    h.session.conversation_mut(&key).unwrap().entered_chat = "still here".into();
    h.session.send_input(&key, &h.general);
    assert_eq!(
        h.session.conversation(&key).unwrap().entered_chat,
        "still here"
    );
    let mut recovered = reopen(&h, "Owner");
    recovered.ensure_private_conversation("Other");
    assert_eq!(
        recovered.conversation(&key).unwrap().entered_chat,
        "still here"
    );
}

#[test]
fn remote_clear_survives_autosave_without_replacing_a_live_ad() {
    let mut h = TestHarness::new("Owner");
    let key = h.join_channel("Lobby", "Lobby");
    let conv = h.session.conversation_mut(&key).unwrap();
    conv.entered_chat = "sent on laptop".into();
    conv.entered_ad = "original".into();
    h.session.flush_drafts();

    let store = h.session.settings_store.clone();
    let mut disk = store.load_drafts("Owner").unwrap();
    disk.update(&key, "", "peer ad");
    store.save_drafts("Owner", &mut disk).unwrap();
    h.session.conversation_mut(&key).unwrap().entered_ad = "still typing".into();
    h.session.refresh_synced_drafts();
    let conv = h.session.conversation(&key).unwrap();
    assert!(conv.entered_chat.is_empty());
    assert_eq!(conv.entered_ad, "still typing");
    h.session.flush_drafts();
    assert_eq!(
        store.load_drafts("Owner").unwrap().input(&key),
        ("", "still typing")
    );
}

#[test]
fn remote_edit_follows_unchanged_input_but_respects_local_erasure() {
    let mut h = TestHarness::new("Owner");
    let key = h.join_channel("Lobby", "Lobby");
    let conv = h.session.conversation_mut(&key).unwrap();
    conv.entered_chat = "old chat".into();
    conv.entered_ad = "old ad".into();
    h.session.flush_drafts();

    let store = h.session.settings_store.clone();
    let mut disk = store.load_drafts("Owner").unwrap();
    disk.update(&key, "new chat", "new ad");
    store.save_drafts("Owner", &mut disk).unwrap();
    h.session
        .conversation_mut(&key)
        .unwrap()
        .entered_chat
        .clear();
    h.session.refresh_synced_drafts();
    h.session.flush_drafts();
    assert_eq!(
        store.load_drafts("Owner").unwrap().input(&key),
        ("", "new ad")
    );
}

#[test]
fn autosave_between_sync_and_repaint_does_not_resurrect_the_other_buffer() {
    let mut h = TestHarness::new("Owner");
    let key = h.join_channel("Lobby", "Lobby");
    h.session.conversation_mut(&key).unwrap().entered_chat = "sent elsewhere".into();
    h.session.flush_drafts();
    let store = h.session.settings_store.clone();
    let mut disk = store.load_drafts("Owner").unwrap();
    disk.update(&key, "", "");
    store.save_drafts("Owner", &mut disk).unwrap();

    // Session tick can autosave before the app consumes a pending sync update.
    h.session.conversation_mut(&key).unwrap().entered_ad = "local ad".into();
    h.session.flush_drafts();
    h.session.refresh_synced_drafts();
    h.session.flush_drafts();
    assert_eq!(
        store.load_drafts("Owner").unwrap().input(&key),
        ("", "local ad")
    );
}
