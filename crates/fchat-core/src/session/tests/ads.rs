use super::*;
use crate::ads::{
    count_eicons_in_text, is_command_like_ad, AdCampaignLaunch, AdSnapshotItem,
    LaunchCampaignError, DEFAULT_CAMPAIGN_DURATION,
};
use crate::session::AdPostOutcome;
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

fn confirm_room(h: &mut TestHarness, channel: &str, title: &str, mode: ChannelMode) -> String {
    if h.session.socket.is_none() {
        h.session.socket = Some(1);
    }
    let key = h.join_channel(channel, title);
    h.session.handle_server_command(
        ServerCommand::Ich {
            users: vec![h.session.own_character.clone()],
            channel: channel.into(),
            mode,
        },
        &h.general,
        true,
    );
    key
}

/// 22-E: Concurrent campaigns, atomic conflict rejection, independent stop.
#[test]
fn acceptance_22e_concurrent_campaigns_and_atomic_conflict_rejection() {
    let mut h = TestHarness::new("Aster");
    add_test_ads(&mut h);
    let key_a = confirm_room(&mut h, "room-a", "Room A", ChannelMode::Both);
    let key_b = confirm_room(&mut h, "room-b", "Room B", ChannelMode::Ads);
    let key_c = confirm_room(&mut h, "room-c", "Room C", ChannelMode::Both);
    let key_d = confirm_room(&mut h, "room-d", "Room D", ChannelMode::Both);

    let camp1 = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Fantasy Run".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["fantasy".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room-a".into(), "room-b".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 15,
        })
        .expect("campaign 1 should start");

    let camp2 = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Sci-Fi Run".into(),
            preset_id: None,
            use_specific_ads: true,
            selected_tags: vec![],
            selected_ad_ids: vec!["ad-scifi".into(), "ad-disabled".into()],
            target_channel_ids: vec!["room-c".into()],
            random_order: false,
            timeout_mins: 120,
            interval_mins: 20,
        })
        .expect("campaign 2 should start");

    assert_eq!(h.session.active_ad_campaign_count(), 2);

    // Attempting C (occupied) + D (idle) must fail atomically and leave D idle.
    let err = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Overlap".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec![],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room-c".into(), "room-d".into()],
            random_order: false,
            timeout_mins: 60,
            interval_mins: 10,
        })
        .unwrap_err();
    match err {
        LaunchCampaignError::ChannelConflicts(conflicts) => {
            assert_eq!(conflicts.len(), 1);
            assert_eq!(conflicts[0].channel_name, "Room C");
            assert_eq!(conflicts[0].campaign_name.as_deref(), Some("Sci-Fi Run"));
        }
        other => panic!("expected ChannelConflicts, got {other:?}"),
    }
    assert!(!h.session.conversation(&key_d).unwrap().ad_runner.active);
    assert!(h.session.conversation(&key_a).unwrap().ad_runner.active);
    assert!(h.session.conversation(&key_b).unwrap().ad_runner.active);
    assert!(h.session.conversation(&key_c).unwrap().ad_runner.active);

    // Stopping camp1 leaves camp2 running.
    h.session.stop_ad_campaign(&camp1);
    assert_eq!(h.session.active_ad_campaign_count(), 1);
    assert!(!h.session.conversation(&key_a).unwrap().ad_runner.active);
    assert!(h.session.conversation(&key_c).unwrap().ad_runner.active);

    h.session.stop_ad_campaign(&camp2);
    assert_eq!(h.session.active_ad_campaign_count(), 0);
}

