use super::*;
use fchat_storage::{LogMessageType, LogRecord};
use std::net::TcpListener;

fn load(dir: &tempfile::TempDir) -> Shared {
    Arc::new(Mutex::new(
        State::load(dir.path().into(), LogStore::new(dir.path())).unwrap(),
    ))
}

fn append(s: &Shared, key: &str, text: &str, when: i64) {
    s.lock()
        .unwrap()
        .logs
        .append(
            "Alice",
            key,
            key,
            &LogRecord {
                sender: "Bob".into(),
                text: text.into(),
                time: chrono::DateTime::from_timestamp(when, 0).unwrap(),
                msg_type: LogMessageType::Message,
            },
        )
        .unwrap()
}

fn messages(s: &Shared, key: &str) -> Vec<String> {
    s.lock()
        .unwrap()
        .logs
        .get_backlog("Alice", key, 100)
        .unwrap()
        .into_iter()
        .map(|r| r.text)
        .collect()
}

fn wait_until(mut test: impl FnMut() -> bool) {
    for _ in 0..500 {
        if test() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("sync timed out")
}

// Real TCP connections on loopback with synthetic histories. Stand in for
// discovery and the person typing the code. Both workers run production code.
fn run(a: &Shared, b: &Shared, wrong: bool) {
    let status = run_mode(a, b, wrong, false);
    assert_eq!(status.starts_with("Synced"), !wrong, "{status}");
}

fn run_mode(a: &Shared, b: &Shared, wrong: bool, full: bool) -> String {
    let ctx = egui::Context::default();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer = b.lock().unwrap().device.clone();
    let id = peer.id;
    let pair = !a.lock().unwrap().config.peers.contains_key(&id);
    a.lock().unwrap().nearby.insert(
        id,
        Seen {
            device: peer,
            addr: listener.local_addr().unwrap(),
            boot: Uuid::new_v4(),
            seen: Instant::now(),
        },
    );
    connect(a, &ctx, id, full);
    let stream = listener.accept().unwrap().0;
    let server = b.clone();
    let worker = thread::spawn(move || accept(&server, &ctx, stream).unwrap());
    if pair {
        wait_until(|| a.lock().unwrap().prompt.is_some() && b.lock().unwrap().prompt.is_some());
        // Allow several prompt polling timeouts before entering the code.
        thread::sleep(Duration::from_millis(500));
        let mut code = b.lock().unwrap().prompt.as_ref().unwrap().code.clone();
        if wrong {
            code.push('0')
        }
        a.lock()
            .unwrap()
            .prompt
            .as_ref()
            .unwrap()
            .reply
            .send(Some(code))
            .unwrap();
    }
    wait_until(|| a.lock().unwrap().busy.is_none() && b.lock().unwrap().busy.is_none());
    worker.join().unwrap();
    a.lock().unwrap().status[&id].clone()
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn pair_merge_restart_and_relay_to_another_device() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let a = load(&left);
    let b = load(&right);
    for s in [&a, &b] {
        append(s, "bob", "common", 100);
    }
    append(&a, "bob", "left", 103);
    append(&b, "bob", "right", 102);
    append(&b, "bob", "right", 102);
    append(&a, "carol", "only left", 101);
    append(&b, "dave", "only right", 101);
    run(&a, &b, false);
    let a = load(&left);
    let b = load(&right);
    for s in [&a, &b] {
        assert_eq!(messages(s, "bob"), ["common", "right", "right", "left"]);
        assert_eq!(messages(s, "carol"), ["only left"]);
        assert_eq!(messages(s, "dave"), ["only right"]);
        assert_eq!(s.lock().unwrap().config.peers.len(), 1);
    }
    append(&a, "bob", "new", 105);
    run(&b, &a, false);
    run(&a, &b, false);
    assert_eq!(
        messages(&b, "bob"),
        ["common", "right", "right", "left", "new"]
    );
    let third = tempfile::tempdir().unwrap();
    let c = load(&third);
    run(&a, &c, false);
    assert_eq!(messages(&c, "bob"), messages(&a, "bob"));
    assert_eq!(load(&left).lock().unwrap().config.peers.len(), 2);
    let id = c.lock().unwrap().device.id;
    a.lock().unwrap().trust(id, None).unwrap();
    assert!(!load(&left).lock().unwrap().config.peers.contains_key(&id));
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn wrong_code_does_not_pair_or_transfer() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let a = load(&left);
    let b = load(&right);
    append(&a, "bob", "secret", 100);
    run(&a, &b, true);
    assert!(messages(&b, "bob").is_empty());
    for s in [&a, &b] {
        assert!(s.lock().unwrap().config.peers.is_empty());
    }
}

#[test]
fn manage_data_shows_nearby_devices_and_sync_button() {
    use crate::modals::ModalStates;
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = crate::theme::ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let dir = tempfile::tempdir().unwrap();
    let shared = load(&dir);
    let id = Uuid::new_v4();
    shared.lock().unwrap().nearby.insert(
        id,
        Seen {
            device: Device {
                id,
                name: "Test Mac".into(),
            },
            addr: "192.168.1.22:49381".parse().unwrap(),
            boot: Uuid::new_v4(),
            seen: Instant::now(),
        },
    );
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("sync-service"), Arc::downgrade(&shared)));
    let mut general = fchat_storage::GeneralSettings::default();
    let mut modals = ModalStates::default();
    modals.backup_inventory_loaded = true;
    modals.backup_tab = 4;
    let mut render = || {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(720., 480.),
                )),
                ..Default::default()
            },
            |ctx| {
                crate::backup_modal::show_backup_center_modal(
                    ctx,
                    &mut modals,
                    &mut general,
                    &palette,
                    &mut vec![],
                )
            },
        )
    };
    render();
    let output = render();
    for label in ["Syncing", "Test Mac", "Sync"] {
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(t) if t.galley.text()==label && shape.clip_rect.contains_rect(egui::Rect::from_min_size(t.pos,t.galley.size())))),"missing or clipped {label}");
    }
    shared.lock().unwrap().config.peers.insert(
        id,
        Peer {
            name: "Test Mac".into(),
            key: [1; 32],
        },
    );
    let output = render();
    for label in ["Sync now", "Full sync", "Forget"] {
        assert!(output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==label && s.clip_rect.contains_rect(egui::Rect::from_min_size(t.pos,t.galley.size())))),"missing or clipped {label}");
    }
    {
        use progress::Update;
        let mut state = shared.lock().unwrap();
        state.busy = Some(id);
        state.progress.apply(Update::Pass {
            sending: false,
            second: true,
            full: false,
        });
        state.progress.apply(Update::Conversation {
            index: 2,
            total: Some(3),
        });
        state.progress.apply(Update::Bytes {
            done: 512,
            total: 1024,
        });
    }
    let output = render();
    for label in ["Receiving · Conversation 2 of 3 · 512 B / 1.0 KB", "75%"] {
        assert!(output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==label && s.clip_rect.contains_rect(egui::Rect::from_min_size(t.pos,t.galley.size())))),"missing or clipped {label}");
    }
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn accepted_stream_waits_for_delayed_handshake() {
    use std::io::{Read, Write};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    // macOS can return from connect before the listener reports readiness.
    let mut accepted = None;
    wait_until(|| match listener.accept() {
        Ok((stream, _)) => {
            accepted = Some(stream);
            true
        }
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => false,
        Err(e) => panic!("accept failed: {e}"),
    });
    let mut server = accepted.unwrap();
    // Model Winsock inheritance even when running on Linux.
    #[cfg(not(windows))]
    server.set_nonblocking(true).unwrap();
    configure(&server).unwrap();
    let writer = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        client.write_all(b"hello").unwrap();
    });
    let mut hello = [0; 5];
    server.read_exact(&mut hello).unwrap();
    assert_eq!(&hello, b"hello");
    writer.join().unwrap();
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn incremental_restarts_repairs_deletions_and_checks_monthly() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let a = load(&left);
    let b = load(&right);
    append(&a, "bob", "common", 100);
    append(&a, "carol", "unchanged", 101);
    append(&b, "dave", "right", 102);
    let sync = |a: &Shared, b: &Shared, expected: &str| {
        let status = run_mode(a, b, false, false);
        assert!(status.contains(expected), "{status}");
    };
    sync(&a, &b, "Full check · 3 checked");
    let a = load(&left);
    let b = load(&right);
    sync(&a, &b, "Incremental · 0 checked");
    let peer = b.lock().unwrap().device.id;
    let path = a.lock().unwrap().checkpoint(peer);
    let read =
        || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path).unwrap()).unwrap();
    let before = read();
    append(&a, "bob", "mine", 104);
    append(&b, "bob", "theirs", 103);
    append(&b, "eve", "new", 105);
    sync(&a, &b, "Incremental · 2 checked");
    assert_eq!(messages(&a, "bob"), ["common", "theirs", "mine"]);
    assert_eq!(messages(&a, "bob"), messages(&b, "bob"));
    assert_eq!(messages(&a, "eve"), ["new"]);
    assert_eq!(read()["verified"], before["verified"]);
    sync(&b, &a, "Incremental · 0 checked");
    std::fs::remove_file(left.path().join("Alice/logs/dave")).unwrap();
    sync(&b, &a, "Incremental · 1 checked");
    assert_eq!(messages(&a, "dave"), ["right"]);

    // A same-size edit with its original mtime is invisible to the fast
    // scan. A due check on either computer must still merge both versions.
    let file = left.path().join("Alice/logs/carol");
    let time = file.metadata().unwrap().modified().unwrap();
    let mut data = std::fs::read(&file).unwrap();
    let pos = data.windows(9).position(|s| s == b"unchanged").unwrap();
    data[pos..pos + 9].copy_from_slice(b"rewritten");
    std::fs::write(&file, data).unwrap();
    std::fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(time)
        .unwrap();
    sync(&a, &b, "Incremental · 0 checked");
    let mut old = read();
    old["verified"] = serde_json::json!("2020-01-01T00:00:00Z");
    std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    sync(&b, &a, "Full check · 4 checked");
    for s in [&a, &b] {
        let rows = messages(s, "carol");
        assert!(rows.contains(&"rewritten".into()) && rows.contains(&"unchanged".into()));
    }
    assert_ne!(read()["verified"], old["verified"]);
    assert!(run_mode(&a, &b, false, true).contains("Full check · 4 checked"));
    let mut stale = read();
    stale["generation"] = serde_json::json!(Uuid::new_v4());
    std::fs::write(&path, serde_json::to_vec(&stale).unwrap()).unwrap();
    sync(&a, &b, "Full check · 4 checked");
    std::fs::write(&path, "broken checkpoint").unwrap();
    sync(&b, &a, "Full check · 4 checked");
    let saved = std::fs::read(&path).unwrap();
    std::fs::write(left.path().join("Alice/logs/bob"), b"corrupt").unwrap();
    assert!(run_mode(&a, &b, false, false).contains("Partial sync"));
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    a.lock().unwrap().trust(peer, None).unwrap();
    assert!(!path.exists());
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn syncs_pinned_conversations_eicons_mosaics_categories_and_characters() {
    use fchat_storage::drafts::Drafts;
    use fchat_storage::{
        AdEntry, ChannelGroup, CharacterSettings, CustomTheme, EiconCategory, GeneralSettings,
        SavedVisualiserCharacter, SettingsStore, ThemeKind,
    };

    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let left_store = SettingsStore::new(left.path());
    let right_store = SettingsStore::new(right.path());

    let mosaic_a = "[eicon]a1[/eicon][eicon]a2[/eicon]".to_string();
    let mosaic_b = "[eicon]b1[/eicon][eicon]b2[/eicon]".to_string();

    let mut left_gen = GeneralSettings::default();
    left_gen.font_size = 18.0;
    left_gen.pinned_characters = vec!["Alice".into()];
    left_gen.pinned_eicons = vec!["wave".into()];
    left_gen.eicon_mosaics = vec![mosaic_a.clone()];
    left_gen.eicon_categories = vec![EiconCategory {
        name: "Fun".into(),
        eicons: vec!["wave".into()],
        mosaics: [mosaic_a.clone()].into(),
    }];
    left_gen.vanished_users = vec!["SpamA".into()];
    left_gen.character_prefixes.insert("bob".into(), "VIP".into());
    left_gen.custom_dictionary = vec!["LeftWord".into()];
    left_gen.custom_themes = vec![CustomTheme {
        name: "LeftTheme".into(),
        base: ThemeKind::Dark,
        colors: Default::default(),
    }];
    left_gen.saved_visualiser_characters = vec![SavedVisualiserCharacter {
        name: "TallGuy".into(),
        height_cm: Some(210.0),
        ..Default::default()
    }];
    left_store.save_general(&left_gen).unwrap();

    let mut left_alice = CharacterSettings::default();
    left_alice.recent_private = vec!["local-only".into()];
    left_alice.pinned_channels = vec!["Frontpage".into()];
    left_alice.pinned_private = vec!["Bob".into()];
    left_alice.favorite_eicons = vec!["cat".into()];
    left_alice.highlight_words = vec!["dragon".into()];
    left_alice.status_pins = vec!["Ready to RP".into()];
    left_alice.channel_groups = vec![ChannelGroup {
        id: "grp-1".into(),
        name: "Main".into(),
        collapsed: false,
        channels: vec!["#frontpage".into()],
    }];
    left_alice.ads = vec![AdEntry {
        id: "ad-1".into(),
        disabled: false,
        tags: vec!["rp".into()],
        content: "Looking for scene".into(),
    }];
    left_store.save_character("Alice", &left_alice);
    let mut left_drafts = Drafts::default();
    left_drafts.update("bob", "Draft from left", "");
    left_store.save_drafts("Alice", &mut left_drafts).unwrap();

    let mut right_gen = GeneralSettings::default();
    right_gen.font_size = 12.0;
    right_gen.pinned_characters = vec!["Bob".into()];
    right_gen.pinned_eicons = vec!["heart".into()];
    right_gen.eicon_mosaics = vec![mosaic_b.clone()];
    right_gen.eicon_categories = vec![EiconCategory {
        name: "Fun".into(),
        eicons: vec!["heart".into()],
        mosaics: [mosaic_b.clone()].into(),
    }];
    right_gen.vanished_users = vec!["SpamB".into()];
    right_gen.custom_dictionary = vec!["RightWord".into()];
    right_store.save_general(&right_gen).unwrap();

    let mut right_alice = CharacterSettings::default();
    right_alice.pinned_channels = vec!["Lounge".into()];
    right_alice.pinned_private = vec!["Carol".into()];
    right_alice.favorite_eicons = vec!["dog".into()];
    right_alice.highlight_words = vec!["wolf".into()];
    right_store.save_character("Alice", &right_alice);

    let a = load(&left);
    let b = load(&right);
    run(&a, &b, false);

    // Live UI pending_pins must be populated on both sides.
    assert!(a.lock().unwrap().pending_pins.is_some());
    assert!(b.lock().unwrap().pending_pins.is_some());

    // Both sides merged all synced data while keeping unrelated local settings intact.
    let lg = left_store.load_general();
    let rg = right_store.load_general();
    assert_eq!(lg.font_size, 18.0);
    assert_eq!(rg.font_size, 12.0);
    assert_eq!(lg.pinned_characters, ["Alice", "Bob"]);
    assert_eq!(rg.pinned_characters, ["Alice", "Bob"]);
    assert_eq!(lg.pinned_eicons, ["wave", "heart"]);
    assert_eq!(rg.pinned_eicons, ["wave", "heart"]);
    assert_eq!(lg.eicon_mosaics, [mosaic_a.clone(), mosaic_b.clone()]);
    assert_eq!(rg.eicon_mosaics, [mosaic_a.clone(), mosaic_b.clone()]);
    assert_eq!(lg.eicon_categories.len(), 1);
    assert_eq!(lg.eicon_categories[0].eicons, ["wave", "heart"]);
    assert_eq!(lg.eicon_categories[0].mosaics.len(), 2);
    assert_eq!(lg.eicon_categories, rg.eicon_categories);
    assert_eq!(lg.vanished_users, ["SpamA", "SpamB"]);
    assert_eq!(rg.vanished_users, ["SpamA", "SpamB"]);
    assert_eq!(rg.character_prefixes.get("bob").map(String::as_str), Some("VIP"));
    assert_eq!(rg.custom_dictionary, ["LeftWord", "RightWord"]);
    assert_eq!(rg.custom_themes.len(), 1);
    assert_eq!(rg.saved_visualiser_characters.len(), 1);

    let la = left_store.load_character("Alice");
    let ra = right_store.load_character("Alice");
    assert_eq!(la.recent_private, ["local-only"]);
    assert!(ra.recent_private.is_empty());
    assert_eq!(la.pinned_channels, ["Frontpage", "Lounge"]);
    assert_eq!(ra.pinned_channels, ["Frontpage", "Lounge"]);
    assert_eq!(la.pinned_private, ["Bob", "Carol"]);
    assert_eq!(ra.pinned_private, ["Bob", "Carol"]);
    assert_eq!(la.favorite_eicons, ["cat", "dog"]);
    assert_eq!(ra.favorite_eicons, ["cat", "dog"]);
    assert_eq!(ra.highlight_words, ["dragon", "wolf"]);
    assert_eq!(ra.status_pins, ["Ready to RP"]);
    assert_eq!(ra.channel_groups.len(), 1);
    assert_eq!(ra.ads.len(), 1);
    assert_eq!(
        right_store
            .load_drafts("Alice")
            .unwrap()
            .to_sync_map()["bob"]
            .message,
        "Draft from left"
    );

    // Unpin / remove on left and verify deletion propagates cleanly even during a Full sync.
    let mut lg2 = left_store.load_general();
    lg2.pinned_characters.retain(|c| c != "Bob");
    lg2.eicon_mosaics.retain(|m| m != &mosaic_b);
    lg2.eicon_categories[0].mosaics.remove(&mosaic_b);
    lg2.vanished_users.retain(|u| u != "SpamB");
    left_store.save_general(&lg2).unwrap();

    let mut la2 = left_store.load_character("Alice");
    la2.pinned_private.retain(|p| p != "Carol");
    left_store.save_character("Alice", &la2);

    let status = run_mode(&a, &b, false, true);
    assert!(status.starts_with("Synced"), "{status}");
    assert_eq!(right_store.load_general().pinned_characters, ["Alice"]);
    assert_eq!(right_store.load_general().eicon_mosaics, [mosaic_a.clone()]);
    assert_eq!(
        right_store.load_general().eicon_categories[0].mosaics,
        [mosaic_a].into()
    );
    assert_eq!(right_store.load_general().vanished_users, ["SpamA"]);
    assert_eq!(right_store.load_character("Alice").pinned_private, ["Bob"]);
}
