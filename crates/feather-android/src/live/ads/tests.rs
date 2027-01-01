use super::review::verify_review_snapshot;
use super::*;
use crate::input::Prompt;
use crate::live::{Live, SharedSessions};
use egui::{Context, RawInput, Rect};
use fchat_core::{count_eicons_in_text, AdPostOutcome, ConnectionStatus, Conversation};
use fchat_protocol::{Channel, ChannelMode};
use fchat_storage::{AdEntry, SavedAdCampaign};
use std::time::Instant;

fn setup_room(live: &mut Live, channel: &str, title: &str, mode: ChannelMode) -> String {
    let mut session = live.session.lock().unwrap();
    let chat = &mut session.chat;
    let _tx = chat.attach_test_transport(1);
    let mut conv = Conversation::channel(channel, title, mode);
    conv.membership_id = 1;
    conv.confirmed_socket = Some(1);
    conv.mode_confirmed_socket = Some(1);
    conv.authoritative_mode = Some(mode);
    let key = conv.key.clone();
    chat.channels
        .insert(channel.to_lowercase(), Channel::new(channel, title));
    chat.channel_convs.push(conv);
    chat.select_conversation(&key);
    key
}

/// 22-A: Alternate Chat, Ads, and Both; independent drafts & editor identities; survive reload.
#[test]
fn acceptance_22a_independent_chat_and_ad_drafts_and_feed_modes() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Aster".into());
    let key = setup_room(&mut live, "mixed", "Mixed Room", ChannelMode::Both);

    // Chat and Ad prompts have distinct target identities for the same conversation.
    let chat_prompt = Prompt::Message {
        key: key.clone(),
        is_ad: false,
        draft: String::new(),
    };
    let ad_prompt = Prompt::Message {
        key: key.clone(),
        is_ad: true,
        draft: String::new(),
    };
    assert!(!chat_prompt.same_target(&ad_prompt));

    // Edit both drafts independently without crossing buffers.
    live.finish(chat_prompt.clone(), "DHello chat");
    live.finish(ad_prompt.clone(), "DLooking for RP");
    {
        let mut session = live.session.lock().unwrap();
        let conv = session.chat.conversation(&key).unwrap();
        assert_eq!(conv.entered_chat, "Hello chat");
        assert_eq!(conv.entered_ad, "Looking for RP");
        // Switching feed filter never mutates is_sending_ads or drafts.
        session.chat.conversation_mut(&key).unwrap().view_mode = ChannelMode::Ads;
        assert!(!session.chat.conversation(&key).unwrap().is_sending_ads);
        session.chat.flush_drafts();
    }

    // Reopen in a fresh session and verify both drafts reload with their original mode.
    let mut reopened = Live::new(dir.path(), "acct".into(), String::new(), "Aster".into());
    let _ = setup_room(&mut reopened, "mixed", "Mixed Room", ChannelMode::Both);
    reopened.session.lock().unwrap().chat.reload_drafts();
    let session = reopened.session.lock().unwrap();
    let conv = session.chat.conversation(&key).unwrap();
    assert_eq!(conv.entered_chat, "Hello chat");
    assert_eq!(conv.entered_ad, "Looking for RP");
}