/// 22-C: Queued ad failure preserves newer draft, enforces cooldown & active runner,
/// and cancels stale queued posts on lost membership.
#[test]
fn acceptance_22c_manual_post_ad_queue_cooldown_runner_and_membership() {
    let mut h = TestHarness::new("Aster");
    add_test_ads(&mut h);
    let key = confirm_room(&mut h, "room1", "Mixed Room", ChannelMode::Both);

    // Send a chat message first to trigger the 1250ms post throttle.
    h.session.conversation_mut(&key).unwrap().entered_chat = "hello".into();
    h.session.send_input(&key, &h.general);
    let _ = h.drain_sent();

    // Queue an ad while throttled.
    h.session.conversation_mut(&key).unwrap().entered_ad = "First ad draft".into();
    assert_eq!(h.session.post_ad(&key, &h.general), AdPostOutcome::Queued);
    assert!(h.session.conversation(&key).unwrap().entered_ad.is_empty());

    // User types a newer draft before the queued ad drains.
    h.session.conversation_mut(&key).unwrap().entered_ad = "Newer edited draft".into();

    // Simulate room switching to Chat-only before queued ad drains -> queued ad fails
    // without overwriting the newer draft or sending any LRP.
    h.session.handle_server_command(
        ServerCommand::Rmo {
            mode: ChannelMode::Chat,
            channel: "room1".into(),
        },
        &h.general,
        true,
    );
    assert_eq!(
        h.session.conversation(&key).unwrap().entered_ad,
        "Newer edited draft"
    );
    assert!(h
        .drain_sent()
        .iter()
        .all(|c| !matches!(c, ClientCommand::Lrp { .. })));

    // Switch back to Both, send a real ad, verify manual cooldown blocks immediate repeat.
    h.session.handle_server_command(
        ServerCommand::Rmo {
            mode: ChannelMode::Both,
            channel: "room1".into(),
        },
        &h.general,
        true,
    );
    h.session.last_post_at = Some(Instant::now() - Duration::from_secs(10));
    assert_eq!(h.session.post_ad(&key, &h.general), AdPostOutcome::Sent);
    assert!(h
        .drain_sent()
        .iter()
        .any(|c| matches!(c, ClientCommand::Lrp { .. })));

    h.session.conversation_mut(&key).unwrap().entered_ad = "Second ad".into();
    assert!(matches!(
        h.session.post_ad(&key, &h.general),
        AdPostOutcome::Blocked(_)
    ));
    assert_eq!(
        h.session.conversation(&key).unwrap().entered_ad,
        "Second ad"
    );

    // Clear cooldown, start automatic campaign -> manual post blocked.
    h.session
        .conversation_mut(&key)
        .unwrap()
        .ad_runner
        .manual_cooldown_until = None;
    h.session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Auto".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["fantasy".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room1".into()],
            random_order: false,
            timeout_mins: 60,
            interval_mins: 10,
        })
        .unwrap();
    assert!(matches!(
        h.session.post_ad(&key, &h.general),
        AdPostOutcome::Blocked(_)
    ));
}

