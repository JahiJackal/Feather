use super::*;
use fchat_core::{ChatMessage, Conversation};
use fchat_protocol::ChannelMode;
use fchat_storage::LogMessageType;

fn fixture(root: &Path) -> Live {
    Live::new(root, "account".into(), "".into(), "Alice".into())
}

fn input(key: &str) -> Prompt {
    Prompt::Message {
        key: key.into(),
        draft: String::new(),
    }
}

#[test]
fn late_send_only_updates_original_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    live.finish(Prompt::Private, "SBob");
    live.finish(Prompt::Private, "SCarol");
    live.session.lock().unwrap().chat.status = ConnectionStatus::Connected;
    live.finish(input("bob"), "Smessage for Bob");
    {
        let state = live.session.lock().unwrap();
        assert_eq!(state.chat.selected_key, "carol");
        assert_eq!(
            state.chat.conversation("bob").unwrap().entered_chat,
            "message for Bob"
        );
        assert!(state.chat.active_conversation().entered_chat.is_empty());
        assert!(state.settings.log_messages && state.settings.log_channels);
    }
    drop(live);
    let mut reopened = fixture(dir.path());
    reopened.finish(Prompt::Private, "SBob");
    assert_eq!(
        reopened
            .session
            .lock()
            .unwrap()
            .chat
            .active_conversation()
            .entered_chat,
        "message for Bob"
    );
}

#[test]
fn disconnected_send_retained_and_closed_target_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    live.finish(Prompt::Private, "SBob");
    live.finish(input("bob"), "Sunsent");
    let state = live.session.clone();
    let mut session = state.lock().unwrap();
    assert_eq!(session.chat.active_conversation().entered_chat, "unsent");
    session.chat.close_conversation("bob");
    drop(session);
    live.finish(input("bob"), "Snot a console message");
    assert!(state.lock().unwrap().chat.console.entered_chat.is_empty());
}

#[test]
fn join_waits_for_matching_channel_and_renders_the_real_ring() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let state = live.session.clone();
    {
        let mut s = state.lock().unwrap();
        s.chat.status = ConnectionStatus::Connected;
        live.join(&mut s.chat, "Test".into());
        assert_eq!(s.chat.selected_key, CONSOLE_KEY);
        let mut room = Conversation::channel("Test", "Test", ChannelMode::Both);
        room.push_message(ChatMessage::new(
            20,
            LogMessageType::Message,
            "Bob",
            "[b]Hello[/b]",
            false,
        ));
        s.chat.channel_convs.push(room);
    }
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    for size in [egui::vec2(360.0, 780.0), egui::vec2(900.0, 1200.0)] {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let output = ctx.run(raw, |ctx| {
            live.show(ctx);
        });
        assert_eq!(state.lock().unwrap().chat.selected_key, "#test");
        assert!(live.cache.contains_key(&20));
        for text in ["Hello", "Write a message…"] {
            assert!(
                output.shapes.iter().any(|shape| match &shape.shape {
                    egui::Shape::Text(t) =>
                        t.galley.text() == text
                            && shape.clip_rect.contains(t.pos)
                            && t.pos.y < size.y - 16.0,
                    _ => false,
                }),
                "missing {text} at {size:?}"
            );
        }
    }
}

#[test]
fn channel_search_keeps_room_ids_and_filters_official_names_on_both_layouts() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    {
        let mut state = live.session.lock().unwrap();
        state.chat.status = ConnectionStatus::Connected;
        state
            .chat
            .official_channels
            .push(fchat_protocol::PublicChannelInfo {
                name: "Test plaza".into(),
                characters: 12,
                mode: ChannelMode::Both,
            });
        state.chat.open_rooms.push(fchat_protocol::OpenRoomInfo {
            id: "adh-100".into(),
            title: "Test rooftop".into(),
            characters: 9,
        });
    }
    live.finish(Prompt::Filter(String::new()), "StEsT");
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    for width in [360.0, 900.0] {
        for (screen, want) in [
            (Screen::Channels, "Test plaza"),
            (Screen::Rooms, "Test rooftop"),
        ] {
            live.screen = screen;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 720.0),
                )),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                live.show(ctx);
            });
            assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(t) if t.galley.text().contains(want) && shape.clip_rect.contains(t.pos))));
        }
    }
    live.finish(Prompt::Filter("test".into()), "S");
    assert!(live.query.is_empty());
}

#[test]
fn live_input_uses_the_core_command_parser_and_enables_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(
        dir.path(),
        "account".into(),
        String::new(),
        "Alice".into(),
    );
    live.finish(Prompt::Private, "SBob");
    live.session.lock().unwrap().chat.status = ConnectionStatus::Connected;
    live.finish(input("bob"), "S/close");
    let state = live.session.lock().unwrap();
    assert!(state.settings.log_messages && state.settings.log_channels);
    assert!(state.chat.conversation("bob").is_none());
    assert_eq!(state.chat.selected_key, CONSOLE_KEY);
}

