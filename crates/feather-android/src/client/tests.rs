use super::*;
#[test]
fn cancelled_login_and_offline_input_do_not_start_a_connection() {
    let mut client = Client::new(None);
    assert!(matches!(client.stage, Stage::Login));
    client.finish(&Field::login(), "C");
    assert!(client.accepted_login().is_none());
    let demo = Prompt::Demo("draft".into());
    assert_eq!(demo.fields(), ("message", "Write a message…", "draft"));
    client.finish(
        &Field {
            prompt: demo,
            ..Field::login()
        },
        "Slocal",
    );
    assert!(client.runtime.is_none());
    assert!(matches!(client.stage, Stage::Offline));
    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    let _ = ctx.run(Default::default(), |ctx| {
        client.show(ctx);
    });
}

#[test]
fn credentials_are_offered_to_android_once_after_acceptance() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join(".sync-devices.json"),
        r#"{"id":"00000000-0000-4000-8000-000000000002","enabled":false,"peers":{}}"#,
    )
    .unwrap();
    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    let mut client = Client::new(Some(dir.path().into()));
    let _ = ctx.run(Default::default(), |ctx| {
        assert!(matches!(
            client.show(ctx),
            Some(Field {
                prompt: Prompt::Login,
                ..
            })
        ))
    });
    for remember in [true, false] {
        let (tx, rx) = mpsc::channel();
        client.stage = Stage::Waiting(rx);
        assert!(client.accepted_login().is_none());
        tx.send(Ok(Account {
            api: ApiClient::new(),
            name: "demo".into(),
            password: "fixture".into(),
            chooser: Chooser::new(
                fchat_storage::SettingsStore::new(dir.path()),
                vec!["Test".into()],
                None,
                Media::default(),
            ),
            remember: Some(remember),
            shared: Default::default(),
        }))
        .unwrap();
        let _ = ctx.run(Default::default(), |ctx| {
            client.show(ctx);
        });
        assert_eq!(client.accepted_login(), Some(("demo", "fixture", remember)));
        assert!(client.accepted_login().is_none());
    }
    let (tx, rx) = mpsc::channel();
    client.stage = Stage::Waiting(rx);
    tx.send(Err("Declined")).unwrap();
    let _ = ctx.run(Default::default(), |ctx| {
        client.show(ctx);
    });
    assert!(client.accepted_login().is_none());
}