/// 22-F: Controlled clock across startup, [ads: 30m] description delay, flood limit,
/// renewal (3h from renewal), expiry, and background reconnect with two characters.
#[test]
fn acceptance_22f_controlled_clock_coordinator_renewal_expiry_and_reconnect() {
    let coordinator = GlobalAdCoordinator::new();
    let mut aster = TestHarness::new("Aster");
    let mut birch = TestHarness::new("Birch");
    aster.session.ad_coordinator = coordinator.clone();
    birch.session.ad_coordinator = coordinator;
    add_test_ads(&mut aster);
    add_test_ads(&mut birch);

    let key_a = confirm_room(&mut aster, "room-a", "Room A", ChannelMode::Ads);
    let key_b = confirm_room(&mut birch, "room-b", "Room B", ChannelMode::Ads);
    aster.session.handle_server_command(
        ServerCommand::Cds {
            channel: "room-a".into(),
            description: "Welcome! [ads: 30m]".into(),
        },
        &aster.general,
        true,
    );

    let t0 = Instant::now();
    let camp_a = aster
        .session
        .launch_ad_campaign_snapshot_at(
            t0,
            "Aster Run".into(),
            None,
            vec![AdSnapshotItem {
                source_id: Some("ad-fantasy".into()),
                content: "Fantasy RP ad".into(),
            }],
            vec!["room-a".into()],
            false,
            60,
            10,
        )
        .unwrap();
    birch
        .session
        .launch_ad_campaign_snapshot_at(
            t0,
            "Birch Run".into(),
            None,
            vec![AdSnapshotItem {
                source_id: Some("ad-scifi".into()),
                content: "Sci-Fi RP ad".into(),
            }],
            vec!["room-b".into()],
            false,
            60,
            10,
        )
        .unwrap();

    // Advance past startup jitter (35s): Aster claims the shared coordinator slot;
    // Birch is paced by GlobalAdCoordinator (7.5s) at the same instant.
    let t1 = t0 + Duration::from_secs(35);
    assert!(aster.session.tick_at(&aster.general, false, t1));
    assert_eq!(
        aster
            .drain_sent()
            .into_iter()
            .filter(|c| matches!(c, ClientCommand::Lrp { .. }))
            .count(),
        1
    );
    assert!(!birch.session.tick_at(&birch.general, false, t1));
    assert_eq!(
        birch
            .drain_sent()
            .into_iter()
            .filter(|c| matches!(c, ClientCommand::Lrp { .. }))
            .count(),
        0
    );

    // 8 seconds later, Birch claims the next shared slot.
    let t2 = t1 + Duration::from_secs(8);
    assert!(birch.session.tick_at(&birch.general, false, t2));
    assert_eq!(
        birch
            .drain_sent()
            .into_iter()
            .filter(|c| matches!(c, ClientCommand::Lrp { .. }))
            .count(),
        1
    );

    // Aster's next post respects [ads: 30m] description delay (>= 1800s from t1).
    let next_aster = aster
        .session
        .conversation(&key_a)
        .unwrap()
        .ad_runner
        .next_post_due
        .unwrap();
    assert!(next_aster >= t1 + Duration::from_secs(1800));

    // Renew Aster's campaign at t2 -> expires 3 hours from t2.
    aster.session.renew_ad_campaign_at(&camp_a, t2);
    assert_eq!(
        aster
            .session
            .conversation(&key_a)
            .unwrap()
            .ad_runner
            .expire_due,
        Some(t2 + DEFAULT_CAMPAIGN_DURATION)
    );

    // Simulate disconnect + reconnect past due time -> no catch-up burst (at most 1 post).
    aster.session.handle_ws_event(
        WsEvent::StatusChanged(ConnectionStatus::Reconnecting {
            attempt: 1,
            wait_secs: 10,
        }),
        &aster.general,
        false,
    );
    let t_later = t1 + Duration::from_secs(3600);
    // While disconnected, no ad is sent.
    aster.session.tick_at(&aster.general, false, t_later);
    assert!(aster
        .drain_sent()
        .iter()
        .all(|c| !matches!(c, ClientCommand::Lrp { .. })));

    // Reconnect on new socket 2 and confirm JCH + ICH.
    aster.session.socket = Some(2);
    aster.session.status = ConnectionStatus::Connected;
    confirm_room(&mut aster, "room-a", "Room A", ChannelMode::Ads);
    aster.session.tick_at(&aster.general, false, t_later);
    let post_count = aster
        .drain_sent()
        .into_iter()
        .filter(|c| matches!(c, ClientCommand::Lrp { .. }))
        .count();
    assert_eq!(post_count, 1, "must post once after reconnect, no burst");

    // Advance past Birch's 60m expiry -> Birch expires and prunes.
    let t_exp = t0 + Duration::from_secs(61 * 60);
    birch.session.tick_at(&birch.general, false, t_exp);
    assert!(!birch.session.conversation(&key_b).unwrap().ad_runner.active);
    assert_eq!(birch.session.active_ad_campaign_count(), 0);
}

