use super::*;
use crate::input::Prompt;
use fchat_core::Conversation;
use fchat_protocol::ChannelMode;

fn run(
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

fn label_pos(out: &egui::FullOutput, label: &str) -> egui::Pos2 {
    out.shapes
        .iter()
        .rev()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing '{label}'"))
}

fn tap_label(live: &mut Live, ctx: &egui::Context, rect: egui::Rect, label: &str) {
    let out = run(live, ctx, rect, vec![]);
    let pos = label_pos(&out, label);
    for pressed in [true, false] {
        run(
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

fn right_click_label(live: &mut Live, ctx: &egui::Context, rect: egui::Rect, label: &str) {
    let out = run(live, ctx, rect, vec![]);
    let pos = label_pos(&out, label);
    for pressed in [true, false] {
        run(
            live,
            ctx,
            rect,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}

#[test]
fn settings_tab_syncing_and_conversation_long_press_options() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Alice".into());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));

    live.finish(Prompt::Private, "SBob");
    live.screen = crate::live::Screen::Chats;
    live.session
        .lock()
        .unwrap()
        .chat
        .channel_convs
        .push(Conversation::channel(
            "Frontpage",
            "Frontpage",
            ChannelMode::Both,
        ));

    // Chats has no redundant "Open" badge; bottom nav has Settings.
    let out = run(&mut live, &ctx, rect, vec![]);
    assert!(!out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Open"
    )));
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Settings"
    )));

    // Open Settings -> tap Syncing
    tap_label(&mut live, &ctx, rect, "Settings");
    assert!(live.screen == crate::live::Screen::Settings);
    tap_label(&mut live, &ctx, rect, "Syncing");
    assert!(std::mem::take(&mut live.sync_requested));

    // Return to Chats, open PM options menu -> verify Pin, Profile, Bookmark, Ignore, Close
    tap_label(&mut live, &ctx, rect, "Chats");
    right_click_label(&mut live, &ctx, rect, "Bob");
    let out = run(&mut live, &ctx, rect, vec![]);
    for opt in ["Pin", "Profile", "Bookmark", "Ignore", "Close"] {
        assert!(
            out.shapes.iter().any(|s| matches!(
                &s.shape,
                egui::Shape::Text(t) if t.galley.text() == opt
            )),
            "missing PM option {opt}"
        );
    }
    tap_label(&mut live, &ctx, rect, "Pin");
    assert!(is_pinned(&live.session.lock().unwrap().chat, true, "Bob"));
    let out = run(&mut live, &ctx, rect, vec![]);
    assert!(!out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Pinned"
    )));
    right_click_label(&mut live, &ctx, rect, "Bob");
    tap_label(&mut live, &ctx, rect, "Ignore");
    assert!(live.session.lock().unwrap().chat.is_ignored("Bob"));

    // Channel options menu has Pin and Leave only (no Profile/Bookmark/Ignore)
    right_click_label(&mut live, &ctx, rect, "Frontpage");
    let out = run(&mut live, &ctx, rect, vec![]);
    for opt in ["Pin", "Leave"] {
        assert!(
            out.shapes.iter().any(|s| matches!(
                &s.shape,
                egui::Shape::Text(t) if t.galley.text() == opt
            )),
            "missing channel option {opt}"
        );
    }
    assert!(!out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if matches!(t.galley.text(), "Profile" | "Bookmark" | "Ignore")
    )));
    tap_label(&mut live, &ctx, rect, "Leave");
    assert!(live
        .session
        .lock()
        .unwrap()
        .chat
        .conversation("#frontpage")
        .is_none());
}

#[test]
fn hold_and_drag_reorders_messages_and_channels_and_persists_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Alice".into());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));

    {
        let mut s = live.session.lock().unwrap();
        s.chat.ensure_private_conversation("Bob");
        s.chat.ensure_private_conversation("Carol");
        s.chat.ensure_private_conversation("Dave");
        s.chat.channel_convs.push(Conversation::channel(
            "Alpha",
            "Alpha",
            ChannelMode::Both,
        ));
        s.chat.channel_convs.push(Conversation::channel(
            "Beta",
            "Beta",
            ChannelMode::Both,
        ));
        s.chat.channel_convs.push(Conversation::channel(
            "Gamma",
            "Gamma",
            ChannelMode::Both,
        ));
    }

    // Drag Bob below Dave
    let out = run(&mut live, &ctx, rect, vec![]);
    let bob_pos = label_pos(&out, "Bob");
    let dave_pos = label_pos(&out, "Dave");
    live.hold.force_drag_for_test(
        ConvMenu {
            key: "bob".into(),
            name: "Bob".into(),
            target_id: "Bob".into(),
            is_private: true,
        },
        bob_pos,
    );
    let drop_pos = egui::pos2(dave_pos.x, dave_pos.y + 20.0);
    run(
        &mut live,
        &ctx,
        rect,
        vec![
            egui::Event::PointerMoved(drop_pos),
            egui::Event::PointerButton {
                pos: drop_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ],
    );
    {
        let s = live.session.lock().unwrap();
        let pm_keys: Vec<_> = s.chat.private_convs.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(pm_keys, ["carol", "dave", "bob"]);
        assert_eq!(s.chat.char_settings.private_order, ["carol", "dave", "bob"]);
    }

    // Drag Gamma above Alpha
    let out = run(&mut live, &ctx, rect, vec![]);
    let gamma_pos = label_pos(&out, "Gamma");
    let alpha_pos = label_pos(&out, "Alpha");
    live.hold.force_drag_for_test(
        ConvMenu {
            key: "#gamma".into(),
            name: "Gamma".into(),
            target_id: "Gamma".into(),
            is_private: false,
        },
        gamma_pos,
    );
    let drop_pos = egui::pos2(alpha_pos.x, alpha_pos.y - 12.0);
    run(
        &mut live,
        &ctx,
        rect,
        vec![
            egui::Event::PointerMoved(drop_pos),
            egui::Event::PointerButton {
                pos: drop_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ],
    );
    {
        let s = live.session.lock().unwrap();
        let ch_keys: Vec<_> = s.chat.channel_convs.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(ch_keys, ["#gamma", "#alpha", "#beta"]);
        assert_eq!(
            s.chat.char_settings.channel_order,
            ["gamma", "alpha", "beta"]
        );
    }

    // Verify persisted order survives reload (and therefore desktop LAN sync)
    let saved = fchat_storage::SettingsStore::new(dir.path()).load_character("Alice");
    assert_eq!(saved.private_order, ["carol", "dave", "bob"]);
    assert_eq!(saved.channel_order, ["gamma", "alpha", "beta"]);
}
