use super::*;
use crate::ads::{AdCampaignLaunch, LaunchCampaignError};
use fchat_storage::{AdEntry, SavedAdCampaign};

fn add_test_ads(h: &mut TestHarness) {
    h.session.char_settings.ads = vec![
        AdEntry {
            id: "ad-fantasy".into(),
            disabled: false,
            tags: vec!["fantasy".into()],
            content: "Fantasy RP ad".into(),
        },
        AdEntry {
            id: "ad-scifi".into(),
            disabled: false,
            tags: vec!["sci-fi".into()],
            content: "Sci-Fi RP ad".into(),
        },
        AdEntry {
            id: "ad-disabled".into(),
            disabled: true,
            tags: vec!["fantasy".into()],
            content: "Disabled ad".into(),
        },
    ];
}

#[test]
fn multiple_concurrent_campaigns_run_and_stop_independently() {
    let mut h = TestHarness::new("Hero");
    add_test_ads(&mut h);
    let key1 = h.join_channel("room1", "Fantasy Lobby");
    let key2 = h.join_channel("room2", "Sci-Fi Station");

    let camp_a = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Fantasy Run".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["fantasy".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room1".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 15,
        })
        .expect("campaign A should start");

    let camp_b = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Sci-Fi Specific".into(),
            preset_id: None,
            use_specific_ads: true,
            selected_tags: vec![],
            selected_ad_ids: vec!["ad-scifi".into(), "ad-disabled".into()],
            target_channel_ids: vec!["room2".into()],
            random_order: true,
            timeout_mins: 120,
            interval_mins: 20,
        })
        .expect("campaign B should start");

    assert_eq!(h.session.active_ad_campaign_count(), 2);
    assert_eq!(
        h.session.channel_active_campaign_name("room1"),
        Some("Fantasy Run")
    );
    assert_eq!(
        h.session.channel_active_campaign_name("room2"),
        Some("Sci-Fi Specific")
    );

    let conv1 = h.session.conversation(&key1).unwrap();
    assert_eq!(conv1.ad_runner.ads, vec!["Fantasy RP ad"]);
    let conv2 = h.session.conversation(&key2).unwrap();
    assert_eq!(conv2.ad_runner.ads, vec!["Sci-Fi RP ad"]);

    // Stopping campaign A leaves campaign B untouched.
    h.session.stop_ad_campaign(&camp_a);
    assert_eq!(h.session.active_ad_campaign_count(), 1);
    assert!(h.session.channel_active_campaign_name("room1").is_none());
    assert_eq!(
        h.session.channel_active_campaign_name("room2"),
        Some("Sci-Fi Specific")
    );

    h.session.stop_ad_campaign(&camp_b);
    assert_eq!(h.session.active_ad_campaign_count(), 0);
    assert!(!h.session.has_active_ads());
}

