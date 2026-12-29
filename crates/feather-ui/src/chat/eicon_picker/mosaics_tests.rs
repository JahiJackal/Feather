use super::*;
use crate::chat::eicon_picker::show_eicon_picker;
use crate::modals::{ActiveModal, ModalAction, ModalStates};
use fchat_storage::ThemeKind;

fn collect_cards(shape: &egui::Shape, out: &mut Vec<Rect>) {
    match shape {
        egui::Shape::Rect(r) if (r.rect.height() - CARD_HEIGHT).abs() < 0.5 => {
            out.push(r.rect);
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_cards(s, out);
            }
        }
        _ => {}
    }
}

fn find_card_rects(output: &egui::FullOutput) -> Vec<Rect> {
    let mut rects = Vec::new();
    for s in &output.shapes {
        collect_cards(&s.shape, &mut rects);
    }
    rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
    rects.dedup_by(|a, b| (a.left() - b.left()).abs() < 1.0);
    rects
}

#[test]
fn saving_again_deduplicates_without_losing_orientation() {
    let mut settings = GeneralSettings::default();
    let row = "[eicon]a[/eicon][eicon]b[/eicon]";
    save_mosaic(&mut settings, row.into());
    save_mosaic(&mut settings, row.to_uppercase());
    save_mosaic(&mut settings, row.replace("][", "]\n["));
    assert_eq!(settings.eicon_mosaics.len(), 2);
}

#[test]
fn matches_query_searches_eicon_names_and_ignores_wrapper_tags() {
    let mary =
        "[eicon]mary00[/eicon][eicon]mary01[/eicon]\n[eicon]mary10[/eicon][eicon]mary11[/eicon]";
    let cats = "[eicon]cat_hat[/eicon][eicon]smile[/eicon]";

    assert!(matches_query(mary, ""));
    assert!(matches_query(mary, "   "));
    assert!(matches_query(mary, "mary"));
    assert!(matches_query(mary, "MARY01"));
    assert!(matches_query(mary, "mary00 mary11"));
    assert!(!matches_query(mary, "mary00 cat"));
    assert!(!matches_query(mary, "eicon"));
    assert!(matches_query(mary, "[eicon]mary00"));

    assert!(matches_query(cats, "cat smile"));
    assert!(!matches_query(cats, "mary"));
}

#[test]
fn reorder_mosaic_moves_before_and_after_and_ignores_noops() {
    let mut list: Vec<String> = ["a", "b", "c", "d"].into_iter().map(String::from).collect();
    // Move index 3 ("d") before index 1 ("b") -> ["a", "d", "b", "c"]
    assert!(reorder_mosaic(&mut list, 3, 1, false));
    assert_eq!(list, vec!["a", "d", "b", "c"]);

    // Move index 0 ("a") after index 2 ("b") -> ["d", "b", "a", "c"]
    assert!(reorder_mosaic(&mut list, 0, 2, true));
    assert_eq!(list, vec!["d", "b", "a", "c"]);

    // Dropping index 1 ("b") right after index 0 ("d") is a no-op
    assert!(!reorder_mosaic(&mut list, 1, 0, true));
    // Dropping index 0 ("d") right before index 1 ("b") is a no-op
    assert!(!reorder_mosaic(&mut list, 0, 1, false));
    // Dropping onto self or out of bounds is a no-op
    assert!(!reorder_mosaic(&mut list, 2, 2, false));
    assert!(!reorder_mosaic(&mut list, 9, 0, false));
    assert_eq!(list, vec!["d", "b", "a", "c"]);
}

