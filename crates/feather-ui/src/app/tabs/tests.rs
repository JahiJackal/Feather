use super::{AppTab, TabMode};
use crate::app::chat_view::render_chat_view;
use crate::bbcode::editor::eicon;
use crate::media::ImageCache;
use crate::modals::{ActiveModal, ModalStates};
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use crate::uploader;
use egui::Vec2;
use fchat_core::{ChatSession, GlobalAdCoordinator};
use fchat_storage::{GeneralSettings, LogStore, SettingsStore};
use std::collections::HashMap;
use uuid::Uuid;

use fchat_core::{Conversation, SharedServerState};

#[test]
fn character_tab_limit_supports_five_simultaneous_characters() {
    assert!(crate::app::MAX_TABS >= 5);
}

fn tab(id: usize, name: &str) -> AppTab {
    let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
    let mut sess = ChatSession::new(
        String::new(),
        String::new(),
        name.into(),
        String::new(),
        LogStore::new(&dir),
        SettingsStore::new(&dir),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    let conv = Conversation::private("Same partner");
    sess.selected_key = conv.key.clone();
    sess.private_convs.push(conv);
    AppTab {
        id,
        mode: TabMode::Connected(Box::new(sess)),
        ui: Default::default(),
        parked: None,
    }
}

#[test]
fn switching_and_reordering_restore_the_right_dialogs_and_chat_controls() {
    let mut tabs = vec![tab(11, "Alice"), tab(22, "Bob")];
    let mut active = 0;
    let mut modals = ModalStates::default();
    modals.tab_id = 11;
    modals.active = ActiveModal::StatusSwitcher;
    modals.status_msg_draft = "Alice's draft".into();
    modals.backup_in_progress = true;
    tabs[0].ui.find_query = "first".into();
    tabs[0].ui.member_filter = "friends".into();
    tabs[0].ui.expanded_ads.insert(7);
    tabs[0].ui.revealed_spoilers.insert("spoiler".into());
    tabs[0].ui.collapsed_embeds.insert("url".into());
    AppTab::activate(&mut tabs, &mut active, 1, &mut modals);
    assert_eq!(modals.active, ActiveModal::None);
    assert!(modals.status_msg_draft.is_empty());
    assert!(modals.backup_in_progress);
    assert!(tabs[active].ui.find_query.is_empty());
    assert!(tabs[active].ui.member_filter.is_empty());
    assert!(!tabs[active].ui.expanded_ads.contains(&7));
    assert!(tabs[active].ui.revealed_spoilers.is_empty());
    assert!(tabs[active].ui.collapsed_embeds.is_empty());
    modals.status_msg_draft = "Bob's draft".into();
    crate::chat::tab_drag::reorder_tabs(&mut tabs, &mut active, 1, 0, false);
    assert_eq!(tabs[active].id, 22);
    AppTab::dialogs_for(&mut tabs, &mut modals, 11)
        .unwrap()
        .profile_guestbook
        .error = Some("Alice only".into());
    assert!(modals.profile_guestbook.error.is_none());
    AppTab::activate(&mut tabs, &mut active, 1, &mut modals);
    assert_eq!(modals.tab_id, 11);
    assert_eq!(modals.status_msg_draft, "Alice's draft");
    assert_eq!(
        modals.profile_guestbook.error.as_deref(),
        Some("Alice only")
    );
    assert_eq!(tabs[active].ui.find_query, "first");
    assert!(AppTab::dialogs_for(&mut tabs, &mut modals, 33).is_none());
}

#[test]
fn identical_conversation_keys_have_independent_cursor_history() {
    let ctx = egui::Context::default();
    let mut modals = ModalStates::default();
    modals.tab_id = 11;
    let alice = eicon::chat_id(&modals, "same");
    let status = modals.widget_id(eicon::STATUS_INPUT_ID);
    egui::TextEdit::store_state(&ctx, alice, Default::default());
    modals.tab_id = 22;
    assert_ne!(status, modals.widget_id(eicon::STATUS_INPUT_ID));
    assert!(egui::TextEdit::load_state(&ctx, eicon::chat_id(&modals, "same")).is_none());
    assert!(egui::TextEdit::load_state(&ctx, alice).is_some());
}

#[test]
fn upload_only_updates_original_tab_even_with_same_partner() {
    let mut tabs = vec![tab(11, "Alice"), tab(22, "Bob")];
    let draft = |tab: &AppTab| {
        let TabMode::Connected(sess) = &tab.mode else {
            unreachable!()
        };
        sess.active_conversation().entered_text().to_string()
    };
    let done = uploader::CompletedUpload {
        target_conv_key: Conversation::private("Same partner").key,
        url: "image".into(),
        wrap_in_url_tag: true,
        is_video: false,
    };
    tabs.swap(0, 1);
    tabs.iter_mut()
        .find(|tab| tab.id == 11)
        .unwrap()
        .insert_upload(done.clone());
    assert_eq!(draft(&tabs[1]), "[url=image]Image[/url]");
    tabs[1].insert_upload(uploader::CompletedUpload {
        is_video: true,
        url: "clip".into(),
        ..done.clone()
    });
    assert_eq!(
        draft(&tabs[1]),
        "[url=image]Image[/url] [url=clip]Video[/url]"
    );
    assert_eq!(draft(&tabs[0]), "");
    let TabMode::Connected(sess) = &mut tabs[1].mode else {
        unreachable!()
    };
    sess.private_convs.clear();
    tabs[1].insert_upload(done);
    assert_eq!(draft(&tabs[0]), "");
}

#[test]
fn ordinary_chat_repaints_do_not_schedule_preferences_checks() {
    let mut tab = tab(11, "Alice");
    let TabMode::Connected(sess) = &mut tab.mode else {
        unreachable!()
    };
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
    let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir);
    let mut prefs = Preferences::new(GeneralSettings {
        show_avatars: false,
        ..Default::default()
    });
    let palette = ThemePalette::for_theme(prefs.theme);
    let mut modals = ModalStates::default();
    modals.tab_id = tab.id;
    let mut feed = crate::chat::feed::FeedCache::default();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(1200., 800.),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            render_chat_view(
                ctx,
                sess,
                &mut prefs,
                &palette,
                &mut images,
                &mut tab.ui,
                rt.handle(),
                &mut modals,
                None,
                &Default::default(),
                &HashMap::new(),
                &mut feed,
            );
        });
        assert!(!prefs.needs_check());
    }
}

