use super::*;
use fchat_core::{Conversation, GlobalAdCoordinator, SharedServerState};
use fchat_storage::{ChatLayoutMode, LogStore, SettingsStore, ThemeKind};

// Exercise the real group renderers with no server or media downloads. Each
// distinct eicon request records which messages had their content rendered.
#[test]
fn warm_feed_only_requests_nearby_eicons_in_both_layouts() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.clone());
    let mut sess = ChatSession::new(
        String::new(),
        String::new(),
        "Alice".into(),
        String::new(),
        LogStore::new(&dir),
        SettingsStore::new(&dir),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    let mut conv = Conversation::private("Bob");
    for i in 1..=500 {
        conv.push_message(ChatMessage::new(
            i,
            LogMessageType::Message,
            "Bob",
            format!("[b]Message {i}[/b] [eicon]icon{i}[/eicon]"),
            false,
        ));
    }
    sess.selected_key = conv.key.clone();
    sess.private_convs.push(conv);
    let mut cache = FeedCache::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    for layout_mode in [ChatLayoutMode::Modern, ChatLayoutMode::Classic] {
        let settings = GeneralSettings {
            layout_mode,
            message_grouping: false,
            show_avatars: false,
            ..Default::default()
        };
        cache.begin_view(&sess.own_character, &sess.selected_key, &settings);
        let mut frame = |width| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width, 640.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                images.poll(ctx);
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(
                        ui,
                        &mut cache,
                        &sess,
                        &settings,
                        &palette,
                        &mut images,
                        500.,
                        "",
                        false,
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut vec![],
                    );
                });
            });
            images.memory_stats().pending_fetches
        };
        for width in [800., 400.] {
            frame(width);
            let visits = frame(width);
            eprintln!("{layout_mode:?} width {width}: {visits} pending eicons");
            assert!((1..30).contains(&visits));
        }
    }
}

fn extract_visible_messages(out: &egui::FullOutput) -> Vec<(String, i32)> {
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
}

fn make_feed_test_env() -> (
    egui::Context,
    tokio::runtime::Runtime,
    std::path::PathBuf,
    ImageCache,
    ChatSession,
) {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.clone());
    let sess = ChatSession::new(
        String::new(),
        String::new(),
        "Alice".into(),
        String::new(),
        LogStore::new(&dir),
        SettingsStore::new(&dir),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    (ctx, rt, dir, images, sess)
}