/// 22-B: Switch modes with picker open (no crossed buffers), emoji at byte boundary,
/// and 6-eicon warning still permits posting a valid ad.
#[test]
fn acceptance_22b_picker_mode_switch_emoji_boundary_and_six_eicons() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Aster".into());
    let key = setup_room(&mut live, "mixed", "Mixed Room", ChannelMode::Both);

    // Open picker from chat mode, then switch conversation to ad mode before picker renders.
    live.screen = crate::live::Screen::Feed;
    live.finish(
        Prompt::Message {
            key: key.clone(),
            is_ad: false,
            draft: "hi".into(),
        },
        "E0:0\nhi",
    );
    assert!(live.picker.is_some());
    live.session
        .lock()
        .unwrap()
        .chat
        .conversation_mut(&key)
        .unwrap()
        .is_sending_ads = true;

    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(412.0, 915.0))),
            ..Default::default()
        },
        |ctx| {
            let _ = live.show(ctx);
        },
    );
    // Picker dismissed safely without touching entered_ad.
    assert!(live.picker.is_none());
    assert!(live
        .session
        .lock()
        .unwrap()
        .chat
        .conversation(&key)
        .unwrap()
        .entered_ad
        .is_empty());

    // Emoji at exact UTF-8 byte boundary (4 bytes per emoji).
    let mut session = live.session.lock().unwrap();
    let _transport = session.chat.attach_test_transport(1);
    session.chat.vars.lfrp_max = 12;
    let exact = "😀😀😀"; // 12 UTF-8 bytes
    let over = "😀😀😀a"; // 13 UTF-8 bytes
    assert!(session.chat.validate_ad_body(exact).is_ok());
    assert!(session.chat.validate_ad_body(over).is_err());

    // Six eicons triggers warning (> 5) but still permits posting when within byte limit.
    session.chat.vars.lfrp_max = 50000;
    let six_eicons = "[eicon]a[/eicon][eicon]a[/eicon][eicon]b[/eicon][eicon]c[/eicon][eicon]d[/eicon][eicon]e[/eicon]";
    assert_eq!(count_eicons_in_text(six_eicons), 6);
    session.chat.conversation_mut(&key).unwrap().entered_ad = six_eicons.into();
    let settings = session.settings.clone();
    assert_eq!(session.chat.post_ad(&key, &settings), AdPostOutcome::Sent);
}

/// 22-I: Replace body under same ID during review, add tag match, then delete one of two
/// identical bodies -> fresh review required, warnings identify only the relevant source ID.
#[test]
fn acceptance_22i_frozen_review_invalidation_and_source_id_warnings() {
    let dir = tempfile::tempdir().unwrap();
    let mut shared = SharedSessions::default();
    let mut live = shared.create(dir.path(), "acct".into(), String::new(), "Aster".into());
    let _key = setup_room(&mut live, "room1", "Room 1", ChannelMode::Both);

    let mut session = live.session.lock().unwrap();
    let _transport = session.chat.attach_test_transport(1);
    session.chat.char_settings.ads = vec![
        AdEntry {
            id: "id-1".into(),
            disabled: false,
            tags: vec!["rp".into()],
            content: "Same body".into(),
        },
        AdEntry {
            id: "id-2".into(),
            disabled: false,
            tags: vec!["other".into()],
            content: "Same body".into(),
        },
    ];

    let items = session
        .chat
        .resolve_campaign_items(false, &["rp".into()], &[]);
    assert_eq!(items.len(), 1);
    let review = ReviewSnapshot {
        name: "Checked".into(),
        preset_id: None,
        use_specific_ads: false,
        selected_tags: vec!["rp".into()],
        selected_ad_ids: vec![],
        items: items.clone(),
        channel_ids: vec!["room1".into()],
        random_order: false,
        timeout_mins: 60,
        interval_mins: 10,
        diff_warning: None,
        launching: false,
    };
    assert!(verify_review_snapshot(&session.chat, &review).is_none());

    // 1. Replace body under the same ID during review -> fresh review required.
    session.chat.char_settings.ads[0].content = "Modified body".into();
    assert!(verify_review_snapshot(&session.chat, &review).is_some());
    session.chat.char_settings.ads[0].content = "Same body".into();
    assert!(verify_review_snapshot(&session.chat, &review).is_none());

    // 2. Add a tag match during review -> fresh review required.
    session.chat.char_settings.ads[1].tags.push("rp".into());
    assert!(verify_review_snapshot(&session.chat, &review).is_some());
    session.chat.char_settings.ads[1].tags.pop();

    // 3. Launch from verified snapshot (only id-1). Deleting id-2 (identical body)
    // must NOT warn about the running campaign; only id-1 warns.
    session
        .chat
        .launch_ad_campaign_snapshot_at(
            Instant::now(),
            review.name,
            None,
            review.items,
            review.channel_ids,
            false,
            60,
            10,
        )
        .unwrap();
    assert_eq!(session.chat.campaigns_referencing_ad_id("id-1").len(), 1);
    assert!(session.chat.campaigns_referencing_ad_id("id-2").is_empty());
}

