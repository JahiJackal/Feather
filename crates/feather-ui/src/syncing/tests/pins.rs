use super::*;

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
        mosaics: vec![mosaic_a.clone()],
    }];
    left_gen.vanished_users = vec!["SpamA".into()];
    left_gen
        .character_prefixes
        .insert("bob".into(), "VIP".into());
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
        mosaics: vec![mosaic_b.clone()],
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
    assert_eq!(a.lock().unwrap().pending_pins.len(), 1);
    assert_eq!(b.lock().unwrap().pending_pins.len(), 1);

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
    assert_eq!(
        rg.character_prefixes.get("bob").map(String::as_str),
        Some("VIP")
    );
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
        right_store.load_drafts("Alice").unwrap().to_sync_map()["bob"].message,
        "Draft from left"
    );

    // Unpin / remove on left and verify deletion propagates cleanly even during a Full sync.
    let mut lg2 = left_store.load_general();
    lg2.pinned_characters.retain(|c| c != "Bob");
    lg2.eicon_mosaics.retain(|m| m != &mosaic_b);
    lg2.eicon_categories[0].mosaics.retain(|m| m != &mosaic_b);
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
        vec![mosaic_a]
    );
    assert_eq!(right_store.load_general().vanished_users, ["SpamA"]);
    assert_eq!(right_store.load_character("Alice").pinned_private, ["Bob"]);
}

fn write_draft(store: &SettingsStore, text: &str) {
    let mut drafts = store.load_drafts("Alice").unwrap();
    drafts.update("bob", text, "");
    store.save_drafts("Alice", &mut drafts).unwrap();
}

fn read_draft(store: &SettingsStore) -> String {
    store.load_drafts("Alice").unwrap().input("bob").0.into()
}