#[test]
fn dragging_mosaic_card_reorders_without_inserting() {
    let ctx = Context::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(format!("feather-mosaic-reorder-{}", uuid::Uuid::new_v4()));
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.clone(),
    );
    let m0 = "[eicon]alpha0[/eicon][eicon]alpha1[/eicon]".to_string();
    let m1 = "[eicon]beta0[/eicon][eicon]beta1[/eicon]".to_string();
    let m2 = "[eicon]gamma0[/eicon][eicon]gamma1[/eicon]".to_string();
    let mut general = GeneralSettings::default();
    general.eicon_mosaics = vec![m0.clone(), m1.clone(), m2.clone()];

    let mut modals = ModalStates::default();
    modals.active = ActiveModal::EIconPicker;
    modals.eicon_mosaics_tab = true;
    modals.return_to_modal = Some(ActiveModal::StatusSwitcher);
    let mut actions = Vec::new();
    let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 600.0));

    let mut run = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            show_eicon_picker(
                ctx,
                &mut modals,
                None,
                &mut general,
                &palette,
                &mut images,
                &Default::default(),
                false,
                &mut actions,
            );
        })
    };

    let _ = run(vec![]);
    let output = run(vec![]);
    let card_rects = find_card_rects(&output);
    assert_eq!(card_rects.len(), 3, "expected 3 mosaic card rects");

    let from = card_rects[0].center();
    let to = egui::pos2(card_rects[2].right() - 10.0, card_rects[2].center().y);

    run(vec![
        egui::Event::PointerMoved(from),
        egui::Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ]);
    run(vec![egui::Event::PointerMoved(to)]);
    run(vec![egui::Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }]);

    assert_eq!(general.eicon_mosaics, vec![m1, m2, m0]);
    assert!(actions
        .iter()
        .any(|a| matches!(a, ModalAction::SaveGeneralSettings)));
    assert!(modals.status_msg_draft.is_empty());
    assert_eq!(modals.active, ActiveModal::EIconPicker);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn searching_mosaics_filters_grid_and_clicks_insert_matched_item() {
    let ctx = Context::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(format!("feather-mosaic-search-{}", uuid::Uuid::new_v4()));
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.clone(),
    );
    let m0 = "[eicon]alpha0[/eicon][eicon]alpha1[/eicon]".to_string();
    let m1 = "[eicon]beta0[/eicon][eicon]beta1[/eicon]".to_string();
    let m2 = "[eicon]gamma0[/eicon][eicon]gamma1[/eicon]".to_string();
    let mut general = GeneralSettings::default();
    general.eicon_mosaics = vec![m0, m1.clone(), m2];

    let mut modals = ModalStates::default();
    modals.active = ActiveModal::EIconPicker;
    modals.eicon_mosaics_tab = true;
    modals.mosaic_query = "beta".into();
    modals.return_to_modal = Some(ActiveModal::StatusSwitcher);
    let mut actions = Vec::new();
    let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 600.0));

    let mut run = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            show_eicon_picker(
                ctx,
                &mut modals,
                None,
                &mut general,
                &palette,
                &mut images,
                &Default::default(),
                false,
                &mut actions,
            );
        })
    };

    let _ = run(vec![]);
    let output = run(vec![]);
    let card_rects = find_card_rects(&output);
    assert_eq!(
        card_rects.len(),
        1,
        "expected only the matching mosaic card"
    );

    let pos = card_rects[0].center();
    run(vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ]);
    run(vec![egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }]);

    assert_eq!(modals.status_msg_draft, format!("\n{m1}"));
    assert_eq!(modals.active, ActiveModal::StatusSwitcher);
    let _ = std::fs::remove_dir_all(dir);
}

fn find_label(output: &egui::FullOutput, name: &str) -> Option<egui::Pos2> {
    output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == name => Some(t.pos + t.galley.size() * 0.5),
        _ => None,
    })
}

fn click_events(pos: egui::Pos2, button: PointerButton) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button,
            pressed: true,
            modifiers: Default::default(),
        },
        egui::Event::PointerButton {
            pos,
            button,
            pressed: false,
            modifiers: Default::default(),
        },
    ]
}

