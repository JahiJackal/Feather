use super::*;

#[test]
fn background_tick_slows_when_paused_and_opening_conversation_cancels_notification() {
    assert_eq!(tick_delay(Some(Instant::now())), Duration::from_millis(120));
    assert_eq!(
        tick_delay(Some(Instant::now() - Duration::from_secs(5))),
        Duration::from_millis(750)
    );
    assert_eq!(tick_delay(None), Duration::from_millis(750));
    assert_eq!(connection_label(&ConnectionStatus::Connected), "Connected");
    assert_eq!(
        connection_label(&ConnectionStatus::Connecting),
        "Connecting…"
    );

    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Alice".into());
    let cancelled = Arc::new(Mutex::new(Vec::<String>::new()));
    let c = cancelled.clone();
    live.bg.cancel = Arc::new(move |key| c.lock().unwrap().push(key.to_owned()));
    let cleared = Arc::new(Mutex::new(Vec::<String>::new()));
    let c = cleared.clone();
    live.bg.clear_character = Arc::new(move |owner| c.lock().unwrap().push(owner.to_owned()));
    live.finish(Prompt::Private, "SBob");
    assert_eq!(cancelled.lock().unwrap().as_slice(), ["Alice\nbob"]);
    live.screen = Screen::Chats;
    assert!(live.open_conversation("bob"));
    assert!(live.screen == Screen::Feed);
    assert!(!live.open_conversation("missing"));
    assert_eq!(
        cancelled.lock().unwrap().as_slice(),
        ["Alice\nbob", "Alice\nbob"]
    );
    drop(live);
    assert_eq!(cleared.lock().unwrap().as_slice(), ["Alice"]);
}

#[test]
fn synced_general_settings_survive_reopening_and_keep_mobile_overrides_local() {
    use fchat_storage::sync_pins::{PinsSnapshot, SyncUpdate};
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(dir.path());
    store
        .save_general(&GeneralSettings {
            highlight_words: vec!["first".into()],
            always_notify: true,
            save_login: true,
            auto_login: true,
            log_messages: false,
            log_channels: false,
            log_ads: true,
            ..Default::default()
        })
        .unwrap();
    let open = |name: &str| Live::new(dir.path(), "acct".into(), String::new(), name.into());
    let mut alice = open("Alice");
    let before = PinsSnapshot::read(&store).unwrap();
    let mut after = before.clone();
    after.highlight_words = vec!["second".into()];
    after.vanished_users = vec!["Hidden".into()];
    assert!(after.apply(&store, &before).unwrap());
    alice.apply_update(&SyncUpdate { before, after });

    let verify = |live: &Live| {
        let session = live.session.lock().unwrap();
        let settings = &session.settings;
        assert_eq!(settings.highlight_words, ["second"]);
        assert!(settings.is_vanished("hidden") && settings.always_notify);
        assert!(settings.log_messages && settings.log_channels && !settings.log_ads);
        assert!(!settings.save_login && !settings.auto_login);
    };
    verify(&alice);
    verify(&open("Nova"));
    drop(alice);
    verify(&open("Alice"));
    let saved = store.try_load_general().unwrap();
    assert!(!saved.log_messages && !saved.log_channels && saved.log_ads);
    assert!(saved.save_login && saved.auto_login);
}

#[test]
fn presence_is_shared_only_within_an_account_and_host() {
    let dir = tempfile::tempdir().unwrap();
    let mut account = SharedSessions::default();
    let create = |shared: &mut SharedSessions, name: &str| {
        shared.create(dir.path(), "acct".into(), String::new(), name.into())
    };
    let alice = create(&mut account, "Alice");
    let nova = create(&mut account, "Nova");
    let shared = |live: &Live| live.session.lock().unwrap().chat.shared.clone();
    shared(&alice).mark_tab_connected("Alice");
    shared(&nova).mark_tab_connected("Nova");
    shared(&alice).with_character_mut("Bob", |c| {
        c.set_presence(fchat_protocol::Status::Looking, "Available".into())
    });
    assert!(shared(&nova).get_character_cloned("Bob").is_some());
    drop(alice);
    assert_eq!(
        shared(&nova).with_character("Bob", |c| c.status),
        Some(fchat_protocol::Status::Looking)
    );
    let next_login = create(&mut SharedSessions::default(), "Other");
    assert!(shared(&next_login).get_character_cloned("Bob").is_none());
    SettingsStore::new(dir.path())
        .save_general(&GeneralSettings {
            host: "another.example".into(),
            ..Default::default()
        })
        .unwrap();
    let other = create(&mut account, "Other");
    assert!(shared(&other).get_character_cloned("Bob").is_none());
}