#[test]
fn cold_open_and_switch_back_settle_on_first_frame_with_pictures() {
    let (ctx, _rt, _dir, mut images, mut sess) = make_feed_test_env();
    let mut conv = Conversation::private("Bob");
    for i in 1..=40 {
        let text = if i % 5 == 0 {
            format!("Message {i} with picture https://i.imgur.com/pic{i}.png")
        } else {
            format!("Message {i} with some conversation text to fill up the feed.")
        };
        conv.push_message(ChatMessage::new(
            i,
            LogMessageType::Message,
            if i % 2 == 0 { "Bob" } else { "Alice" },
            text,
            i % 2 != 0,
        ));
    }
    for i in (5..=40).step_by(5) {
        images.insert_test_texture(&ctx, &format!("https://i.imgur.com/pic{i}.png"), [800, 600]);
    }
    let bob_key = conv.key.clone();
    sess.selected_key = bob_key.clone();
    sess.private_convs.push(conv);

    let mut conv_c = Conversation::private("Carol");
    conv_c.push_message(ChatMessage::new(
        1000,
        LogMessageType::Message,
        "Carol",
        "Hi!",
        false,
    ));
    let carol_key = conv_c.key.clone();
    sess.private_convs.push(conv_c);

    let mut cache = FeedCache::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let settings = GeneralSettings {
        layout_mode: ChatLayoutMode::Modern,
        message_grouping: true,
        show_avatars: true,
        media_embed_policy: fchat_storage::MediaEmbedPolicy::Always,
        ..Default::default()
    };

    let run_frame = |time: f64,
                     sess: &ChatSession,
                     cache: &mut FeedCache,
                     images: &mut ImageCache|
     -> (usize, Vec<(String, i32)>) {
        let mut passes = 0usize;
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(900., 640.),
                )),
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                passes += 1;
                images.poll(ctx);
                cache.begin_view(&sess.own_character, &sess.selected_key, &settings);
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(
                        ui,
                        cache,
                        sess,
                        &settings,
                        &palette,
                        images,
                        500.,
                        "",
                        false,
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut vec![],
                    );
                });
            },
        );
        (passes, extract_visible_messages(&out))
    };

    // 1. Cold open: Frame 0 must already paint the bottom messages (zero Frame 0 -> Frame 1 jump).
    let (_, f0) = run_frame(0.0, &sess, &mut cache, &mut images);
    let (_, f1) = run_frame(0.016, &sess, &mut cache, &mut images);
    let (_, f2) = run_frame(0.032, &sess, &mut cache, &mut images);
    assert!(
        f0.iter().any(|(id, _)| id == "40"),
        "cold open frame 0 should already show newest message 40, got {f0:?}"
    );
    assert_eq!(f0, f1, "frame 0 must match frame 1 with zero jump");
    assert_eq!(f1, f2);

    // 2. Switch away to Carol and back to Bob with NO new messages -> 1 pass, warm LRU cache!
    sess.selected_key = carol_key.clone();
    let _ = run_frame(0.10, &sess, &mut cache, &mut images);
    sess.selected_key = bob_key.clone();
    let (back_passes, back_f0) = run_frame(0.12, &sess, &mut cache, &mut images);
    assert_eq!(back_passes, 1, "warm switch-back should settle in 1 pass");
    assert_eq!(back_f0, f1);
    assert!(
        cache.groups.iter().all(|g| g.height.is_some()),
        "LRU FeedCache should retain all measured group heights across switch"
    );

    // 3. Switch away, receive a new message with a picture, switch back -> settles on Frame 0!
    sess.selected_key = carol_key;
    let _ = run_frame(0.20, &sess, &mut cache, &mut images);
    sess.private_convs[0].push_message(ChatMessage::new(
        41,
        LogMessageType::Message,
        "Bob",
        "Message 41 new while away https://i.imgur.com/pic41.png",
        false,
    ));
    images.insert_test_texture(&ctx, "https://i.imgur.com/pic41.png", [800, 600]);
    sess.selected_key = bob_key;
    let (_, new_f0) = run_frame(0.22, &sess, &mut cache, &mut images);
    let (_, new_f1) = run_frame(0.236, &sess, &mut cache, &mut images);
    assert!(
        new_f0.iter().any(|(id, _)| id == "41"),
        "switch-back frame 0 should show new message 41, got {new_f0:?}"
    );
    assert_eq!(
        new_f0, new_f1,
        "switch-back with new picture message must settle on frame 0"
    );
}

#[test]
fn evicted_picture_reload_and_unknown_picture_arrival_cause_zero_jump() {
    let (ctx, _rt, _dir, mut images, mut sess) = make_feed_test_env();
    let mut conv = Conversation::private("Bob");
    for i in 1..=25 {
        let text = match i {
            20 => format!("Message {i} https://i.imgur.com/evict_wide.png"),
            24 => format!("Message {i} https://i.imgur.com/evict_tall.png"),
            25 => format!("Message {i} https://i.imgur.com/brand_new.png"),
            _ => format!("Message {i} text line"),
        };
        conv.push_message(ChatMessage::new(
            i,
            LogMessageType::Message,
            if i % 2 == 0 { "Bob" } else { "Alice" },
            text,
            i % 2 != 0,
        ));
    }
    images.insert_test_texture(&ctx, "https://i.imgur.com/evict_wide.png", [900, 600]);
    images.insert_test_texture(&ctx, "https://i.imgur.com/evict_tall.png", [500, 900]);
    // Note: brand_new.png is intentionally NOT loaded yet (unknown dimensions).
    sess.selected_key = conv.key.clone();
    sess.private_convs.push(conv);

    let mut cache = FeedCache::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let settings = GeneralSettings {
        layout_mode: ChatLayoutMode::Modern,
        message_grouping: true,
        show_avatars: true,
        media_embed_policy: fchat_storage::MediaEmbedPolicy::Always,
        ..Default::default()
    };

    let step = |time: f64, cache: &mut FeedCache, images: &mut ImageCache| {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(900., 640.),
                )),
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                images.poll(ctx);
                cache.begin_view(&sess.own_character, &sess.selected_key, &settings);
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(
                        ui,
                        cache,
                        &sess,
                        &settings,
                        &palette,
                        images,
                        500.,
                        "",
                        false,
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut vec![],
                    );
                });
            },
        );
        extract_visible_messages(&out)
    };

    let baseline = step(0.0, &mut cache, &mut images);

    // Evict heavy textures (simulating 10-min TTL sweep); known dimensions must preserve exact layout!
    images.evict_test_texture("https://i.imgur.com/evict_wide.png");
    images.evict_test_texture("https://i.imgur.com/evict_tall.png");
    let while_reloading = step(0.05, &mut cache, &mut images);
    assert_eq!(
        while_reloading, baseline,
        "evicted picture placeholder must reserve exact dimensions with 0 px shift"
    );

    // Re-upload evicted textures -> still 0 px shift!
    images.insert_test_texture(&ctx, "https://i.imgur.com/evict_wide.png", [900, 600]);
    images.insert_test_texture(&ctx, "https://i.imgur.com/evict_tall.png", [500, 900]);
    let after_reload = step(0.10, &mut cache, &mut images);
    assert_eq!(after_reload, baseline);

    // Brand-new unseen picture finishes downloading -> Frame N must immediately snap with no 1-frame jump!
    images.insert_test_texture(&ctx, "https://i.imgur.com/brand_new.png", [800, 600]);
    let arrival_frame = step(0.20, &mut cache, &mut images);
    let next_frame = step(0.216, &mut cache, &mut images);
    assert_eq!(
        arrival_frame, next_frame,
        "newly decoded unknown-size picture must settle on arrival frame without 1-frame jump"
    );
}