#[test]
fn file_picker_completion_requires_the_original_tab_and_conversation() {
    let mut tabs = vec![tab(11, "Alice"), tab(22, "Bob")];
    let key = Conversation::private("Same partner").key;
    tabs.swap(0, 1);
    assert_eq!(AppTab::upload_target(&mut tabs, 11, &key).unwrap().id, 11);
    assert!(AppTab::upload_target(&mut tabs, 11, "missing").is_none());
    tabs.pop();
    assert!(AppTab::upload_target(&mut tabs, 11, &key).is_none());
    assert_eq!(AppTab::upload_target(&mut tabs, 22, &key).unwrap().id, 22);
}

#[test]
fn dm_header_avatar_load_causes_zero_chat_feed_shift() {
    let mut tab = tab(11, "Alice");
    let TabMode::Connected(sess) = &mut tab.mode else {
        unreachable!()
    };
    let partner = sess.active_conversation().partner.clone().unwrap();
    for i in 1..=20 {
        sess.active_conversation_mut()
            .push_message(fchat_core::ChatMessage::new(
                i,
                fchat_storage::LogMessageType::Message,
                &partner,
                format!("Message {i} hello there"),
                false,
            ));
    }
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
    let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir);
    let mut prefs = Preferences::new(GeneralSettings {
        show_avatars: true,
        ..Default::default()
    });
    let palette = ThemePalette::for_theme(prefs.theme);
    let mut modals = ModalStates::default();
    modals.tab_id = tab.id;
    let mut feed = crate::chat::feed::FeedCache::default();
    let memos = HashMap::new();

    let mut run = |time: f64, images: &mut ImageCache| -> Vec<(String, i32)> {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1100., 700.),
                )),
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                images.poll(ctx);
                render_chat_view(
                    ctx,
                    sess,
                    &mut prefs,
                    &palette,
                    images,
                    &mut tab.ui,
                    rt.handle(),
                    &mut modals,
                    None,
                    &Default::default(),
                    &memos,
                    &mut feed,
                );
            },
        );
        let mut visible = Vec::new();
        for clipped in &out.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                let txt = t.galley.text();
                if txt.starts_with("Message ")
                    && clipped
                        .clip_rect
                        .intersects(egui::Rect::from_min_size(t.pos, t.galley.size()))
                {
                    visible.push((
                        txt.split_whitespace().nth(1).unwrap_or("?").to_string(),
                        t.pos.y.round() as i32,
                    ));
                }
            }
        }
        visible
    };

    // Frame 0: partner avatar not yet loaded (placeholder reserves 44x44).
    let before_avatar = run(0.0, &mut images);
    assert!(!before_avatar.is_empty());
    // Frame 1: partner avatar finishes loading from disk.
    let avatar_url = fchat_protocol::avatar_url(&partner);
    images.insert_test_texture(&ctx, &avatar_url, [100, 100]);
    let after_avatar = run(0.016, &mut images);
    assert_eq!(
        before_avatar, after_avatar,
        "DM header partner avatar arriving must not shift the chat feed"
    );
}

