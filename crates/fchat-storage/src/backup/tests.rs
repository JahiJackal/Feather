use super::*;

#[test]
fn test_v2_horizon_backup_inspect_import_and_merge() {
    let tmp = std::env::temp_dir().join(format!("horizon_rs_bk_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let zip_path = tmp.join("horizon-export-2026.zip");

    {
        let f = File::create(&zip_path).unwrap();
        let mut zw = ZipWriter::new(f);
        let opts = SimpleFileOptions::default();

        zw.start_file("manifest.json", opts).unwrap();
        zw.write_all(
            br#"{
              "version": 2,
              "createdAt": "2026-12-11T00:00:00Z",
              "app": "horizon",
              "expectedFiles": 5,
              "characters": ["Alice"],
              "includes": { "generalSettings": true, "logs": true, "jsonLogs": true }
            }"#,
        )
        .unwrap();

        zw.start_file("settings", opts).unwrap();
        zw.write_all(br#"{"account":"testacc","use12HourTime":true}"#)
            .unwrap();

        zw.start_file("characters/Alice/conversation-names.json", opts)
            .unwrap();
        zw.write_all(br##"{"#frontpage":"Frontpage","bob":"Bob"}"##)
            .unwrap();

        zw.start_file("characters/Alice/logs/#frontpage.json", opts)
            .unwrap();
        zw.write_all(
            br#"[
              {"time": 1700000100, "type": 0, "sender": "Bob", "text": "Hello from v2 backup!"},
              {"time": 1700000200, "type": 1, "sender": "Alice", "text": "waves back"}
            ]"#,
        )
        .unwrap();

        zw.start_file("characters/Alice/settings/pinned", opts)
            .unwrap();
        zw.write_all(br#"{"channels":["Frontpage"],"private":["Bob"]}"#)
            .unwrap();

        zw.start_file("characters/Alice/settings/ads", opts)
            .unwrap();
        zw.write_all(br#"[{"disabled":false,"tags":["rp"],"content":"Looking for RP!"}]"#)
            .unwrap();

        zw.finish().unwrap();
    }

    let insp = inspect_horizon_backup(&zip_path).unwrap();
    assert!(insp.manifest.is_some());
    assert!(insp.has_general_settings);
    assert_eq!(insp.characters.len(), 1);
    assert_eq!(insp.characters[0].name, "Alice");
    assert!(insp.characters[0].has_logs);
    assert!(insp.characters[0].has_pinned);
    assert!(insp.characters[0].has_ads);

    let data_dir = tmp.join("data");
    let log_store = LogStore::new(&data_dir);
    let settings_store = SettingsStore::new(&data_dir);
    let mut general = GeneralSettings::default();

    // Pre-seed one overlapping message + one newer local message to test merge deduplication
    log_store
        .append(
            "Alice",
            "#frontpage",
            "Frontpage",
            &LogRecord {
                time: Utc.timestamp_opt(1700000100, 0).unwrap(),
                msg_type: LogMessageType::Message,
                sender: "Bob".into(),
                text: "Hello from v2 backup!".into(),
            },
        )
        .unwrap();
    log_store
        .append(
            "Alice",
            "#frontpage",
            "Frontpage",
            &LogRecord {
                time: Utc.timestamp_opt(1700000300, 0).unwrap(),
                msg_type: LogMessageType::Message,
                sender: "Alice".into(),
                text: "Local newer message".into(),
            },
        )
        .unwrap();

    let opts = BackupImportOptions::all_from_inspection(&insp);
    let report =
        import_horizon_backup(&zip_path, &opts, &log_store, &settings_store, &mut general).unwrap();
    assert_eq!(report.characters_imported, 1);
    assert_eq!(report.log_conversations_imported, 1);
    assert_eq!(report.log_messages_imported, 3); // 1 overlapping deduped + 1 imported + 1 local!
    assert!(general.use_12_hour_time);
    assert_eq!(general.account, "testacc");

    let recs = log_store
        .get_logs_for_day("Alice", "#frontpage", None)
        .unwrap();
    assert_eq!(recs.len(), 3);
    assert_eq!(recs[0].text, "Hello from v2 backup!");
    assert_eq!(recs[1].text, "waves back");
    assert_eq!(recs[2].text, "Local newer message");

    let cs = settings_store.load_character("Alice");
    assert_eq!(cs.pinned_channels, vec!["Frontpage"]);
    assert_eq!(cs.pinned_private, vec!["Bob"]);
    assert_eq!(cs.ads.len(), 1);
    assert_eq!(cs.ads[0].content, "Looking for RP!");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_import_horizon_object_favorite_eicons_and_recent() {
    let tmp = std::env::temp_dir().join(format!("horizon_rs_eicons_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let zip_path = tmp.join("horizon-export-eicons.zip");

    {
        let f = File::create(&zip_path).unwrap();
        let mut zw = ZipWriter::new(f);
        let opts = SimpleFileOptions::default();

        zw.start_file("manifest.json", opts).unwrap();
        zw.write_all(
            br#"{
              "version": 2,
              "createdAt": "2026-12-11T00:00:00Z",
              "app": "horizon",
              "expectedFiles": 2,
              "characters": ["Thick Smoke"],
              "includes": { "eicons": true }
            }"#,
        )
        .unwrap();

        // Horizon stores pinned eicons as a JSON object mapping name -> true.
        zw.start_file("characters/Thick Smoke/settings/favoriteEIcons", opts)
            .unwrap();
        zw.write_all(br#"{"weedcat":true,"mary00":true,"drool12":true}"#)
            .unwrap();

        // Recently used eicons are a plain JSON array.
        zw.start_file("characters/Thick Smoke/settings/recentEIcons", opts)
            .unwrap();
        zw.write_all(br#"["yawngin","wavesaberwave"]"#).unwrap();

        zw.finish().unwrap();
    }

    let insp = inspect_horizon_backup(&zip_path).unwrap();
    assert_eq!(insp.characters.len(), 1);
    assert_eq!(insp.characters[0].name, "Thick Smoke");
    assert!(insp.characters[0].has_eicons);

    let data_dir = tmp.join("data");
    let log_store = LogStore::new(&data_dir);
    let settings_store = SettingsStore::new(&data_dir);
    let mut general = GeneralSettings::default();
    let opts = BackupImportOptions::all_from_inspection(&insp);
    let report =
        import_horizon_backup(&zip_path, &opts, &log_store, &settings_store, &mut general).unwrap();
    assert_eq!(report.characters_imported, 1);

    let cs = settings_store.load_character("Thick Smoke");
    // Object keys are imported in JSON-object (alphabetical) order; order is not meaningful.
    let mut faves = cs.favorite_eicons.clone();
    faves.sort();
    assert_eq!(
        faves,
        vec![
            "drool12".to_string(),
            "mary00".to_string(),
            "weedcat".to_string()
        ]
    );
    assert_eq!(
        cs.recent_eicons,
        vec!["yawngin".to_string(), "wavesaberwave".to_string()]
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_rejects_log_viewer_zip_export() {
    let tmp = std::env::temp_dir().join(format!("horizon_rs_lv_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let zip_path = tmp.join("logs-viewer.zip");
    {
        let f = File::create(&zip_path).unwrap();
        let mut zw = ZipWriter::new(f);
        zw.start_file("Frontpage/2026-12-10.txt", SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"[12:00] Bob: hi").unwrap();
        zw.finish().unwrap();
    }
    let err = inspect_horizon_backup(&zip_path).unwrap_err();
    assert!(matches!(err, BackupError::LogViewerExportNotSupported));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_export_and_reimport_roundtrip_and_auto_backup_pruning() {
    let tmp = std::env::temp_dir().join(format!("fchat_rs_exp_ut_{}", Uuid::new_v4()));
    let src_data = tmp.join("src_data");
    let dst_data = tmp.join("dst_data");
    let backups_dir = tmp.join("backups");
    std::fs::create_dir_all(&src_data).unwrap();
    std::fs::create_dir_all(&dst_data).unwrap();

    let src_logs = LogStore::new(&src_data);
    let src_settings = SettingsStore::new(&src_data);
    let mut src_general = GeneralSettings::default();
    src_general.account = "export_acc".into();
    src_general.font_size = 17.5;
    src_general.auto_backup.max_backups_to_keep = 2;
    src_settings.save_general(&src_general).unwrap();

    let mut cs = crate::CharacterSettings::default();
    cs.pinned_channels = vec!["Frontpage".into()];
    cs.favorite_eicons = vec!["party".into()];
    cs.eicon_usage = vec![("party".into(), 7)];
    cs.eicon_usage_sources = [("device".into(), [("party".into(), 7)].into())].into();
    src_settings.save_character("Nova", &cs);

    src_logs
        .append(
            "Nova",
            "#frontpage",
            "Frontpage",
            &LogRecord {
                time: Utc.timestamp_opt(1700001000, 0).unwrap(),
                msg_type: LogMessageType::Message,
                sender: "Nova".into(),
                text: "Export roundtrip test!".into(),
            },
        )
        .unwrap();

    let inv = inspect_local_backup_data(&src_settings, &src_logs);
    assert_eq!(inv.characters.len(), 1);
    assert_eq!(inv.characters[0].name, "Nova");
    assert_eq!(inv.characters[0].log_file_count, 1);

    let export_zip = tmp.join("manual-export.zip");
    let opts = BackupExportOptions::all_from_inventory(&inv);
    let exp_rep =
        export_backup(&export_zip, &opts, &src_logs, &src_settings, &src_general).unwrap();
    assert_eq!(exp_rep.characters_exported, 1);
    assert_eq!(exp_rep.log_files_exported, 1);
    assert!(exp_rep.archive_bytes > 0);

    // Inspect & verify Horizon v2 manifest + entries + import into a fresh data dir
    let insp = inspect_horizon_backup(&export_zip).unwrap();
    let manifest = insp.manifest.as_ref().unwrap();
    assert_eq!(manifest.app, "horizon");
    assert_eq!(manifest.version, 2);
    assert!(manifest.includes.general_settings);
    assert!(manifest.includes.logs);
    assert!(manifest.includes.pinned);
    assert!(manifest.includes.eicons);
    assert!(!manifest.includes.json_logs);
    assert!(insp.has_general_settings);
    assert_eq!(insp.characters.len(), 1);

    // Verify Horizon-required entries exist directly inside the ZIP
    {
        let f = File::open(&export_zip).unwrap();
        let mut za = ZipArchive::new(f).unwrap();
        assert!(za.by_name("manifest.json").is_ok());
        assert!(za.by_name("settings").is_ok());
        assert!(za.by_name("characters/Nova/settings/pinned").is_ok());
        assert!(za
            .by_name("characters/Nova/settings/favoriteEIcons")
            .is_ok());
        assert!(za.by_name("characters/Nova/logs/#frontpage").is_ok());
        assert!(za.by_name("characters/Nova/logs/#frontpage.idx").is_ok());
    }

    let dst_logs = LogStore::new(dst_data.join("custom-logs"));
    let dst_settings = SettingsStore::new(&dst_data);
    let mut dst_general = GeneralSettings::default();
    dst_general.custom_log_dir = Some(dst_logs.root_dir().to_owned());
    let imp_opts = BackupImportOptions::all_from_inspection(&insp);
    let imp_rep = import_horizon_backup(
        &export_zip,
        &imp_opts,
        &dst_logs,
        &dst_settings,
        &mut dst_general,
    )
    .unwrap();
    assert_eq!(imp_rep.characters_imported, 1);
    assert_eq!(imp_rep.log_messages_imported, 1);
    assert_eq!(dst_general.account, "export_acc");
    assert_eq!(
        dst_general.custom_log_dir.as_deref(),
        Some(dst_logs.root_dir())
    );
    assert!((dst_general.font_size - 17.5).abs() < 0.01);
    let restored_cs = dst_settings.load_character("Nova");
    assert_eq!(restored_cs.pinned_channels, vec!["Frontpage"]);
    assert_eq!(restored_cs.favorite_eicons, vec!["party"]);
    assert_eq!(restored_cs.eicon_usage, cs.eicon_usage);
    assert_eq!(restored_cs.eicon_usage_sources, cs.eicon_usage_sources);

    // Test auto-backup creation + retention pruning (max_backups_to_keep = 2)
    std::fs::create_dir_all(&backups_dir).unwrap();
    for idx in 0..3 {
        let fake = backups_dir.join(format!(
            "fchat-rs-auto-backup-2026-01-0{}_000000.zip",
            idx + 1
        ));
        std::fs::write(&fake, b"old").unwrap();
    }
    let auto_rep = run_auto_backup(&src_settings, &src_logs, &src_general, &backups_dir).unwrap();
    assert!(auto_rep.zip_path.is_file());
    let listed = list_existing_backups(&backups_dir);
    assert_eq!(listed.len(), 2);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn draft_only_character_roundtrips_through_zip_when_selected() {
    let tmp = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(tmp.path().join("src"));
    let logs = LogStore::new(tmp.path().join("logs"));
    let mut drafts = crate::drafts::Drafts::default();
    drafts.update("#room", "unfinished", "ad");
    store.save_drafts("Owner", &mut drafts).unwrap();
    let inventory = inspect_local_backup_data(&store, &logs);
    assert!(inventory.characters[0].has_drafts);
    let mut options = BackupExportOptions::all_from_inventory(&inventory);
    let zip = tmp.path().join("drafts.zip");
    let mut general = GeneralSettings::default();
    export_backup(&zip, &options, &logs, &store, &general).unwrap();
    let info = inspect_horizon_backup(&zip).unwrap();
    assert!(info.manifest.as_ref().unwrap().includes.drafts);
    assert!(info.characters[0].has_drafts);

    let mut restore = BackupImportOptions::all_from_inspection(&info);
    assert!(restore.include_drafts);
    let dest = SettingsStore::new(tmp.path().join("dest"));
    restore.include_general_settings = false;
    restore.include_drafts = false;
    import_horizon_backup(&zip, &restore, &logs, &dest, &mut general).unwrap();
    assert!(dest.load_drafts("Owner").unwrap().is_empty());

    restore.include_drafts = true;
    for expected in [2, 0] {
        let report = import_horizon_backup(&zip, &restore, &logs, &dest, &mut general).unwrap();
        assert_eq!(report.drafts_imported, expected);
    }
    let mut recovered = dest.load_drafts("Owner").unwrap();
    let (mut chat, mut ad) = (String::new(), String::new());
    recovered.restore("#room", "Room", &mut chat, &mut ad);
    assert_eq!(chat, "unfinished");
    assert_eq!(ad, "ad");

    options.include_drafts = false;
    let excluded = tmp.path().join("excluded.zip");
    export_backup(&excluded, &options, &logs, &store, &general).unwrap();
    let info = inspect_horizon_backup(&excluded).unwrap();
    assert!(!info.manifest.unwrap().includes.drafts);
    assert!(info.characters.is_empty());
}

#[test]
fn zip_restore_never_publishes_a_partial_log_or_index() {
    let temp = tempfile::tempdir().unwrap();
    let logs = LogStore::new(temp.path());
    let settings = SettingsStore::new(temp.path());
    let dir = logs.logs_dir("Alice");
    let data = dir.join("bob");
    let idx = dir.join("bob.idx");
    logs.append(
        "Alice",
        "bob",
        "Bob",
        &LogRecord {
            time: Utc.timestamp_opt(1700000100, 0).unwrap(),
            msg_type: LogMessageType::Message,
            sender: "Bob".into(),
            text: "Local history".into(),
        },
    )
    .unwrap();
    let original = std::fs::read(&data).unwrap();
    let original_index = std::fs::read(&idx).unwrap();
    let mut broken = original.clone();
    broken.extend_from_slice(&original[..original.len() - 1]);
    let incoming = br#"[{"time":1700000200,"type":0,"sender":"Alice","text":"New"}]"#;
    for (key, bytes, local, merge) in [
        ("bob.json", incoming.as_slice(), &broken, true),
        ("bob", broken.as_slice(), &original, false),
        ("bob", broken.as_slice(), &original, true),
    ] {
        std::fs::write(&data, local).unwrap();
        let path = temp.path().join("backup.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        zip.start_file(
            format!("characters/Alice/logs/{key}"),
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(bytes).unwrap();
        zip.finish().unwrap();
        let mut opts =
            BackupImportOptions::all_from_inspection(&inspect_horizon_backup(&path).unwrap());
        opts.merge_logs = merge;
        let report = import_horizon_backup(
            &path,
            &opts,
            &logs,
            &settings,
            &mut GeneralSettings::default(),
        )
        .unwrap();
        assert_eq!(report.warnings.len(), 1);
        assert_eq!(report.log_conversations_imported, 0);
        assert_eq!(&std::fs::read(&data).unwrap(), local);
        assert_eq!(std::fs::read(&idx).unwrap(), original_index);
    }
}

/// 22-D: ZIP export/import round-trip preserves saved ad IDs and campaign presets.
#[test]
fn acceptance_22d_zip_roundtrip_preserves_ad_campaigns() {
    use crate::{AdEntry, CharacterSettings, SavedAdCampaign};

    let src_dir = tempfile::tempdir().unwrap();
    let dst_dir = tempfile::tempdir().unwrap();
    let src_logs = LogStore::new(src_dir.path());
    let src_settings = SettingsStore::new(src_dir.path());

    let mut cs = CharacterSettings::default();
    cs.ads.push(AdEntry {
        id: "ad-stable-1".into(),
        disabled: false,
        tags: vec!["fantasy".into()],
        content: "Looking for adventure".into(),
    });
    cs.ad_campaigns.push(SavedAdCampaign {
        id: "camp-stable-1".into(),
        name: "Night Shift".into(),
        use_specific_ads: true,
        tags: vec![],
        ad_ids: vec!["ad-stable-1".into(), "ad-missing-2".into()],
        channels: vec!["Frontpage".into()],
        random_order: true,
        timeout_mins: 120,
        interval_mins: 20,
    });
    src_settings.save_character("Aster", &cs);

    let inv = inspect_local_backup_data(&src_settings, &src_logs);
    let zip_path = src_dir.path().join("campaigns.zip");
    export_backup(
        &zip_path,
        &BackupExportOptions::all_from_inventory(&inv),
        &src_logs,
        &src_settings,
        &GeneralSettings::default(),
    )
    .unwrap();

    let dst_logs = LogStore::new(dst_dir.path());
    let dst_settings = SettingsStore::new(dst_dir.path());
    let info = inspect_horizon_backup(&zip_path).unwrap();
    let opts = BackupImportOptions::all_from_inspection(&info);
    import_horizon_backup(
        &zip_path,
        &opts,
        &dst_logs,
        &dst_settings,
        &mut GeneralSettings::default(),
    )
    .unwrap();

    let restored = dst_settings.load_character("Aster");
    assert_eq!(restored.ads.len(), 1);
    assert_eq!(restored.ads[0].id, "ad-stable-1");
    assert_eq!(restored.ad_campaigns.len(), 1);
    assert_eq!(restored.ad_campaigns[0].id, "camp-stable-1");
    assert_eq!(restored.ad_campaigns[0].ad_ids, vec!["ad-stable-1", "ad-missing-2"]);
    assert_eq!(restored.ad_campaigns[0].interval_mins, 20);
}