#[test]
fn classic_sender_aligns_with_first_message_baseline() {
    let (ctx, _rt, _dir, mut images, sess) = make_feed_test_env();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let mut mismatches = Vec::new();
    for (size, scale) in [(12., 1.), (14., 1.), (16., 1.25), (18., 1.5), (24., 2.)] {
        palette.apply_to_egui(&ctx, size);
        ctx.set_pixels_per_point(scale);
        for (i, text) in [
            "Message",
            "Message with enough words to wrap onto the second line of the message",
            "[b]Message[/b] with formatting",
            "Message [eicon]wave[/eicon]",
            "[eicon]wave[/eicon]Message",
            "Message\nAnother line [eicon]wave[/eicon]",
            "[i]Message[/i] in italics",
            "[i][b]Message[/b][/i] in bold italics",
        ]
        .into_iter()
        .enumerate()
        {
            let msg = ChatMessage::new(i as u64, LogMessageType::Message, "Bob", text, false);
            let settings = GeneralSettings {
                layout_mode: ChatLayoutMode::Classic,
                font_size: size,
                compact_chat_line_breaks: i % 2 == 0,
                ..Default::default()
            };
            let mut draw = |input, actions: &mut Vec<ModalAction>| {
                ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(380.);
                        group::render_chat_message_group(
                            ui,
                            &[&msg],
                            Local::now().date_naive(),
                            false,
                            false,
                            &mut Bodies::default(),
                            &Default::default(),
                            &sess,
                            &settings,
                            &palette,
                            &mut images,
                            &mut HashSet::new(),
                            &mut HashSet::new(),
                            &mut HashSet::new(),
                            actions,
                        );
                    });
                })
            };
            let out = draw(Default::default(), &mut vec![]);
            let baseline = |prefix: &str| {
                out.shapes
                    .iter()
                    .find_map(|s| {
                        let egui::Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        t.galley.text().starts_with(prefix).then(|| {
                            let glyph = &t.galley.rows[0].glyphs[0];
                            (t.pos.y + glyph.pos.y) * ctx.pixels_per_point()
                        })
                    })
                    .unwrap()
            };
            let delta = baseline("Bob:") - baseline("Message");
            if delta.abs() > 0.01 {
                mismatches.push((size, scale, i, delta));
            }
            // Click the displaced name next to a tall first-line icon.
            if text == "Message [eicon]wave[/eicon]" && size == 14. {
                let pos = out
                    .shapes
                    .iter()
                    .find_map(|s| {
                        let egui::Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        (t.galley.text() == "Bob:").then(|| t.pos + t.galley.size() * 0.5)
                    })
                    .unwrap();
                let mut actions = vec![];
                for pressed in [true, false] {
                    let input = egui::RawInput {
                        events: vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: Default::default(),
                            },
                        ],
                        ..Default::default()
                    };
                    let _ = draw(input, &mut actions);
                }
                assert!(
                    matches!(actions.as_slice(), [ModalAction::OpenProfile(name)] if name == "Bob")
                );
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "(font size, scale, case, offset in pixels) {mismatches:?}"
    );
}

