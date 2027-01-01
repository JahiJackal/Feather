use super::*;
use fchat_core::ChatMessage;
use fchat_protocol::{
    CharacterImage, CharacterProfile, CustomKink, MappingInfotag, MappingKink, MappingList,
    MappingListItem, Status, TypingStatus,
};
use fchat_storage::LogMessageType;

fn fixture(root: &Path) -> Live {
    Live::new(root, "account".into(), String::new(), "Alice".into())
}

fn render(
    live: &mut Live,
    ctx: &egui::Context,
    rect: egui::Rect,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(rect),
            events,
            ..Default::default()
        },
        |ctx| {
            live.show(ctx);
        },
    )
}

fn tap_text(live: &mut Live, ctx: &egui::Context, rect: egui::Rect, text: &str) {
    let output = render(live, ctx, rect, vec![]);
    let pos = output
        .shapes
        .iter()
        .rev()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("could not find '{text}'"));
    for pressed in [true, false] {
        render(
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
fn status_editor_updates_status_pins_and_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));

    tap_text(&mut live, &ctx, rect, "Status");
    assert!(live.screen == Screen::Status);

    tap_text(&mut live, &ctx, rect, "Looking");
    live.finish(Prompt::StatusMessage(String::new()), "D[b]Open for RP[/b]");
    tap_text(&mut live, &ctx, rect, "Pin");
    tap_text(&mut live, &ctx, rect, "Update status");

    assert!(live.screen == Screen::Chats);
    let guard = live.session.lock().unwrap();
    assert_eq!(guard.chat.own_status, Status::Looking);
    assert_eq!(guard.chat.own_status_msg, "[b]Open for RP[/b]");
    assert_eq!(guard.chat.char_settings.status_pins, ["[b]Open for RP[/b]"]);
    assert_eq!(
        guard.chat.char_settings.status_history,
        ["[b]Open for RP[/b]"]
    );
}

