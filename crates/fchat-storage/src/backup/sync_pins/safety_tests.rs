use super::*;
use crate::{drafts::Drafts, GeneralSettings};

#[test]
fn damaged_files_are_not_empty_snapshots_or_write_targets() {
    for path in [
        "general_settings.json",
        "Alice/character_settings.json",
        "Alice/drafts.txt",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());
        let mut d = Drafts::default();
        d.update("bob", "unsent", "");
        store.save_drafts("Alice", &mut d).unwrap();
        let before = PinsSnapshot::read(&store).unwrap();
        let mut after = before.clone();
        after.pinned_characters.push("Alice".into());
        let ch = after.characters.get_mut("Alice").unwrap();
        ch.drafts.clear();
        ch.pinned_private.push("Bob".into());
        let file = dir.path().join(path);
        fs::write(&file, "{").unwrap();
        assert!(PinsSnapshot::read(&store).is_err(), "{path}");
        assert!(after.apply(&store, &before).is_err(), "{path}");
        assert_eq!(fs::read_to_string(file).unwrap(), "{");
    }
}

#[test]
fn later_settings_edits_survive_noop_and_overlapping_updates() {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(dir.path());
    let before = PinsSnapshot::read(&store).unwrap();
    let mut live = store.load_general();
    live.pinned_eicons.push("mine".into());
    store.save_general(&live).unwrap();
    assert!(!before.apply(&store, &before).unwrap());
    let mut after = before.clone();
    after.pinned_eicons.push("theirs".into());
    assert!(after.apply(&store, &before).is_err());
    assert_eq!(store.load_general().pinned_eicons, ["mine"]);

    // A delayed UI update arrives after a user edit.
    let update = SyncUpdate { before, after };
    update.apply_general(&mut live);
    assert_eq!(live.pinned_eicons, ["mine", "theirs"]);
}

#[test]
fn never_overwrite_newer_character_settings_or_drafts() {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(dir.path());
    let mut d = Drafts::default();
    d.update("bob", "original", "");
    store.save_drafts("Alice", &mut d).unwrap();
    let before = PinsSnapshot::read(&store).unwrap();
    let mut after = before.clone();
    let mut live = store.load_character("Alice");
    live.pinned_private.push("local".into());
    store.save_character("Alice", &live);
    after
        .characters
        .get_mut("Alice")
        .unwrap()
        .pinned_private
        .push("remote".into());
    assert!(after.apply(&store, &before).is_err());
    assert_eq!(store.load_character("Alice").pinned_private, ["local"]);
    let update = SyncUpdate { before, after };
    assert!(update.apply_character("Alice", &mut live));
    assert_eq!(live.pinned_private, ["local", "remote"]);

    let before = PinsSnapshot::read(&store).unwrap();
    let mut after = before.clone();
    after.characters.get_mut("Alice").unwrap().drafts.clear();
    d.update("bob", "new typing", "");
    store.save_drafts("Alice", &mut d).unwrap();
    assert!(after.apply(&store, &before).is_err());
    assert_eq!(
        store.load_drafts("Alice").unwrap().input("bob").0,
        "new typing"
    );
}

#[test]
fn skipping_drafts_ignores_malformed_records_and_keeps_local_text() {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(dir.path());
    let mut d = Drafts::default();
    d.update("bob", "unsent", "");
    store.save_drafts("Alice", &mut d).unwrap();
    let file = dir.path().join("Alice/drafts.txt");
    fs::write(
        &file,
        r#"{"bob":{"key":"bob","message":"unsent"},"other":false}"#,
    )
    .unwrap();
    assert!(PinsSnapshot::read(&store).is_err());
    store
        .save_general(&GeneralSettings {
            save_drafts: false,
            ..Default::default()
        })
        .unwrap();
    let before = PinsSnapshot::read(&store).unwrap();
    assert!(before.characters.is_empty());
    let mut after = before.clone();
    after.pinned_characters.push("Alice".into());
    assert!(after.apply(&store, &before).unwrap());
    assert!(fs::read_to_string(file).unwrap().contains("unsent"));
}

fn draft(chat: &str, ad: &str) -> PinsSnapshot {
    let mut s = PinsSnapshot::default();
    if !chat.is_empty() || !ad.is_empty() {
        s.characters
            .entry("Alice".into())
            .or_default()
            .drafts
            .insert(
                "bob".into(),
                SyncDraft {
                    message: chat.into(),
                    ad: ad.into(),
                },
            );
    }
    s
}

#[test]
fn divergent_drafts_stay_local_in_both_directions_and_resolve_independently() {
    let old = draft("old", "same ad");
    let base = SyncBaseline::default().merge(&old, &old, true).baseline;
    let l = draft("left", "edited ad");
    let r = draft("right", "same ad");
    let left = base.merge(&l, &r, true);
    let right = base.merge(&r, &l, false);
    assert_eq!(left.desired, l);
    assert_eq!(right.desired, draft("right", "edited ad"));
    assert_eq!(left.conflicts, 1);
    assert_eq!(
        left.baseline.hash().unwrap(),
        right.baseline.hash().unwrap()
    );
    let next = left.baseline.merge(&right.desired, &left.desired, true);
    assert_eq!(next.desired, right.desired);
    assert_eq!(next.conflicts, 1);
    let resolved = next.baseline.merge(&draft("", "edited ad"), &l, true);
    assert_eq!(resolved.desired, l);
    assert_eq!(resolved.conflicts, 0);
}

#[test]
fn deletion_propagates_only_against_an_unchanged_buffer() {
    let old = draft("original", "");
    let base = SyncBaseline::default().merge(&old, &old, true).baseline;
    let empty = draft("", "");
    let edit = draft("new text", "");
    assert_eq!(base.merge(&empty, &old, true).desired, empty);
    assert_eq!(base.merge(&old, &empty, true).desired, empty);
    assert_eq!(base.merge(&empty, &edit, true).desired, edit);
    assert_eq!(base.merge(&edit, &empty, true).desired, edit);
}

#[test]
fn local_only_settings_and_logs_keep_their_directory_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(dir.path());
    let mut cs = store.load_character("Alice");
    cs.recent_private.push("local".into());
    store.save_character("Alice", &cs);
    let before = PinsSnapshot::read(&store).unwrap();
    assert!(before.characters.is_empty());
    let mut after = before.clone();
    let pins = after.characters.entry("alice".into()).or_default();
    pins.pinned_private.push("Bob".into());
    pins.drafts.insert(
        "bob".into(),
        SyncDraft {
            message: "hi".into(),
            ..Default::default()
        },
    );
    after.apply(&store, &before).unwrap();
    assert_eq!(store.load_character("Alice").pinned_private, ["Bob"]);
    assert_eq!(store.load_character("ALICE").recent_private, ["local"]);
    assert_eq!(store.load_drafts("Alice").unwrap().input("bob").0, "hi");
    let logs = crate::LogStore::new(dir.path());
    fs::create_dir_all(logs.logs_dir("alice")).unwrap();
    assert!(dir.path().join("Alice/logs").is_dir());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