fn checkpoint(local: &Shared, remote: &Shared) -> String {
    let id = remote.lock().unwrap().device.id;
    std::fs::read_to_string(local.lock().unwrap().checkpoint(id)).unwrap()
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn draft_opt_out_preserves_both_sides_across_restarts_and_full_checks() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let l = SettingsStore::new(left.path());
    let r = SettingsStore::new(right.path());
    let a = load(&left);
    let b = load(&right);
    write_draft(&l, "original draft");
    run(&a, &b, false);
    assert_eq!(read_draft(&r), "original draft");
    assert!(!checkpoint(&a, &b).contains("original draft"));
    let mut general = r.load_general();
    general.save_drafts = false;
    general.pinned_characters.push("Alice".into());
    r.save_general(&general).unwrap();
    write_draft(&l, "private edit");
    run(&b, &a, false);
    let a = load(&left);
    let b = load(&right);
    assert!(run_mode(&a, &b, false, true).starts_with("Synced"));
    run(&a, &b, false);
    assert_eq!(l.load_general().pinned_characters, ["Alice"]);
    assert_eq!(read_draft(&l), "private edit");
    assert_eq!(read_draft(&r), "original draft");
    for data in [checkpoint(&a, &b), checkpoint(&b, &a)] {
        assert!(!data.contains("drafts"));
        assert!(!data.contains("private edit"));
        assert!(!data.contains("original draft"));
    }
    // An empty store on a disabled peer must never signal a deletion.
    write_draft(&r, "");
    run(&a, &b, false);
    run(&b, &a, false);
    assert_eq!(read_draft(&l), "private edit");
    assert_eq!(read_draft(&r), "");
    general.save_drafts = true;
    r.save_general(&general).unwrap();
    run(&b, &a, false);
    assert_eq!(read_draft(&r), "private edit");
    write_draft(&l, "");
    run(&a, &b, false);
    assert_eq!(read_draft(&r), "");
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn independent_drafts_report_conflict_until_one_copy_is_cleared() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let l = SettingsStore::new(left.path());
    let r = SettingsStore::new(right.path());
    write_draft(&l, "one");
    write_draft(&r, "two");
    let a = load(&left);
    let b = load(&right);
    assert!(run_mode(&a, &b, false, false).contains("conflicting draft"));
    assert!(run_mode(&b, &a, false, false).contains("conflicting draft"));
    assert_eq!(read_draft(&l), "one");
    assert_eq!(read_draft(&r), "two");
    write_draft(&r, "");
    run(&a, &b, false);
    assert_eq!(read_draft(&r), "one");
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn invalid_settings_never_remove_remote_pins_or_advance_checkpoints() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let l = SettingsStore::new(left.path());
    let r = SettingsStore::new(right.path());
    let mut general = l.load_general();
    general.pinned_characters.push("Alice".into());
    l.save_general(&general).unwrap();
    let a = load(&left);
    let b = load(&right);
    run(&a, &b, false);
    let old = checkpoint(&b, &a);
    std::fs::write(left.path().join("general_settings.json"), "{").unwrap();
    assert!(!run_mode(&a, &b, false, true).starts_with("Synced"));
    assert_eq!(r.load_general().pinned_characters, ["Alice"]);
    assert_eq!(checkpoint(&b, &a), old);
    l.save_general(&general).unwrap();
    run(&b, &a, false);
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn old_checkpoint_migrates_without_losing_the_shared_draft_history() {
    use fchat_storage::sync_pins::PinsSnapshot;
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let l = SettingsStore::new(left.path());
    let r = SettingsStore::new(right.path());
    let a = load(&left);
    let b = load(&right);
    write_draft(&l, "from the old build");
    run(&a, &b, false);

    let mut old: serde_json::Value = serde_json::from_str(&checkpoint(&a, &b)).unwrap();
    old.as_object_mut().unwrap().remove("baseline");
    old["pins"] = serde_json::to_value(PinsSnapshot::read(&l).unwrap()).unwrap();
    let peer = b.lock().unwrap().device.id;
    let file = a.lock().unwrap().checkpoint(peer);
    std::fs::write(file, serde_json::to_vec(&old).unwrap()).unwrap();

    write_draft(&r, "");
    run(&a, &b, false);
    assert_eq!(read_draft(&l), "");
    assert!(!checkpoint(&a, &b).contains("from the old build"));
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn eicon_usage_survives_equal_increments_and_three_device_round_trips() {
    fn record(store: &SettingsStore, count: u64) {
        let mut cs = store.load_character("Alice");
        cs.eicon_usage = vec![("wave".into(), count)];
        store.save_character("Alice", &cs);
    }
    let dirs = std::array::from_fn(|_| tempfile::tempdir().unwrap());
    let [a, b, c] = dirs.each_ref().map(load);
    let [left, right, third] = dirs.each_ref().map(|d| SettingsStore::new(d.path()));
    record(&left, 5);
    run(&a, &b, false);
    record(&left, 6);
    record(&right, 6);
    run(&b, &a, false);
    assert_eq!(left.load_character("Alice").eicon_usage[0].1, 7);
    run(&b, &c, false);
    record(&third, 8);
    run(&c, &a, false);
    run(&a, &b, false);
    run(&b, &c, false);
    for store in [left, right, third] {
        assert_eq!(store.load_character("Alice").eicon_usage[0].1, 8);
    }
}

#[test]
#[cfg_attr(not(feature = "sync-socket-tests"), ignore = "requires local sockets")]
fn mixed_case_log_directories_converge_without_duplicating_the_character() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let a = load(&left);
    let b = load(&right);
    append(&a, "bob", "first", 1_700_000_000);
    std::fs::create_dir(right.path().join("alice")).unwrap();
    append(&b, "bob", "second", 1_700_000_010);
    run(&a, &b, false);
    run(&b, &a, false);
    for device in [&a, &b] {
        assert_eq!(messages(device, "bob"), ["first", "second"]);
        assert_eq!(device.lock().unwrap().logs.list_characters().len(), 1);
    }
}