#[test]
fn classic_action_sender_is_clickable_and_aligned() {
    let (ctx, _rt, _dir, mut images, sess) = make_feed_test_env();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    palette.apply_to_egui(&ctx, 14.0);
    let msg = ChatMessage::new(
        1,
        LogMessageType::Action,
        "Bob",
        "waves enthusiastically.",
        false,
    );
    let settings = GeneralSettings {
        layout_mode: ChatLayoutMode::Classic,
        font_size: 14.0,
        ..Default::default()
    };
    let mut draw = |input, actions: &mut Vec<ModalAction>| {
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(380.0);
                group::render_chat_message_group(
                    ui,
                    &[&msg],
                    Local::now().date_naive(),
                    false,
                    false,
                    &mut Bodies::default(),
                    &Default::default(),
                    &sess,
                    &settings,
                    &palette,
                    &mut images,
                    &mut HashSet::new(),
                    &mut HashSet::new(),
                    &mut HashSet::new(),
                    actions,
                );
            });
        })
    };

    let out = draw(Default::default(), &mut vec![]);
    let baseline = |prefix: &str| {
        out.shapes
            .iter()
            .find_map(|s| {
                let egui::Shape::Text(t) = &s.shape else {
                    return None;
                };
                t.galley
                    .text()
                    .starts_with(prefix)
                    .then(|| t.pos.y + t.galley.rows[0].glyphs[0].pos.y)
            })
            .unwrap()
    };
    assert!((baseline("Bob") - baseline("waves")).abs() < 0.01);

    let pos = out
        .shapes
        .iter()
        .find_map(|s| {
            let egui::Shape::Text(t) = &s.shape else {
                return None;
            };
            (t.galley.text() == "Bob").then(|| t.pos + t.galley.size() * 0.5)
        })
        .unwrap();
    let mut actions = vec![];
    for pressed in [true, false] {
        let input = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
            ..Default::default()
        };
        let _ = draw(input, &mut actions);
    }
    assert!(matches!(actions.as_slice(), [ModalAction::OpenProfile(name)] if name == "Bob"));
}

#[test]
fn compact_ui_density_tightens_multiline_chat_and_preserves_classic_alignment() {
    let (ctx, _rt, _dir, mut images, sess) = make_feed_test_env();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let msg = ChatMessage::new(
        1,
        LogMessageType::Message,
        "Bob",
        "Line one\nLine two\n\n[b]Paragraph two[/b] with enough words to wrap onto another line cleanly.",
        false,
    );

    let mut measure = |density: fchat_storage::UiDensity, layout: ChatLayoutMode| -> (f32, egui::FullOutput) {
        palette.apply_to_egui_with_density(&ctx, 14.0, density);
        let settings = GeneralSettings {
            ui_density: density,
            layout_mode: layout,
            font_size: 14.0,
            ..Default::default()
        };
        let mut height = 0.0;
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(340.0);
                let top = ui.cursor().top();
                group::render_chat_message_group(
                    ui,
                    &[&msg],
                    Local::now().date_naive(),
                    false,
                    false,
                    &mut Bodies::default(),
                    &Default::default(),
                    &sess,
                    &settings,
                    &palette,
                    &mut images,
                    &mut HashSet::new(),
                    &mut HashSet::new(),
                    &mut HashSet::new(),
                    &mut vec![],
                );
                height = ui.cursor().top() - top;
            });
        });
        (height, out)
    };

    let (basic_modern_h, _) = measure(fchat_storage::UiDensity::Basic, ChatLayoutMode::Modern);
    let (compact_modern_h, _) = measure(fchat_storage::UiDensity::Compact, ChatLayoutMode::Modern);
    assert!(
        compact_modern_h + 10.0 < basic_modern_h,
        "Compact Modern card ({compact_modern_h}) should be meaningfully shorter than Basic ({basic_modern_h})"
    );

    let (basic_classic_h, _) = measure(fchat_storage::UiDensity::Basic, ChatLayoutMode::Classic);
    let (compact_classic_h, compact_out) =
        measure(fchat_storage::UiDensity::Compact, ChatLayoutMode::Classic);
    assert!(
        compact_classic_h + 10.0 < basic_classic_h,
        "Compact Classic card ({compact_classic_h}) should be meaningfully shorter than Basic ({basic_classic_h})"
    );

    // Classic sender baseline remains aligned with the first message line in Compact mode.
    let baseline = |prefix: &str| {
        compact_out
            .shapes
            .iter()
            .find_map(|s| {
                let egui::Shape::Text(t) = &s.shape else {
                    return None;
                };
                t.galley
                    .text()
                    .starts_with(prefix)
                    .then(|| t.pos.y + t.galley.rows[0].glyphs[0].pos.y)
            })
            .unwrap()
    };
    assert!((baseline("Bob:") - baseline("Line one")).abs() < 0.01);
}