#[test]
fn chat_links_typing_indicators_and_copy_actions_work() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let opened_urls = Arc::new(Mutex::new(Vec::<String>::new()));
    let copied = Arc::new(Mutex::new(Vec::<String>::new()));
    let u = opened_urls.clone();
    let c = copied.clone();
    live.bg.open_url = Arc::new(move |s| u.lock().unwrap().push(s.to_owned()));
    live.bg.copy_text = Arc::new(move |s| c.lock().unwrap().push(s.to_owned()));

    live.finish(Prompt::Private, "SBob");
    {
        let mut guard = live.session.lock().unwrap();
        guard.chat.status = ConnectionStatus::Connected;
        let conv = guard.chat.active_conversation_mut();
        conv.typing_status = TypingStatus::Typing;
        conv.push_message(ChatMessage::new(
            10,
            LogMessageType::Message,
            "Bob",
            "Visit [url=https://example.org]Example[/url] and [user]Carol[/user]",
            false,
        ));
    }

    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));
    let output = render(&mut live, &ctx, rect, vec![]);
    assert!(output.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Bob is typing…"
    )));

    // Open message actions and copy plain text
    tap_text(&mut live, &ctx, rect, "···");
    tap_text(&mut live, &ctx, rect, "Copy text");
    assert_eq!(
        copied.lock().unwrap().as_slice(),
        ["Visit Example and Carol"]
    );

    // Outgoing draft triggers PM typing state
    live.finish(
        Prompt::Message {
            key: "bob".into(),
            is_ad: false,
            draft: String::new(),
        },
        "DHello",
    );
    assert_eq!(
        live.session
            .lock()
            .unwrap()
            .chat
            .active_conversation()
            .own_typing_status,
        TypingStatus::Typing
    );

    // Clicking a URL link invokes open_url
    let output = render(&mut live, &ctx, rect, vec![]);
    let url_pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text().contains("Example") => {
                let row = &t.galley.rows[0];
                let glyph = row
                    .glyphs
                    .iter()
                    .find(|g| g.chr == 'E')
                    .expect("Example glyph");
                Some(t.pos + egui::vec2(glyph.pos.x + 2.0, row.rect.center().y))
            }
            _ => None,
        })
        .expect("missing Example link");
    for pressed in [true, false] {
        render(
            &mut live,
            &ctx,
            rect,
            vec![
                egui::Event::PointerMoved(url_pos),
                egui::Event::PointerButton {
                    pos: url_pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert_eq!(
        opened_urls.lock().unwrap().as_slice(),
        ["https://example.org"]
    );
}

fn click_pos(live: &mut Live, ctx: &egui::Context, rect: egui::Rect, pos: egui::Pos2) {
    render(live, ctx, rect, vec![]);
    for pressed in [true, false] {
        render(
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
fn profile_viewer_renders_tabs_and_navigates_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = fixture(dir.path());
    let opened_urls = Arc::new(Mutex::new(Vec::<String>::new()));
    let u = opened_urls.clone();
    live.bg.open_url = Arc::new(move |s| u.lock().unwrap().push(s.to_owned()));
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));

    let mut mappings = MappingList::default();
    mappings.infotag_groups.insert(1, "General".into());
    mappings.infotags.insert(
        10,
        MappingInfotag {
            id: 10,
            name: "Species".into(),
            kind: "text".into(),
            list: None,
            group_id: 1,
        },
    );
    mappings.infotags.insert(
        11,
        MappingInfotag {
            id: 11,
            name: "Role".into(),
            kind: "list".into(),
            list: Some("role".into()),
            group_id: 1,
        },
    );
    mappings.listitems.insert(
        42,
        MappingListItem {
            id: 42,
            name: "role".into(),
            value: "Switch".into(),
        },
    );
    mappings.kinks.push(MappingKink {
        id: 7,
        name: "Tea Parties".into(),
        description: String::new(),
        group_id: 1,
    });

    let mut profile = CharacterProfile {
        id: 99,
        name: "Bob".into(),
        description: "[heading]Welcome[/heading]Hello from Bob![collapse=Lore]Secret lore text[/collapse][img=1]Art[/img]".into(),
        custom_title: "Stargazer".into(),
        memo: Some("Met in rooftop".into()),
        ..Default::default()
    };
    profile.inlines.insert(
        "1".into(),
        fchat_protocol::ProfileInlineImage {
            hash: "abc123".into(),
            extension: "png".into(),
            nsfw: true,
        },
    );
    profile.infotags.insert("10".into(), "Fox".into());
    profile.infotags.insert("11".into(), "42".into());
    profile.kinks.insert("7".into(), "fave".into());
    profile.custom_kinks.push(CustomKink {
        id: 1,
        name: "Board Games".into(),
        description: "Co-op campaigns".into(),
        choice: "yes".into(),
        children: vec![],
    });
    profile.images.push(CharacterImage {
        id: 500,
        extension: "png".into(),
        description: "Ref sheet".into(),
        width: 800,
        height: 600,
        sort_order: 0,
        gallery_id: None,
    });
    profile.images.push(CharacterImage {
        id: 501,
        extension: "jpg".into(),
        description: "Portrait".into(),
        width: 600,
        height: 600,
        sort_order: 1,
        gallery_id: None,
    });

    live.profile.insert_for_test(profile, mappings);
    let session = live.session.clone();
    {
        let chat = session.lock().unwrap();
        live.open_profile(&chat.chat, "Bob", &ctx);
    }
    assert!(live.screen == Screen::Profile);

    // About tab: heading, collapse closed initially, NSFW inline placeholder shown
    let out = render(&mut live, &ctx, rect, vec![]);
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text().contains("Hello from Bob!")
    )));
    assert!(!out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text().contains("Secret lore text")
    )));
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text().contains("NSFW Image: Art")
    )));
    tap_text(&mut live, &ctx, rect, "Lore");
    let out = render(&mut live, &ctx, rect, vec![]);
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text().contains("Secret lore text")
    )));

    // Details tab
    tap_text(&mut live, &ctx, rect, "Details");
    let out = render(&mut live, &ctx, rect, vec![]);
    for expected in ["General", "Fox", "Switch"] {
        assert!(
            out.shapes.iter().any(|s| matches!(
                &s.shape,
                egui::Shape::Text(t) if t.galley.text() == expected
            )),
            "missing detail {expected}"
        );
    }

    // Kinks tab: starts on Fave, swipe left advances to Yes, swipe right returns to Fave
    tap_text(&mut live, &ctx, rect, "Kinks");
    let out = render(&mut live, &ctx, rect, vec![]);
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Fave (1)"
    )));
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Tea Parties"
    )));
    assert!(!out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Board Games"
    )));
    // Discrete swipe left -> Yes
    let start = egui::pos2(280.0, 520.0);
    let end = egui::pos2(100.0, 525.0);
    render(
        &mut live,
        &ctx,
        rect,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ],
    );
    render(
        &mut live,
        &ctx,
        rect,
        vec![
            egui::Event::PointerMoved(end),
            egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ],
    );
    let out = render(&mut live, &ctx, rect, vec![]);
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Yes (1)"
    )));
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Board Games"
    )));

    // Images tab opens built-in visualiser instead of browser
    tap_text(&mut live, &ctx, rect, "Images");
    tap_text(&mut live, &ctx, rect, "Ref sheet");
    assert!(live.profile.has_viewer());
    assert!(opened_urls.lock().unwrap().is_empty());
    let out = render(&mut live, &ctx, rect, vec![]);
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "1 / 2"
    )));
    // Close visualiser via top-left X
    click_pos(&mut live, &ctx, rect, egui::pos2(rect.left() + 36.0, rect.top() + 35.0));
    assert!(!live.profile.has_viewer());

    // Back arrow returns to Chats
    click_pos(&mut live, &ctx, rect, egui::pos2(rect.left() + 36.0, rect.top() + 36.0));
    assert!(live.screen == Screen::Chats);
}