#[test]
fn right_sidebar_auto_switches_to_members_in_channels_and_friends_in_dm_or_console() {
    let mut tab = tab(11, "Alice");
    let TabMode::Connected(sess) = &mut tab.mode else {
        unreachable!()
    };
    let dm_key = sess.selected_key.clone();
    let chan = Conversation::channel("frontpage", "Frontpage", fchat_protocol::ChannelMode::Both);
    let chan_key = chan.key.clone();
    sess.channel_convs.push(chan);

    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
    let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir);
    let mut prefs = Preferences::new(GeneralSettings {
        show_avatars: false,
        ..Default::default()
    });
    let palette = ThemePalette::for_theme(prefs.theme);
    let mut modals = ModalStates::default();
    modals.tab_id = tab.id;
    let mut feed = crate::chat::feed::FeedCache::default();
    let memos = HashMap::new();

    let mut frame = |sess: &mut ChatSession, chat_ui: &mut super::ChatUi| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1100., 700.),
                )),
                ..Default::default()
            },
            |ctx| {
                render_chat_view(
                    ctx,
                    sess,
                    &mut prefs,
                    &palette,
                    &mut images,
                    chat_ui,
                    rt.handle(),
                    &mut modals,
                    None,
                    &Default::default(),
                    &memos,
                    &mut feed,
                );
            },
        );
    };

    // DM starts on Friends (0), never All Friends (1).
    frame(sess, &mut tab.ui);
    assert_eq!(tab.ui.right_tab, 0);

    // Switching to a Channel auto-selects Members (1).
    sess.select_conversation(&chan_key);
    frame(sess, &mut tab.ui);
    assert_eq!(tab.ui.right_tab, 1);

    // Switching back to DM auto-selects Friends (0) instead of All Friends (1).
    sess.select_conversation(&dm_key);
    frame(sess, &mut tab.ui);
    assert_eq!(tab.ui.right_tab, 0);

    // Manually choosing All Friends (1) inside the DM stays while on that DM.
    tab.ui.right_tab = 1;
    frame(sess, &mut tab.ui);
    assert_eq!(tab.ui.right_tab, 1);

    // Switching to Console auto-selects Friends (0).
    sess.select_conversation(fchat_core::CONSOLE_KEY);
    frame(sess, &mut tab.ui);
    assert_eq!(tab.ui.right_tab, 0);
}

#[test]
fn shaky_button_tracks_the_active_dm_profile_and_wraps_selection() {
    use crate::profile::cache::ProfileCache;
    use egui::text::{CCursor, CCursorRange};

    let mut tab = tab(11, "Alice");
    let TabMode::Connected(sess) = &mut tab.mode else {
        unreachable!()
    };
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let mut prefs = Preferences::new(GeneralSettings::default());
    let palette = ThemePalette::for_theme(prefs.theme);
    let mut modals = ModalStates::default();
    modals.tab_id = tab.id;
    let id = eicon::chat_id(&modals, &sess.selected_key);
    let mut feed = crate::chat::feed::FeedCache::default();
    let mut profiles = ProfileCache::default();
    let profile = |name: &str, fields: &str| fchat_protocol::CharacterProfile {
        name: name.into(),
        description: format!("[i=fpm1://{fields}][/i]"),
        ..Default::default()
    };
    let mut frame = |sess: &mut ChatSession, profiles: &ProfileCache, events| {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1200., 800.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                render_chat_view(
                    ctx,
                    sess,
                    &mut prefs,
                    &palette,
                    &mut images,
                    &mut tab.ui,
                    rt.handle(),
                    &mut modals,
                    None,
                    profiles,
                    &HashMap::new(),
                    &mut feed,
                );
            },
        );
        out.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == "Shaky" => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
    };
    profiles.insert(profile("Alice", "featherfootlen=28cm"));
    assert!(frame(sess, &profiles, vec![]).is_none());
    profiles.insert(profile(
        "SAME PARTNER",
        "namecolor=cyan;featherunknown=yes;featherfootlen=bad",
    ));
    assert!(frame(sess, &profiles, vec![]).is_none());
    profiles.insert(profile("Same partner", "featherskincolor=#123456"));
    *sess.active_conversation_mut().entered_text_mut() = "A猫!".into();
    let pos = frame(sess, &profiles, vec![]).unwrap();
    let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
    state
        .cursor
        .set_char_range(Some(CCursorRange::two(CCursor::new(1), CCursor::new(2))));
    state.store(&ctx, id);
    for pressed in [true, false] {
        frame(
            sess,
            &profiles,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert_eq!(
        sess.active_conversation().entered_text(),
        "A[i=shaky]猫[/i]!"
    );
    let partner = sess.selected_key.clone();
    let other = Conversation::private("Other");
    sess.selected_key = other.key.clone();
    sess.private_convs.push(other);
    assert!(frame(sess, &profiles, vec![]).is_none());
    sess.selected_key = partner;
    assert!(frame(sess, &profiles, vec![]).is_some());
    profiles.insert(profile("Same partner", "timezone=America/New_York"));
    assert!(frame(sess, &profiles, vec![]).is_none());
}