#[test]
fn client_reports_online_connection_and_opens_notified_conversation() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join(".sync-devices.json"),
        r#"{"id":"00000000-0000-4000-8000-000000000004","enabled":false,"peers":{}}"#,
    )
    .unwrap();
    let mut client = Client::new(Some(dir.path().into()));
    assert!(client.connection_info().is_none());
    let mut alice = Live::new(dir.path(), "acct".into(), String::new(), "Alice".into());
    alice.finish(Prompt::Private, "SBob");
    let alice_id = alice.session_id;
    let mut nova = Live::new(dir.path(), "acct".into(), String::new(), "Nova".into());
    nova.finish(Prompt::Private, "SBob");
    let account = Box::new(Account {
        api: ApiClient::new(),
        name: "acct".into(),
        password: String::new(),
        chooser: Chooser::new(
            fchat_storage::SettingsStore::new(dir.path()),
            vec!["Alice".into(), "Nova".into()],
            None,
            Media::default(),
        ),
        remember: None,
        shared: Default::default(),
    });
    client.stage = Stage::Online {
        account,
        sessions: vec![alice, nova],
        active: 0,
        choosing: false,
    };
    client.sync.open();
    assert_eq!(
        client.connection_info(),
        Some(("Alice (+1)".into(), "Disconnected"))
    );
    // Opening a conversation belonging to another open character switches to that character.
    for stale in ["bob", "Gone\nbob", "Nova\nmissing", "Alice\n"] {
        client.open_conversation(stale);
        assert!(client.sync.is_open());
        assert_eq!(client.connection_info().unwrap().0, "Alice (+1)");
    }
    client.open_conversation(&crate::live::notification_key("Nova", "bob"));
    assert!(!client.sync.is_open());
    assert_eq!(
        client.connection_info(),
        Some(("Nova (+1)".into(), "Disconnected"))
    );

    // Return from Nova's feed to Chats via the top-left Back arrow, then slide top bar to Alice.
    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));
    let run = |client: &mut Client, events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            },
            |ctx| {
                client.show(ctx);
            },
        )
    };
    let stale = Field {
        owner: Some(alice_id),
        prompt: Prompt::Private,
        ..Field::login()
    };
    client.finish(&stale, "SCarol");
    let stale_image = Field {
        owner: Some(alice_id),
        prompt: Prompt::Message {
            key: "bob".into(),
            is_ad: false,
            draft: String::new(),
        },
        ..Field::login()
    };
    client.retire_input(&stale_image, "Dpending edit");
    client.image(
        &stale_image,
        crate::uploader::image_prep::generate_test_png(),
        &ctx,
    );
    let out = run(&mut client, vec![]);
    for text in ["Bob", "As Nova"] {
        assert!(
            out.shapes.iter().any(|s| matches!(
                &s.shape, egui::Shape::Text(t) if t.galley.text() == text
            )),
            "missing {text}"
        );
    }
    let back_pos = egui::pos2(rect.left() + 36.0, 36.0);
    for pressed in [true, false] {
        run(
            &mut client,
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
    run(&mut client, vec![]);
    let start = egui::pos2(240.0, 36.0);
    let end = egui::pos2(140.0, 36.0);
    run(
        &mut client,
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
    run(
        &mut client,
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
    assert_eq!(
        client.connection_info(),
        Some(("Alice (+1)".into(), "Disconnected"))
    );

    // Alice was on Bob's feed; tap Back to Chats, then tap the far-right Console button.
    run(&mut client, vec![]);
    for pos in [
        egui::pos2(rect.left() + 36.0, 36.0),
        egui::pos2(rect.right() - 36.0, 36.0),
    ] {
        for pressed in [true, false] {
            run(
                &mut client,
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
        run(&mut client, vec![]);
    }
    let out = run(&mut client, vec![]);
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape,
        egui::Shape::Text(t) if t.galley.text() == "Console"
    )));
}

#[test]
fn sync_opens_before_sign_in_and_returns_to_login_on_back() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join(".sync-devices.json"),
        r#"{"id":"00000000-0000-4000-8000-000000000003","enabled":false,"peers":{}}"#,
    )
    .unwrap();
    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 780.0));
    let mut client = Client::new(Some(dir.path().into()));
    client.finish(&Field::login(), "Y");
    assert!(client.sync.is_open());

    let mut field = None;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ctx| {
            field = client.show(ctx);
        },
    );
    assert!(field.is_none());
    let back_pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Back" => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("missing Back button on Sync screen");

    for pressed in [true, false] {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                events: vec![
                    egui::Event::PointerMoved(back_pos),
                    egui::Event::PointerButton {
                        pos: back_pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            },
            |ctx| {
                client.show(ctx);
            },
        );
    }
    assert!(!client.sync.is_open());
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ctx| {
            assert!(matches!(
                client.show(ctx),
                Some(Field {
                    prompt: Prompt::Login,
                    ..
                })
            ));
        },
    );
}

#[test]
fn full_account_switches_without_starting_a_sixth_session() {
    let dir = tempfile::tempdir().unwrap();
    let mut sessions = Vec::new();
    let start = |name| Some(Live::new(dir.path(), "acct".into(), String::new(), name));
    for (index, name) in ["Alice", "Bob", "Cedar", "Delta", "Echo"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            select_or_start(&mut sessions, name.into(), start),
            Some(index)
        );
    }
    for _ in 0..2 {
        assert_eq!(
            select_or_start(&mut sessions, "Fox".into(), |_| panic!(
                "started sixth session"
            )),
            None
        );
    }
    assert_eq!(
        select_or_start(&mut sessions, "bOb".into(), |_| panic!("duplicate session")),
        Some(1)
    );
    sessions.remove(1);
    assert_eq!(select_or_start(&mut sessions, "Fox".into(), start), Some(4));
    assert_eq!(sessions.len(), 5);
}

#[test]
fn system_back_from_offline_root_backgrounds_without_signing_out() {
    let mut client = Client::new(None);
    client.finish(&Field::login(), "C");
    client.sync.open();
    let ctx = Context::default();
    assert!(client.back(&ctx));
    assert!(!client.back(&ctx));
    assert!(matches!(client.stage, Stage::Offline));
}
