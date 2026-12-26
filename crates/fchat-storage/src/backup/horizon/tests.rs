use super::*;

fn json(path: &Path, value: Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, value.to_string()).unwrap();
}

fn message(at: i64, text: &str) -> LogRecord {
    LogRecord {
        time: chrono::DateTime::from_timestamp(at, 0).unwrap(),
        sender: "Other".into(),
        msg_type: LogMessageType::Message,
        text: text.into(),
    }
}

#[test]
fn first_launch_only_even_when_skipped_and_legacy_users_do_not_get_prompted() {
    let dir = tempfile::tempdir().unwrap();
    let fresh = dir.path().join("fresh");
    assert!(first_feather_launch(&fresh));
    assert!(!first_feather_launch(&fresh));
    json(
        &dir.path().join("existing/general_settings.json"),
        serde_json::json!({}),
    );
    assert!(!first_feather_launch(&dir.path().join("existing")));
    fs::create_dir_all(dir.path().join("old/A/logs")).unwrap();
    assert!(!first_feather_launch(&dir.path().join("old")));
    assert!(inspect_horizon_folder(&fresh).is_err());
}

#[test]
fn portable_and_custom_paths_import_real_horizon_shapes_and_merge_on_retry() {
    let dir = tempfile::tempdir().unwrap();
    let portable = dir.path().join("horizon-data");
    let from = portable.join("moved");
    let prefs = from.join("My Character/settings");
    json(
        &portable.join("data/settings"),
        serde_json::json!({"logDirectory":"moved","account":"test","password":"not-for-feather","showSeconds":true,"horizonAutoLogin":true}),
    );
    json(
        &from.join("_/settings/settings"),
        serde_json::json!({"showAvatars":false}),
    );
    json(
        &prefs.join("recent"),
        serde_json::json!([{"character":"Other"}]),
    );
    json(
        &prefs.join("pinned"),
        serde_json::json!({"channels":["Lobby"],"private":["Other"]}),
    );
    json(&prefs.join("modes"), serde_json::json!({"Lobby":"ads"}));
    json(
        &prefs.join("channelGroups"),
        serde_json::json!({"groups":[{"id":"g","name":"Rooms","channels":["Lobby"]}]}),
    );
    json(
        &prefs.join("conversationSettings"),
        serde_json::json!({"#lobby":{"notify":1,"highlight":0,"muted":true}}),
    );
    json(
        &prefs.join("favoriteEIcons"),
        serde_json::json!({"wave":true}),
    );
    json(
        &prefs.join("searchHistory"),
        serde_json::json!([{"kinks":[{"id":42,"name":"Example"}]}]),
    );
    json(
        &from.join("My Character/drafts.txt"),
        serde_json::json!({"x":{"key":"other","message":"a draft"}}),
    );
    json(
        &from.join("Second/settings/ads"),
        serde_json::json!([{"content":"hello"}]),
    );
    fs::create_dir_all(from.join("Unused/logs")).unwrap();
    let original = LogStore::new(&from);
    let records = vec![message(100, "Hi"), message(150000, "こんにちは")];
    original
        .write_records("My Character", "#lobby", "Room Title", &records)
        .unwrap();
    let src = inspect_horizon_folder(dir.path()).unwrap();
    assert_eq!(src.characters.len(), 2);
    assert_eq!(src.data_dir, from);
    assert_eq!(src.conversations(), 1);
    let settings = SettingsStore::new(dir.path().join("Feather"));
    let logs = LogStore::new(dir.path().join("LogRoot"));
    let mut general = GeneralSettings::default();
    let import = |general: &mut GeneralSettings| {
        import_horizon_folder(&src, &logs, &settings, general, |_| {}).unwrap()
    };
    let result = import(&mut general);
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    assert_eq!(result.characters_imported, 2);
    assert_eq!(result.log_messages_imported, 2);
    assert_eq!(general.account, "test");
    assert!(general.show_seconds && !general.show_avatars && !general.auto_login);
    assert_eq!(general.search_history[0].kinks[0].0, 42);
    assert!(
        !fs::read_to_string(settings.data_dir().join("general_settings.json"))
            .unwrap()
            .contains("not-for-feather")
    );
    let cs = settings.load_character("My Character");
    assert_eq!(cs.recent_private, ["Other"]);
    assert_eq!(cs.channel_groups[0].channels, ["Lobby"]);
    assert_eq!(cs.favorite_eicons, ["wave"]);
    assert_eq!(cs.channel_modes["#lobby"], ChannelMode::Ads);
    assert_eq!(
        cs.conversation_settings["#lobby"].notify,
        crate::TriState::False
    );
    assert_eq!(result.drafts_imported, 1);
    let mut text = String::new();
    settings.load_drafts("My Character").unwrap().restore(
        "other",
        "Other",
        &mut text,
        &mut String::new(),
    );
    assert_eq!(text, "a draft");
    assert_eq!(settings.load_character("Second").ads[0].content, "hello");
    let (name, index) = logs.read_index("My Character", "#lobby").unwrap();
    assert_eq!(name, "Room Title");
    assert_eq!(index.len(), 2);
    logs.append(
        "My Character",
        "#lobby",
        "Room Title",
        &message(150001, "Feather only"),
    )
    .unwrap();
    assert_eq!(import(&mut general).log_messages_imported, 0);
    original
        .append(
            "My Character",
            "#lobby",
            "Room Title",
            &message(150002, "Horizon only"),
        )
        .unwrap();
    assert_eq!(import(&mut general).log_messages_imported, 1);
    assert_eq!(
        logs.get_logs_for_day("My Character", "#lobby", None)
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        original
            .get_logs_for_day("My Character", "#lobby", None)
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        settings
            .load_character("My Character")
            .pinned_channels
            .len(),
        1
    );
    assert_eq!(settings.load_character("Second").ads.len(), 1);
    assert_eq!(general.search_history.len(), 1);
}

#[test]
fn same_folder_or_broken_logs_cannot_replace_feather_history() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("horizon");
    let dest = dir.path().join("feather");
    json(
        &from.join("data/settings"),
        serde_json::json!({"logDirectory":from.join("chats")}),
    );
    let original = LogStore::new(from.join("chats"));
    original
        .write_records("A", "test", "Test", &[message(99, "a")])
        .unwrap();
    let src = inspect_horizon_folder(&from).unwrap();
    let settings = SettingsStore::new(&dest);
    let mut general = GeneralSettings::default();
    assert!(import_horizon_folder(&src, &original, &settings, &mut general, |_| {}).is_err());
    let logs = LogStore::new(&dest);
    logs.write_records("A", "test", "Test", &[message(100, "keep")])
        .unwrap();
    fs::write(from.join("chats/A/logs/test"), [0, 0, 0]).unwrap();
    let report = import_horizon_folder(&src, &logs, &settings, &mut general, |_| {}).unwrap();
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(
        logs.get_logs_for_day("A", "test", None).unwrap()[0].text,
        "keep"
    );
}