/// 22-G: Stop one room, close another, stop all as Aster, Birch unaffected,
/// and fresh session has no running campaign.
#[test]
fn acceptance_22g_scoped_stop_close_prune_and_fresh_restart() {
    let mut aster = TestHarness::new("Aster");
    let mut birch = TestHarness::new("Birch");
    add_test_ads(&mut aster);
    add_test_ads(&mut birch);

    let key_a = confirm_room(&mut aster, "room-a", "Room A", ChannelMode::Both);
    let key_b = confirm_room(&mut aster, "room-b", "Room B", ChannelMode::Both);
    let key_c = confirm_room(&mut aster, "room-c", "Room C", ChannelMode::Both);
    let key_birch = confirm_room(&mut birch, "room-a", "Room A", ChannelMode::Both);

    let camp1 = aster
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Two Rooms".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["fantasy".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room-a".into(), "room-b".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .unwrap();
    aster
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Third Room".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["scifi".into(), "sci-fi".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room-c".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .unwrap();
    birch
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Birch Run".into(),
            preset_id: None,
            use_specific_ads: false,
            selected_tags: vec!["fantasy".into()],
            selected_ad_ids: vec![],
            target_channel_ids: vec!["room-a".into()],
            random_order: false,
            timeout_mins: 180,
            interval_mins: 10,
        })
        .unwrap();

    // Stop one room of camp1, then close the other -> camp1 prunes automatically.
    aster.session.stop_channel_ads(&key_a);
    assert_eq!(aster.session.active_ad_campaign_count(), 2);
    aster.session.close_conversation(&key_b);
    assert_eq!(aster.session.active_ad_campaign_count(), 1);
    assert!(aster.session.active_campaigns.iter().all(|c| c.id != camp1));

    // Stop all for Aster -> room-c stopped, Birch completely unaffected.
    aster.session.stop_all_ads();
    assert_eq!(aster.session.active_ad_campaign_count(), 0);
    assert!(!aster.session.conversation(&key_c).unwrap().ad_runner.active);
    assert!(birch.session.conversation(&key_birch).unwrap().ad_runner.active);

    // Save a preset and verify a fresh session never auto-launches from disk.
    let saved_id = aster
        .session
        .try_save_ad_campaign(SavedAdCampaign {
            name: "Saved Preset".into(),
            channels: vec!["room-a".into()],
            ..Default::default()
        })
        .unwrap();
    let fresh = ChatSession::new(
        "acct".into(),
        "pw".into(),
        "Aster".into(),
        "wss://example.invalid".into(),
        LogStore::new(aster.dir.join("logs")),
        SettingsStore::new(aster.dir.join("settings")),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    assert_eq!(fresh.active_ad_campaign_count(), 0);
    assert!(fresh
        .char_settings
        .ad_campaigns
        .iter()
        .any(|p| p.id == saved_id));
}

/// 22-H: Command-like ad text (including leading whitespace) is rejected in manual
/// and campaign paths without executing any command; separate command action works.
#[test]
fn acceptance_22h_command_like_ads_rejected_and_separate_command_works() {
    let mut h = TestHarness::new("Aster");
    let key = confirm_room(&mut h, "ads-room", "Ads Only", ChannelMode::Ads);

    for bad in ["/me waves", "   /join Frontpage", "\t/clear"] {
        assert!(is_command_like_ad(bad));
        h.session.conversation_mut(&key).unwrap().entered_ad = bad.into();
        let outcome = h.session.post_ad(&key, &h.general);
        assert!(
            matches!(outcome, AdPostOutcome::Blocked(_)),
            "must reject {bad:?}"
        );
        // Draft stays intact and no command ran.
        assert_eq!(h.session.conversation(&key).unwrap().entered_ad, bad);
        assert!(h.drain_sent().is_empty());
    }

    // Campaign launch also rejects command-like ads.
    h.session.char_settings.ads.push(AdEntry {
        id: "cmd-ad".into(),
        disabled: false,
        tags: vec!["bad".into()],
        content: "  /priv Bob hi".into(),
    });
    let err = h
        .session
        .launch_ad_campaign(AdCampaignLaunch {
            name: "Bad".into(),
            preset_id: None,
            use_specific_ads: true,
            selected_tags: vec![],
            selected_ad_ids: vec!["cmd-ad".into()],
            target_channel_ids: vec!["ads-room".into()],
            random_order: false,
            timeout_mins: 60,
            interval_mins: 10,
        })
        .unwrap_err();
    assert!(matches!(err, LaunchCampaignError::InvalidAds(_)));

    // Separate command action executes /priv cleanly in an Ads-only room.
    h.session
        .run_channel_command(&key, "/priv Cedar", &h.general)
        .expect("explicit command should work in ads-only room");
    assert_eq!(h.session.selected_key, "cedar");
}