fn frame(
    live: &mut Live,
    ctx: &egui::Context,
    rect: egui::Rect,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(rect),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        live.show(ctx);
    })
}

fn tap(live: &mut Live, ctx: &egui::Context, rect: egui::Rect, text: &str) {
    let output = frame(live, ctx, rect, vec![]);
    let pos = output
        .shapes
        .iter()
        .rev()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                let center = t.pos + t.galley.size() * 0.5;
                assert!(
                    shape.clip_rect.contains(center) && rect.contains(center),
                    "{text} at {center:?}"
                );
                Some(center)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("could not find {text}"));
    for pressed in [true, false] {
        frame(
            live,
            ctx,
            rect,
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
}

#[test]
fn phone_navigation_opens_a_friend_and_returns_to_the_filtered_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_max(egui::pos2(0.0, 52.0), egui::pos2(360.0, 730.0));
    live.session
        .lock()
        .unwrap()
        .chat
        .friend_list
        .push("Bob".into());
    live.finish(Prompt::Filter(String::new()), "SPlaza");
    tap(&mut live, &ctx, rect, "Channels");
    assert!(live.screen == Screen::Channels);
    frame(&mut live, &ctx, rect, vec![]);
    let back_pos = egui::pos2(rect.left() + 36.0, rect.top() + 35.0);
    for pressed in [true, false] {
        frame(
            &mut live,
            &ctx,
            rect,
            vec![
                egui::Event::PointerMoved(back_pos),
                egui::Event::PointerButton {
                    pos: back_pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert!(live.screen == Screen::Chats);
    tap(&mut live, &ctx, rect, "Friends");
    assert!(live.screen == Screen::Friends);
    live.finish(Prompt::People(String::new()), "SBO");
    tap(&mut live, &ctx, rect, "Bob");
    assert!(live.screen == Screen::Feed);
    assert_eq!(live.session.lock().unwrap().chat.selected_key, "bob");
    frame(&mut live, &ctx, rect, vec![]);
    // Tap the top-left back arrow button in the single top bar.
    let back_pos = egui::pos2(rect.left() + 36.0, rect.top() + 36.0);
    for pressed in [true, false] {
        frame(
            &mut live,
            &ctx,
            rect,
            vec![
                egui::Event::PointerMoved(back_pos),
                egui::Event::PointerButton {
                    pos: back_pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert!(live.screen == Screen::Friends);
    assert_eq!(live.people_query, "bo");
    assert_eq!(live.query, "plaza");
}

#[test]
fn long_lists_never_paint_over_system_bars_or_navigation() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    {
        let mut session = live.session.lock().unwrap();
        let chat = &mut session.chat;
        chat.friend_list = (0..200).map(|i| format!("Friend {i}")).collect();
        chat.official_channels = (0..200)
            .map(|i| fchat_protocol::PublicChannelInfo {
                name: format!("Room {i}"),
                characters: 100,
                mode: ChannelMode::Both,
            })
            .collect();
        for i in 0..50 {
            chat.ensure_private_conversation(&format!("Person {i}"));
        }
    }
    for size in [
        egui::vec2(360.0, 780.0),
        egui::vec2(780.0, 360.0),
        egui::vec2(1000.0, 1300.0),
    ] {
        let rect = egui::Rect::from_min_max(
            egui::pos2(28.0, 46.0),
            egui::Pos2::ZERO + size - egui::vec2(12.0, 35.0),
        );
        for (page, prefix) in [
            (Screen::Chats, "Person "),
            (Screen::Channels, "Room "),
            (Screen::Friends, "Friend "),
        ] {
            live.screen = page;
            let output = frame(&mut live, &ctx, rect, vec![]);
            let mut count = 0;
            for shape in output.shapes {
                if let egui::Shape::Text(t) = shape.shape {
                    let visible = t
                        .galley
                        .rect
                        .translate(t.pos.to_vec2())
                        .intersect(shape.clip_rect);
                    if visible.is_positive() {
                        assert!(
                            rect.contains_rect(visible),
                            "{} escaped at {visible:?}",
                            t.galley.text()
                        );
                        if t.galley.text().starts_with(prefix) {
                            if matches!(page, Screen::Chats | Screen::Friends) {
                                assert!(visible.bottom() < rect.bottom() - 60.0);
                            }
                            count += 1;
                        }
                    }
                }
            }
            assert!(count > 0, "no {prefix} at {size:?}");
        }
    }
}

#[test]
fn full_feed_clips_history_between_the_header_and_editor() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    live.finish(Prompt::Private, "SBob");
    {
        let mut state = live.session.lock().unwrap();
        state.chat.status = ConnectionStatus::Connected;
        for id in 1..=100 {
            state
                .chat
                .active_conversation_mut()
                .push_message(ChatMessage::new(
                    id,
                    LogMessageType::Message,
                    "Bob",
                    format!("History line {id}"),
                    false,
                ));
        }
    }
    for size in [
        egui::vec2(360.0, 780.0),
        egui::vec2(780.0, 360.0),
        egui::vec2(900.0, 1250.0),
    ] {
        let rect = crate::insets::safe_rect(
            egui::Rect::from_min_size(egui::Pos2::ZERO, size),
            (135 << 32) | 96,
            3.0,
        );
        for _ in 0..3 {
            frame(&mut live, &ctx, rect, vec![]);
        }
        let output = frame(&mut live, &ctx, rect, vec![]);
        let mut last = false;
        let mut editor = false;
        for shape in output.shapes {
            if let egui::Shape::Text(t) = shape.shape {
                let r = t.galley.rect.translate(t.pos.to_vec2());
                let visible = r.intersect(shape.clip_rect);
                if visible.is_positive() {
                    assert!(rect.contains_rect(visible));
                    if t.galley.text().starts_with("History line") {
                        assert!(
                            visible.top() > rect.top() + 50.0
                                && visible.bottom() < rect.bottom() - 48.0,
                            "{visible:?} at {size:?}"
                        );
                        last |= t.galley.text() == "History line 100";
                    }
                    if t.galley.text() == "Write a message…" {
                        editor = visible.contains_rect(r);
                    }
                }
            }
        }
        assert!(last && editor, "missing last line or editor at {size:?}");
    }
}

#[test]
fn each_screen_mounts_its_own_input_without_a_second_tap() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_max(egui::pos2(0., 30.), egui::pos2(360., 432.));
    let field = |live: &mut Live| {
        let mut field = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                field = live.show(ctx);
            },
        );
        let f = field.unwrap();
        assert!(rect.contains_rect(f.rect));
        f.prompt
    };
    tap(&mut live, &ctx, rect, "New PM");
    assert!(matches!(field(&mut live), Prompt::Private));
    tap(&mut live, &ctx, rect, "Friends");
    assert!(matches!(field(&mut live), Prompt::People(_)));
    tap(&mut live, &ctx, rect, "Chats");
    tap(&mut live, &ctx, rect, "Channels");
    assert!(matches!(field(&mut live), Prompt::Filter(_)));
    live.finish(Prompt::Private, "SBob");
    live.session.lock().unwrap().chat.status = ConnectionStatus::Connected;
    let msg = field(&mut live);
    live.finish(msg, "D🐦 [eicon]wave[/eicon]");
    assert_eq!(field(&mut live).fields().2, "🐦 [eicon]wave[/eicon]");
}

#[test]
fn suggestions_fit_between_the_feed_and_native_field() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    live.finish(Prompt::Private, "SBob");
    live.session.lock().unwrap().chat.status = ConnectionStatus::Connected;
    live.finish(input("bob"), "D[eicon][/eicon]");
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("android-caret"), 7_i32));
    let rect = egui::Rect::from_min_max(egui::pos2(0., 30.), egui::pos2(360., 432.));
    let mut editor = egui::Rect::ZERO;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ctx| {
            editor = live.show(ctx).unwrap().rect;
        },
    );
    let mut hits = 0;
    for shape in output.shapes {
        if let egui::Shape::Text(t) = shape.shape {
            if t.galley.text() == "wave" {
                hits += 1;
                let bounds = t.galley.rect.translate(t.pos.to_vec2());
                assert!(
                    bounds.bottom() <= editor.top() && shape.clip_rect.contains_rect(bounds),
                    "{bounds:?} overlaps {editor:?}"
                );
            }
        }
    }
    assert!(hits > 0);
}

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
    let mut live = fixture(dir.path());
    let cancelled = Arc::new(Mutex::new(Vec::<String>::new()));
    let c = cancelled.clone();
    live.bg.cancel = Arc::new(move |key| c.lock().unwrap().push(key.to_owned()));
    live.finish(Prompt::Private, "SBob");
    assert_eq!(cancelled.lock().unwrap().as_slice(), ["bob"]);
    live.screen = Screen::Chats;
    assert!(live.open_conversation("bob"));
    assert!(live.screen == Screen::Feed);
    assert!(!live.open_conversation("missing"));
    assert_eq!(cancelled.lock().unwrap().as_slice(), ["bob", "bob"]);
}