#[test]
fn right_click_creates_category_and_tab_filters_to_pinned_mosaic() {
    let ctx = Context::default();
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
    let mut general = GeneralSettings::default();
    let code = "[eicon]cat[/eicon][eicon]dog[/eicon]";
    general.eicon_mosaics = vec!["[eicon]a[/eicon][eicon]b[/eicon]".into(), code.into()];
    let mut modals = ModalStates::default();
    modals.active = ActiveModal::EIconPicker;
    modals.eicon_mosaics_tab = true;
    modals.return_to_modal = Some(ActiveModal::StatusSwitcher);
    let mut actions = Vec::new();
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800., 600.))),
                events,
                ..Default::default()
            },
            |ctx| {
                show_eicon_picker(
                    ctx,
                    &mut modals,
                    None,
                    &mut general,
                    &palette,
                    &mut images,
                    &Default::default(),
                    false,
                    &mut actions,
                )
            },
        )
    };
    frame(vec![]);
    let initial = frame(vec![]);
    assert!(find_label(&initial, "All 2").is_none());
    frame(click_events(
        find_card_rects(&initial)[1].center(),
        PointerButton::Secondary,
    ));
    let menu = frame(vec![]);
    frame(click_events(
        find_label(&menu, "Pin to category...").unwrap(),
        PointerButton::Primary,
    ));
    frame(vec![]);
    let dialog = frame(vec![egui::Event::Text(" Pets ".into())]);
    frame(click_events(
        find_label(&dialog, "Create & pin").unwrap(),
        PointerButton::Primary,
    ));
    let dialog = frame(vec![]);
    frame(click_events(
        find_label(&dialog, "Done").unwrap(),
        PointerButton::Primary,
    ));
    let picker = frame(vec![]);
    let all = find_label(&picker, "All 2").unwrap();
    let pets = find_label(&picker, "Pets 1").unwrap();
    assert!((find_label(&picker, "Search").unwrap().x - 400.).abs() < 1.);
    assert!(find_label(&picker, "Search").unwrap().y < all.y);
    assert!(all.y < find_card_rects(&picker)[0].top());
    assert!(((all.x + pets.x) / 2. - 400.).abs() < 6.);
    frame(click_events(
        find_label(&picker, "Pets 1").unwrap(),
        PointerButton::Primary,
    ));
    let category = frame(vec![]);
    assert_eq!(find_card_rects(&category).len(), 1);
    // Only the other mosaic contains "b". A blank result would mean search is still scoped.
    let results = frame(vec![egui::Event::Text("b".into())]);
    assert!((find_label(&results, "b").unwrap().x - 400.).abs() < 1.);
    assert_eq!(find_card_rects(&results).len(), 1);
    frame(click_events(
        find_label(&results, "×").unwrap(),
        PointerButton::Primary,
    ));
    let cards = find_card_rects(&frame(vec![]));
    assert_eq!(cards.len(), 1);
    frame(click_events(cards[0].center(), PointerButton::Primary));
    assert_eq!(modals.status_msg_draft, format!("\n{code}"));
    assert!(general.eicon_categories[0].mosaics.contains(code));
    assert!(actions
        .iter()
        .any(|a| matches!(a, ModalAction::SaveGeneralSettings)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pinning_mosaic_to_category_preserves_scroll_position() {
    let ctx = Context::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(format!("feather-mosaic-scroll-{}", uuid::Uuid::new_v4()));
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.clone(),
    );
    let mut general = GeneralSettings::default();
    general.eicon_mosaics = (0..40)
        .map(|i| format!("[eicon]m{i:02}a[/eicon][eicon]m{i:02}b[/eicon]"))
        .collect();
    general.eicon_categories = ["Pets", "Favorites"]
        .map(|name| fchat_storage::EiconCategory {
            name: name.into(),
            ..Default::default()
        })
        .into();
    let mut modals = ModalStates::default();
    modals.active = ActiveModal::EIconPicker;
    modals.eicon_mosaics_tab = true;
    let mut actions = Vec::new();
    let mut time = 0.0;
    let mut frame =
        |modals: &mut ModalStates, general: &mut GeneralSettings, events: Vec<egui::Event>| {
            time += 0.1;
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800., 600.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    show_eicon_picker(
                        ctx,
                        modals,
                        None,
                        general,
                        &palette,
                        &mut images,
                        &Default::default(),
                        false,
                        &mut actions,
                    )
                },
            )
        };

    frame(&mut modals, &mut general, vec![]);
    let initial = frame(&mut modals, &mut general, vec![]);
    let card_pos = find_card_rects(&initial)[0].center();

    // Scroll down several rows and let egui's smooth scroll settle.
    frame(
        &mut modals,
        &mut general,
        vec![
            egui::Event::PointerMoved(card_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -450.0),
                modifiers: Default::default(),
            },
        ],
    );
    let mut scrolled = frame(&mut modals, &mut general, vec![]);
    for _ in 0..10 {
        scrolled = frame(&mut modals, &mut general, vec![]);
    }
    let target_pos = find_card_rects(&scrolled)[0].center();

    let mut pin_and_close = |modals: &mut ModalStates,
                             general: &mut GeneralSettings,
                             category: &str,
                             use_done: bool| {
        frame(
            modals,
            general,
            click_events(target_pos, PointerButton::Secondary),
        );
        let menu = frame(modals, general, vec![]);
        frame(
            modals,
            general,
            click_events(
                find_label(&menu, "Pin to category...").unwrap(),
                PointerButton::Primary,
            ),
        );
        let dialog = frame(modals, general, vec![]);
        frame(
            modals,
            general,
            click_events(find_label(&dialog, category).unwrap(), PointerButton::Primary),
        );
        if use_done {
            let dialog = frame(modals, general, vec![]);
            frame(
                modals,
                general,
                click_events(find_label(&dialog, "Done").unwrap(), PointerButton::Primary),
            );
        } else {
            // Same path as pressing Escape in modals::dismiss_topmost.
            assert!(modals.eicon_categories.close_dialog());
            modals.eicon_focus_pending = true;
        }
        frame(modals, general, vec![]);
        frame(modals, general, vec![]);
    };

    // Right-click a scrolled card, pin it to "Pets", and close with Done.
    pin_and_close(&mut modals, &mut general, "Pets", true);
    let first_pinned = general.eicon_categories[0]
        .mosaics
        .iter()
        .next()
        .expect("mosaic should be pinned to Pets")
        .clone();
    assert_ne!(
        first_pinned, general.eicon_mosaics[0],
        "scroll wheel should have moved past the top row"
    );

    // Right-click the exact same screen position again, pin to "Favorites", and close via Escape.
    pin_and_close(&mut modals, &mut general, "Favorites", false);

    let second_pinned = general.eicon_categories[1]
        .mosaics
        .iter()
        .next()
        .expect("mosaic should be pinned to Favorites")
        .clone();
    assert_eq!(
        second_pinned, first_pinned,
        "scroll position should not move after pinning a mosaic to a category"
    );
    let _ = std::fs::remove_dir_all(dir);
}