#[test]
fn ad_center_renders_library_launcher_and_running_on_phone_and_tablet() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Aster".into());
    let _key = setup_room(&mut live, "room1", "Room 1", ChannelMode::Both);
    {
        let mut session = live.session.lock().unwrap();
        session.chat.status = ConnectionStatus::Connected;
        session.chat.char_settings.ads.push(AdEntry {
            id: "ad-1".into(),
            disabled: false,
            tags: vec!["fantasy".into()],
            content: "[b]Seeking fantasy RP[/b]".into(),
        });
        session.chat.char_settings.ad_campaigns.push(SavedAdCampaign {
            id: "preset-1".into(),
            name: "Evening".into(),
            tags: vec!["fantasy".into()],
            channels: vec!["room1".into()],
            ..Default::default()
        });
    }
    live.screen = crate::live::Screen::Ads;
    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    for size in [egui::vec2(360.0, 640.0), egui::vec2(900.0, 700.0)] {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
        for tab in [AdsTab::Library, AdsTab::Launcher, AdsTab::Running] {
            live.ads.tab = tab;
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    let _ = live.show(ctx);
                },
            );
            // Verify no button or card paints past the right edge of the phone viewport.
            for clipped in &out.shapes {
                if let egui::Shape::Rect(r) = &clipped.shape {
                    assert!(
                        r.rect.right() <= screen.right() + 1.0,
                        "shape rect {:?} overflowed screen width {}",
                        r.rect,
                        screen.right()
                    );
                }
            }
        }
    }

    // Verify Ad Editor tabs (Body / Tags / Preview) and Save/Cancel fit inside 360dp phone width.
    live.ads.tab = AdsTab::Library;
    live.ads.editor = Some(AdEditor::new_blank());
    let phone = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 640.0));
    let out = ctx.run(
        RawInput {
            screen_rect: Some(phone),
            ..Default::default()
        },
        |ctx| {
            let _ = live.show(ctx);
        },
    );
    for clipped in &out.shapes {
        if let egui::Shape::Rect(r) = &clipped.shape {
            assert!(
                r.rect.right() <= phone.right() + 1.0,
                "editor rect {:?} overflowed phone width {}",
                r.rect,
                phone.right()
            );
        }
    }
    // Back closes a clean new ad editor immediately, and a second Back leaves Ads screen.
    assert!(live.back(&ctx));
    assert!(live.ads.editor.is_none());
    assert!(live.back(&ctx));
    assert!(live.screen == crate::live::Screen::Chats);

    // Verify mixed-channel composer bar does not overflow or overlap the native input rect.
    live.screen = crate::live::Screen::Feed;
    let mut field_rect = None;
    let out = ctx.run(
        RawInput {
            screen_rect: Some(phone),
            ..Default::default()
        },
        |ctx| {
            field_rect = live.show(ctx).map(|f| f.rect);
        },
    );
    let editor_rect = field_rect.expect("channel composer field should be mounted");
    assert!(editor_rect.bottom() <= phone.bottom() + 1.0);
    assert!(editor_rect.right() <= phone.right() + 1.0);
    for clipped in &out.shapes {
        if let egui::Shape::Rect(r) = &clipped.shape {
            assert!(
                r.rect.right() <= phone.right() + 1.0,
                "feed rect {:?} overflowed phone width {}",
                r.rect,
                phone.right()
            );
        }
    }
}