/// 22-J: Mode change, close+rejoin while throttled, reconnect before ICH, and
/// transport rejection must not dispatch stale ads, advance rotation, or falsely log.
#[test]
fn acceptance_22j_dispatch_validation_rejoin_and_transport_rejection() {
    let mut h = TestHarness::new("Aster");
    add_test_ads(&mut h);
    let key = confirm_room(&mut h, "room1", "Room 1", ChannelMode::Both);

    // 1. Close and rejoin while a manual ad is throttled -> stale membership cancelled.
    h.session.last_post_at = Some(Instant::now());
    h.session.conversation_mut(&key).unwrap().entered_ad = "Queued before leave".into();
    assert_eq!(h.session.post_ad(&key, &h.general), AdPostOutcome::Queued);
    h.session.close_conversation(&key);
    let key = confirm_room(&mut h, "room1", "Room 1", ChannelMode::Both);
    h.session.last_post_at = Some(Instant::now() - Duration::from_secs(5));
    h.session.process_pending_sends(&h.general);
    assert!(h
        .drain_sent()
        .iter()
        .all(|c| !matches!(c, ClientCommand::Lrp { .. })));

    // 2. Reconnect before ICH mode confirmation -> channel_allows_ads_now rejects!
    let t0 = Instant::now();
    h.session
        .launch_ad_campaign_snapshot_at(
            t0,
            "Verified".into(),
            None,
            vec![
                AdSnapshotItem {
                    source_id: Some("ad-fantasy".into()),
                    content: "First body".into(),
                },
                AdSnapshotItem {
                    source_id: Some("ad-scifi".into()),
                    content: "Second body".into(),
                },
            ],
            vec!["room1".into()],
            false,
            60,
            10,
        )
        .unwrap();

    // Simulate reconnect with JCH only (no ICH yet).
    h.session.handle_ws_event(
        WsEvent::StatusChanged(ConnectionStatus::Reconnecting {
            attempt: 1,
            wait_secs: 5,
        }),
        &h.general,
        false,
    );
    h.session.socket = Some(2);
    h.session.status = ConnectionStatus::Connected;
    h.join_channel("room1", "Room 1");
    assert!(h.session.channel_allows_ads_now(&key).is_err());
    let t_due = t0 + Duration::from_secs(40);
    h.session.tick_at(&h.general, false, t_due);
    assert!(h
        .drain_sent()
        .iter()
        .all(|c| !matches!(c, ClientCommand::Lrp { .. })));
    assert_eq!(h.session.conversation(&key).unwrap().ad_runner.index, 0);

    // 3. Confirm ICH, then drop the transport receiver so transport write fails.
    h.session.handle_server_command(
        ServerCommand::Ich {
            users: vec!["Aster".into()],
            channel: "room1".into(),
            mode: ChannelMode::Both,
        },
        &h.general,
        false,
    );
    let (_dead_tx, dead_rx) = mpsc::unbounded_channel::<WsControl>();
    drop(dead_rx);
    h.session.ws_tx = Some(_dead_tx);
    let before_msgs = h.session.conversation(&key).unwrap().ad_messages.len();
    h.session.tick_at(&h.general, false, t_due);
    let conv = h.session.conversation(&key).unwrap();
    // Rotation did NOT advance, no false local ad message, no cooldown started.
    assert_eq!(conv.ad_runner.index, 0);
    assert_eq!(conv.ad_messages.len(), before_msgs);
    assert_eq!(conv.ad_runner.remaining_manual_cooldown_secs_at(t_due), 0);
    assert!(conv.error_text.is_some());
}

#[test]
fn eicon_counter_counts_repeats_case_insensitively() {
    let text = "[eicon]a[/eicon][EICON]a[/EICON][eicon]b[/eicon][eicon]c[/eicon][eicon]d[/eicon][eicon]e[/eicon]";
    assert_eq!(count_eicons_in_text(text), 6);
}