#[test]
fn overlapping_channel_campaign_returns_error_without_partial_start() {
    let mut h = TestHarness::new("Hero");
    add_test_ads(&mut h);
    h.join_channel("room1", "Frontpage");
    let key2 = h.join_channel("room2", "Lounge");

    h.session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "First Campaign".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["fantasy".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room1".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .expect("first campaign starts");

    // Attempting to launch across room1 (busy) and room2 (free) must fail atomically.
    let err = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Second Campaign".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["sci-fi".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["ROOM1".into(), "room2".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .expect_err("overlapping channel must fail");

    match &err {
        LaunchCampaignError::ChannelConflicts(conflicts) => {
            assert_eq!(conflicts.len(), 1);
            assert_eq!(conflicts[0].channel_name, "Frontpage");
            assert_eq!(
                conflicts[0].campaign_name.as_deref(),
                Some("First Campaign")
            );
        }
        other => panic!("expected ChannelConflicts, got {other:?}"),
    }
    let msg = err.to_string();
    assert!(msg.contains("Frontpage"));
    assert!(msg.contains("First Campaign"));

    // room2 must remain inactive and only 1 campaign should exist.
    assert!(!h.session.conversation(&key2).unwrap().ad_runner.active);
    assert_eq!(h.session.active_ad_campaign_count(), 1);
}

#[test]
fn saved_campaigns_persist_launch_rename_conflict_and_delete() {
    let mut h = TestHarness::new("Hero");
    add_test_ads(&mut h);
    h.join_channel("room1", "Frontpage");
    h.join_channel("room2", "Lounge");

    let saved_id = h.session.save_ad_campaign(SavedAdCampaign {
        id: String::new(),
        name: "Evening Fantasy".into(),
        use_specific_ads: false,
        tags: vec!["fantasy".into()],
        ad_ids: vec![],
        channels: vec!["room1".into()],
        random_order: true,
        timeout_mins: 120,
        interval_mins: 15,
    });

    // Verify persisted to character_settings.json on disk.
    let reloaded = h.session.settings_store.load_character("Hero");
    assert_eq!(reloaded.ad_campaigns.len(), 1);
    assert_eq!(reloaded.ad_campaigns[0].id, saved_id);
    assert_eq!(reloaded.ad_campaigns[0].name, "Evening Fantasy");

    // Launch saved preset directly.
    let active_id = h
        .session
        .launch_saved_ad_campaign(&saved_id)
        .expect("saved campaign launches");
    assert_eq!(
        h.session.running_campaign_for_preset(&saved_id),
        Some(active_id.as_str())
    );

    // Another saved campaign sharing room1 must fail with a conflict error.
    let conflicting_id = h.session.save_ad_campaign(SavedAdCampaign {
        id: String::new(),
        name: "All Rooms".into(),
        use_specific_ads: false,
        tags: vec![],
        ad_ids: vec![],
        channels: vec!["room1".into(), "room2".into()],
        random_order: false,
        timeout_mins: 180,
        interval_mins: 10,
    });
    assert!(matches!(
        h.session.launch_saved_ad_campaign(&conflicting_id),
        Err(LaunchCampaignError::ChannelConflicts(_))
    ));

    // Renaming the running saved preset updates the live campaign display name too.
    h.session.save_ad_campaign(SavedAdCampaign {
        id: saved_id.clone(),
        name: "Night Fantasy".into(),
        use_specific_ads: false,
        tags: vec!["fantasy".into()],
        ad_ids: vec![],
        channels: vec!["room1".into()],
        random_order: true,
        timeout_mins: 120,
        interval_mins: 15,
    });
    assert_eq!(
        h.session.channel_active_campaign_name("room1"),
        Some("Night Fantasy")
    );

    // Deleting the saved preset leaves the running instance alive until stopped.
    h.session.delete_ad_campaign(&saved_id);
    assert!(h.session.running_campaign_for_preset(&saved_id).is_none());
    assert_eq!(h.session.active_ad_campaign_count(), 1);
}

#[test]
fn stopping_or_closing_channels_prunes_finished_campaigns() {
    let mut h = TestHarness::new("Hero");
    add_test_ads(&mut h);
    let key1 = h.join_channel("room1", "Room 1");
    let key2 = h.join_channel("room2", "Room 2");

    h.session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Multi Room".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec![],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room1".into(), "room2".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .unwrap();

    assert_eq!(h.session.active_campaigns[0].channel_ids.len(), 2);

    h.session.stop_channel_ads(&key1);
    assert_eq!(h.session.active_campaigns.len(), 1);
    assert_eq!(h.session.active_campaigns[0].channel_ids.len(), 1);

    h.session.close_conversation(&key2);
    assert!(h.session.active_campaigns.is_empty());
    assert!(!h.session.has_active_ads());
}

#[test]
fn chat_only_channels_rejected_and_unnamed_campaigns_numbered() {
    let mut h = TestHarness::new("Hero");
    add_test_ads(&mut h);
    h.join_channel("chatonly", "Chat Only");
    h.session.channels.get_mut("chatonly").unwrap().mode = ChannelMode::Chat;

    let err = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: String::new(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec![],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["chatonly".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .unwrap_err();
    assert_eq!(err, LaunchCampaignError::NoTargetChannels);

    h.join_channel("r1", "R1");
    h.join_channel("r2", "R2");
    h.session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "  ".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec![],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["r1".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .unwrap();
    h.session
        .launch_ad_campaign(AdCampaignLaunch {
            name: String::new(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec![],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["r2".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .unwrap();

    assert_eq!(h.session.channel_active_campaign_name("r1"), Some("Campaign 1"));
    assert_eq!(h.session.channel_active_campaign_name("r2"), Some("Campaign 2"));
}
