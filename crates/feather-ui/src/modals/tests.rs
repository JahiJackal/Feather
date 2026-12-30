use super::*;
use fchat_storage::ThemeKind;

#[test]
fn escape_dismisses_one_overlay_at_a_time_then_returns_to_search() {
    let ctx = egui::Context::default();
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::ProfileViewer;
    dialogs.return_to_modal = Some(ActiveModal::CharacterSearch);
    dialogs.gallery_lightbox_idx = Some(2);
    dialogs.media_lightbox_url = Some("image".into());
    dismiss_topmost(&ctx, &mut dialogs);
    assert!(dialogs.media_lightbox_url.is_none());
    assert_eq!(dialogs.gallery_lightbox_idx, Some(2));
    dismiss_topmost(&ctx, &mut dialogs);
    assert!(dialogs.gallery_lightbox_idx.is_none());
    assert_eq!(dialogs.active, ActiveModal::ProfileViewer);
    dismiss_topmost(&ctx, &mut dialogs);
    assert_eq!(dialogs.active, ActiveModal::CharacterSearch);
    assert!(dialogs.return_to_modal.is_none());
}

#[test]
fn cancelling_close_forgets_the_target() {
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::ConfirmCloseTab;
    dialogs.pending_close_tab = Some((42, "Bob".into()));
    dismiss_topmost(&egui::Context::default(), &mut dialogs);
    assert!(dialogs.pending_close_tab.is_none());
    assert_eq!(dialogs.active, ActiveModal::None);
}

#[test]
fn confirmation_only_dismisses_on_outside_click_without_emitting_action() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::ConfirmCloseTab;
    dialogs.pending_close_tab = Some((42, "Bob".into()));
    let mut actions = vec![];
    let mut frame = |events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900., 600.),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            confirmation::show(ctx, &mut dialogs, None, &palette, &mut actions)
        });
        dialogs.active
    };
    frame(vec![]);
    frame(vec![]);
    for (pos, expected) in [
        (egui::pos2(450., 300.), ActiveModal::ConfirmCloseTab),
        (egui::pos2(15., 15.), ActiveModal::None),
    ] {
        frame(vec![egui::Event::PointerMoved(pos)]);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![button(true)]);
        assert_eq!(frame(vec![button(false)]), expected);
    }
    assert!(actions.is_empty());
    assert!(dialogs.pending_close_tab.is_none());
}

#[test]
fn unavailable_guestbook_and_friends_tabs_return_to_overview() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.clone(),
    );
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::ProfileViewer;
    dialogs.profile_target = "Alice".into();
    let mut profiles = crate::profile::cache::ProfileCache::default();
    profiles.insert(fchat_protocol::CharacterProfile {
        id: 1,
        name: "Alice".into(),
        description: "[b]Hello[/b]".into(),
        ..Default::default()
    });
    for tab in 0..=4 {
        dialogs.profile_tab = tab;
        let _ = ctx.run(Default::default(), |ctx| {
            crate::profile::viewer::show(
                ctx,
                &mut dialogs,
                None,
                &mut Default::default(),
                &palette,
                &mut images,
                &profiles,
                &HashSet::new(),
                None,
                &mut HashSet::new(),
                &mut vec![],
            )
        });
        assert_eq!(dialogs.profile_tab, if tab >= 3 { 0 } else { tab });
        assert_eq!(dialogs.active, ActiveModal::ProfileViewer);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn confirmation_buttons_keep_the_frame_inset_when_text_wraps() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::ConfirmCloseTab;
    dialogs.pending_close_tab = Some((42, "A character with a long display name".into()));
    for width in [900., 350., 900.] {
        let mut render = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.),
                    )),
                    predicted_dt: 0.5,
                    ..Default::default()
                },
                |ctx| confirmation::show(ctx, &mut dialogs, None, &palette, &mut vec![]),
            )
        };
        render();
        let output = render();
        let bottom = |fill| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.fill == fill => Some(rect.rect.bottom()),
                    _ => None,
                })
                .expect("dialog and confirm button should be painted")
        };
        let gap = bottom(palette.body_bg) - bottom(palette.danger);
        assert!(
            (13.0..=17.0).contains(&gap),
            "bottom gap at width {width} was {gap}"
        );
    }
}

#[test]
fn public_friends_load_once_and_render_only_visible_clickable_icons() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.path().into(),
    );
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::ProfileViewer;
    dialogs.profile_target = "Alice".into();
    let mut profiles = crate::profile::cache::ProfileCache::default();
    profiles.insert(fchat_protocol::CharacterProfile {
        id: 42,
        name: "Alice".into(),
        show_friends: true,
        guestbook_enabled: true,
        ..Default::default()
    });
    let mut frame = |dialogs: &mut ModalStates, actions: &mut Vec<ModalAction>, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960., 640.),
                )),
                events,
                predicted_dt: 0.2,
                ..Default::default()
            },
            |ctx| {
                crate::profile::viewer::show(
                    ctx,
                    dialogs,
                    None,
                    &mut Default::default(),
                    &palette,
                    &mut images,
                    &profiles,
                    &HashSet::new(),
                    None,
                    &mut HashSet::new(),
                    actions,
                )
            },
        )
    };
    let mut actions = vec![];
    frame(&mut dialogs, &mut actions, vec![]);
    let output = frame(&mut dialogs, &mut actions, vec![]);
    let tab = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "Friends" => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("public Friends tab");
    assert!(actions.is_empty());
    let button = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: Default::default(),
            },
        ]
    };
    frame(&mut dialogs, &mut actions, button(tab, true));
    frame(&mut dialogs, &mut actions, button(tab, false));
    frame(&mut dialogs, &mut actions, vec![]);
    let [ModalAction::FetchProfileFriends {
        character_id: 42,
        request_id,
    }] = actions.as_slice()
    else {
        panic!("expected one request, got {actions:?}")
    };
    dialogs.profile_friends.complete(
        *request_id,
        Ok((0..1000).map(|i| format!("Friend {i}")).collect()),
    );
    actions.clear();
    let grid = frame(&mut dialogs, &mut actions, vec![]);
    assert!(!grid.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.text().starts_with("Friend "))));
    let first = grid
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Rect(r)
                if r.fill == palette.sidebar_bg
                    && r.rect.width() == r.rect.height()
                    && (64.0..=80.0).contains(&r.rect.width()) =>
            {
                Some(r.rect.center())
            }
            _ => None,
        })
        .expect("avatar slot");
    frame(&mut dialogs, &mut actions, button(first, true));
    frame(&mut dialogs, &mut actions, button(first, false));
    assert!(matches!(actions.as_slice(),[ModalAction::OpenProfile(name)] if name=="Friend 0"));
    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    assert!((2..100).contains(&images.memory_stats().pending_fetches));
}

mod bookmarks;
mod layout;