#[test]
fn same_pm_on_two_characters_has_distinct_editors_and_drafts() {
    let dir = tempfile::tempdir().unwrap();
    let mut shared = SharedSessions::default();
    let mut create = |name: &str| {
        let mut live = shared.create(dir.path(), "acct".into(), String::new(), name.into());
        live.finish(Prompt::Private, "SBob");
        live.session.lock().unwrap().chat.status = ConnectionStatus::Connected;
        live
    };
    let mut alice = create("Alice");
    let mut nova = create("Nova");
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let editor = |live: &mut Live| {
        let mut field = None;
        let _ = ctx.run(Default::default(), |ctx| field = live.show(ctx));
        field.unwrap()
    };
    let first = editor(&mut alice);
    // The native field was bound while online. Its final edit arrives after a drop.
    alice.session.lock().unwrap().chat.status = ConnectionStatus::Reconnecting {
        attempt: 1,
        wait_secs: 5,
    };
    alice.finish(first.prompt.clone(), "Dfrom Alice");
    alice.session.lock().unwrap().chat.status = ConnectionStatus::Connected;
    let second = editor(&mut nova);
    assert!(!first.same_target(&second));
    assert_eq!(second.prompt.fields().2, "");
    nova.finish(second.prompt, "Dfrom Nova");
    alice.set_foreground(None, false);
    assert!(alice.session.lock().unwrap().visible_feed.is_none());
    assert_eq!(editor(&mut alice).prompt.fields().2, "from Alice");
    assert_eq!(editor(&mut nova).prompt.fields().2, "from Nova");
}

#[test]
fn simultaneous_campaigns_share_the_desktop_ad_cooldown() {
    use fchat_core::Conversation;
    use fchat_protocol::ChannelMode;
    let dir = tempfile::tempdir().unwrap();
    let mut shared = SharedSessions::default();
    let alice = shared.create(dir.path(), "acct".into(), String::new(), "Alice".into());
    let nova = shared.create(dir.path(), "acct".into(), String::new(), "Nova".into());

    // Exercise the real scheduler without opening a WebSocket.
    let still_due = |live: &Live| {
        let mut session = live.session.lock().unwrap();
        let Session { chat, settings, .. } = &mut *session;
        let mut room = Conversation::channel("Test", "Test", ChannelMode::Both);
        room.confirmed_socket = Some(1);
        room.mode_confirmed_socket = Some(1);
        room.authoritative_mode = Some(ChannelMode::Both);
        room.ad_runner.start(
            Some("camp-1".into()),
            Some("Campaign 1".into()),
            vec!["Test".into()],
            false,
            Duration::from_secs(600),
            600,
            600,
        );
        room.ad_runner.next_post_due = Some(Instant::now());
        chat.channels.insert(
            "test".into(),
            fchat_protocol::Channel::new("Test", "Test"),
        );
        chat.channel_convs.push(room);
        chat.status = ConnectionStatus::Connected;
        let _rx = chat.attach_test_transport(1);
        chat.tick(settings, false);
        chat.channel_convs.last().unwrap().ad_runner.is_due()
    };
    assert!(!still_due(&alice));
    assert!(still_due(&nova));
}

#[test]
fn failed_saves_preserve_files_and_can_retry_the_same_edit() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Aster".into());
    let mut guard = live.session.lock().unwrap();
    let file = dir.path().join("general_settings.json");
    std::fs::write(&file, b"{").unwrap();
    assert!(!live
        .library
        .edit(&mut guard.settings, |s| s.matching.enabled = false));
    assert!(guard.settings.matching.enabled);
    assert_eq!(std::fs::read(&file).unwrap(), b"{");
    std::fs::write(
        &file,
        br#"{"pinned_characters":["Birch"],"future":42,"matching":{"future":true}}"#,
    )
    .unwrap();
    assert!(live
        .library
        .edit(&mut guard.settings, |s| s.matching.enabled = false));
    let store = SettingsStore::new(dir.path());
    assert_eq!(store.load_general().pinned_characters, ["Birch"]);
    let raw = std::fs::read_to_string(&file).unwrap();
    assert!(raw.contains(r#""future": 42"#) && raw.contains(r#""future": true"#));
    let chat = &mut guard.chat;
    use fchat_storage::sync_pins::{PinsSnapshot, SyncUpdate};
    let before = PinsSnapshot::read(&store).unwrap();
    let original = chat.char_settings.clone();
    let mut changed = original.clone();
    changed.status_pins.push("other".into());
    store.save_character("Aster", &changed);
    chat.char_settings.highlight_words.push("local".into());
    chat.save_char_settings();
    assert!(chat.character_save_failed());
    assert_eq!(store.load_character("Aster"), changed);
    let after = PinsSnapshot::read(&store).unwrap();
    chat.apply_sync_update(&SyncUpdate { before, after });
    assert_eq!(store.load_character("Aster").status_pins, ["other"]);
    assert!(!chat.character_save_failed());
    assert_eq!(store.load_character("Aster").highlight_words, ["local"]);
}
