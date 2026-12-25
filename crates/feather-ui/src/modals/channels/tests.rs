use super::*;
use fchat_core::{GlobalAdCoordinator, SharedServerState};
use fchat_storage::{LogStore, SettingsStore, ThemeKind};

#[test]
fn refreshes_once_on_open_and_once_per_interval() {
    let now = Instant::now();
    let mut next = None;
    assert_eq!(refresh_due(&mut next, now), (true, REFRESH_INTERVAL));
    assert_eq!(refresh_due(&mut next, now), (false, REFRESH_INTERVAL));
    let second = Duration::from_secs(1);
    assert_eq!(
        refresh_due(&mut next, now + REFRESH_INTERVAL - second),
        (false, second)
    );
    assert_eq!(
        refresh_due(&mut next, now + REFRESH_INTERVAL),
        (true, REFRESH_INTERVAL)
    );
    next = None;
    assert!(refresh_due(&mut next, now + REFRESH_INTERVAL + second).0);
}

#[test]
fn centered_filter_and_bottom_footer_at_two_window_heights() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let mut sess = ChatSession::new(
        String::new(),
        String::new(),
        "Reader".into(),
        String::new(),
        LogStore::new(&dir),
        SettingsStore::new(&dir),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    sess.official_channels
        .push(fchat_protocol::PublicChannelInfo {
            name: "Test channel".into(),
            mode: ChannelMode::Both,
            characters: 7,
        });
    let mut modals = ModalStates::default();
    modals.new_room_name = "Room draft".into();
    for (height, font_size) in [(800., 16.), (420., 22.)] {
        palette.apply_to_egui(&ctx, font_size);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., height));
        let mut frame = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    show_channel_browser(ctx, &mut modals, &mut sess, &palette);
                },
            )
        };
        frame();
        let out = frame();
        let text_pos = |label: &str| {
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let footer = text_pos("Create private room:");
        let create = text_pos("Create");
        let mut controls = 0;
        for shape in &out.shapes {
            let egui::Shape::Rect(r) = &shape.shape else {
                continue;
            };
            if r.rect.height() < 60.
                && (r.rect.contains(create) || r.rect.contains(text_pos("Room draft")))
            {
                assert!(
                    shape.clip_rect.contains_rect(r.rect.expand(2.)),
                    "footer control {:?} clipped by {:?} at {font_size}pt",
                    r.rect,
                    shape.clip_rect
                );
                assert!(shape.clip_rect.bottom() - r.rect.bottom() < 16.);
                controls += 1;
            }
        }
        assert_eq!(controls, 2, "room field and Create button");
        let filter = text_pos("Filter channels...");
        let first = text_pos("Test channel");
        assert!(first.y > filter.y && first.y < filter.y + 70. && first.y < footer.y);

        assert!(out
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Rect(r) if
            r.rect.contains(filter) && (400.0..460.0).contains(&r.rect.width()) &&
            (r.rect.center().x-screen.center().x).abs()<1.)));
    }
    let _ = std::fs::remove_dir_all(dir);
}