#[test]
fn feed_top_bar_opens_profile_closes_chat_and_loads_older_logs_on_scroll_to_top() {
    let dir = tempfile::tempdir().unwrap();
    let logs = crate::syncing::logs(dir.path());
    for i in 1..=130 {
        logs.append(
            "Alice",
            "bob",
            "Bob",
            &fchat_storage::LogRecord {
                time: chrono::DateTime::from_timestamp(1_700_000_000 + i, 0).unwrap(),
                msg_type: LogMessageType::Message,
                sender: "Bob".into(),
                text: format!("Archived line {i}"),
            },
        )
        .unwrap();
    }

    let mut live = fixture(dir.path());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));
    live.finish(Prompt::Private, "SBob");
    live.session.lock().unwrap().chat.status = ConnectionStatus::Connected;

    // Initial backlog loads latest 100 lines (31..=130); own character name is not shown in top bar.
    let out = render(&mut live, &ctx, rect, vec![]);
    assert_eq!(
        live.session
            .lock()
            .unwrap()
            .chat
            .active_conversation()
            .visible_messages()
            .len(),
        100
    );
    assert!(!out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text().contains("Alice")
    )));
    assert!(!out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Earlier" || t.galley.text() == "Profile"
    )));

    // Settle initial bottom scroll, then scroll to the top to trigger infinite scroll.
    for _ in 0..3 {
        render(&mut live, &ctx, rect, vec![]);
    }
    let scroll_pos = rect.center();
    for _ in 0..6 {
        render(
            &mut live,
            &ctx,
            rect,
            vec![
                egui::Event::PointerMoved(scroll_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 5000.0),
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert_eq!(
        live.session
            .lock()
            .unwrap()
            .chat
            .active_conversation()
            .visible_messages()
            .len(),
        130
    );

    // Tapping centered partner name opens Profile Viewer; Back goes Profile -> Feed -> Chats.
    click_pos(&mut live, &ctx, rect, egui::pos2(rect.center().x, rect.top() + 36.0));
    assert!(live.screen == Screen::Profile);
    click_pos(&mut live, &ctx, rect, egui::pos2(rect.left() + 36.0, rect.top() + 36.0));
    assert!(live.screen == Screen::Feed);
    click_pos(&mut live, &ctx, rect, egui::pos2(rect.left() + 36.0, rect.top() + 36.0));
    assert!(live.screen == Screen::Chats);

    // Reopen PM and tap far-right X to close it cleanly.
    live.finish(Prompt::Private, "SBob");
    assert!(live.screen == Screen::Feed);
    click_pos(&mut live, &ctx, rect, egui::pos2(rect.right() - 36.0, rect.top() + 36.0));
    assert!(live.screen == Screen::Chats);
    assert!(live
        .session
        .lock()
        .unwrap()
        .chat
        .conversation("bob")
        .is_none());
}
