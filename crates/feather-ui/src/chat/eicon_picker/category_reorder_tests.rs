use super::show_eicon_picker;
use crate::media::ImageCache;
use crate::modals::{ActiveModal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{Context, Event, PointerButton, Pos2, Rect, Vec2};
use fchat_storage::{EiconCategory, GeneralSettings, ThemeKind};

fn find_label(output: &egui::FullOutput, text: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing label {text:?}"))
}

fn collect_rects(shape: &egui::Shape, predicate: &impl Fn(&Rect) -> bool, out: &mut Vec<Rect>) {
    match shape {
        egui::Shape::Rect(r) if predicate(&r.rect) => out.push(r.rect),
        egui::Shape::Vec(v) => {
            for s in v {
                collect_rects(s, predicate, out);
            }
        }
        _ => {}
    }
}

fn find_row_rects(output: &egui::FullOutput, predicate: impl Fn(&Rect) -> bool) -> Vec<Rect> {
    let mut rects = Vec::new();
    for s in &output.shapes {
        collect_rects(&s.shape, &predicate, &mut rects);
    }
    rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
    rects.dedup_by(|a, b| (a.left() - b.left()).abs() < 1.0);
    rects
}

fn click(pos: Pos2) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        },
    ]
}

#[test]
fn dragging_mixed_eicons_inside_category_reorders_category_only() {
    let ctx = Context::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(format!(
        "feather-cat-eicon-reorder-{}",
        uuid::Uuid::new_v4()
    ));
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.clone(),
    );
    let mut session = crate::bbcode::editor::completion::test_session(&dir);
    // Mix a character-pinned eicon, a global-pinned eicon, and a category-only eicon.
    session.char_settings.favorite_eicons = vec!["alpha".into()];
    let mut general = GeneralSettings::default();
    general.pinned_eicons = vec!["beta".into()];
    general.eicon_categories = vec![EiconCategory {
        name: "Pets".into(),
        eicons: vec!["alpha".into(), "beta".into(), "gamma".into()],
        mosaics: vec![],
    }];

    let mut modals = ModalStates::default();
    modals.active = ActiveModal::EIconPicker;
    modals.return_to_modal = Some(ActiveModal::StatusSwitcher);
    let mut actions = Vec::new();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));

    let mut run = |events: Vec<Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                show_eicon_picker(
                    ctx,
                    &mut modals,
                    Some(&mut session),
                    &mut general,
                    &palette,
                    &mut images,
                    &Default::default(),
                    false,
                    &mut actions,
                );
            },
        )
    };

    let _ = run(vec![]);
    let tabs = run(vec![]);
    let pets_tab = find_label(&tabs, "Pets 3");
    let _ = run(click(pets_tab));
    let output = run(vec![]);

    let tile_rects = find_row_rects(&output, |r| {
        (r.width() - 50.0).abs() < 0.5 && (r.height() - 50.0).abs() < 0.5
    });
    assert_eq!(tile_rects.len(), 3, "expected 3 category eicon tiles");

    let from = tile_rects[0].center();
    let to = egui::pos2(tile_rects[2].right() - 8.0, tile_rects[2].center().y);
    run(vec![
        Event::PointerMoved(from),
        Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ]);
    run(vec![Event::PointerMoved(to)]);
    run(vec![Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }]);

    assert_eq!(
        general.eicon_categories[0].eicons,
        vec!["beta", "gamma", "alpha"]
    );
    assert_eq!(session.char_settings.favorite_eicons, vec!["alpha"]);
    assert_eq!(general.pinned_eicons, vec!["beta"]);
    assert!(actions
        .iter()
        .any(|a| matches!(a, ModalAction::SaveGeneralSettings)));
    assert!(modals.status_msg_draft.is_empty());
    assert_eq!(modals.active, ActiveModal::EIconPicker);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn dragging_mosaics_inside_category_reorders_category_independently_of_all() {
    let ctx = Context::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(format!(
        "feather-cat-mosaic-reorder-{}",
        uuid::Uuid::new_v4()
    ));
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
    general.eicon_categories = vec![EiconCategory {
        name: "Scenes".into(),
        eicons: vec![],
        mosaics: vec![m2.clone(), m0.clone(), m1.clone()],
    }];

    let mut modals = ModalStates::default();
    modals.active = ActiveModal::EIconPicker;
    modals.eicon_mosaics_tab = true;
    modals.return_to_modal = Some(ActiveModal::StatusSwitcher);
    let mut actions = Vec::new();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));

    let mut run = |modals: &mut ModalStates,
                   general: &mut GeneralSettings,
                   actions: &mut Vec<ModalAction>,
                   events: Vec<Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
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
                    actions,
                );
            },
        )
    };

    let _ = run(&mut modals, &mut general, &mut actions, vec![]);
    let tabs = run(&mut modals, &mut general, &mut actions, vec![]);
    let scenes_tab = find_label(&tabs, "Scenes 3");
    let _ = run(&mut modals, &mut general, &mut actions, click(scenes_tab));
    let output = run(&mut modals, &mut general, &mut actions, vec![]);

    let cards = find_row_rects(&output, |r| (r.height() - 132.0).abs() < 0.5);
    assert_eq!(cards.len(), 3, "expected 3 category mosaic cards");

    // Drag card 2 (m1) before card 0 (m2) -> [m1, m2, m0].
    let from = cards[2].center();
    let to = egui::pos2(cards[0].left() + 8.0, cards[0].center().y);
    run(
        &mut modals,
        &mut general,
        &mut actions,
        vec![
            Event::PointerMoved(from),
            Event::PointerButton {
                pos: from,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ],
    );
    run(
        &mut modals,
        &mut general,
        &mut actions,
        vec![Event::PointerMoved(to)],
    );
    run(
        &mut modals,
        &mut general,
        &mut actions,
        vec![Event::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }],
    );

    assert_eq!(
        general.eicon_categories[0].mosaics,
        vec![m1.clone(), m2.clone(), m0.clone()]
    );
    // All-tab mosaic order must remain untouched.
    assert_eq!(general.eicon_mosaics, vec![m0, m1.clone(), m2]);
    assert!(actions
        .iter()
        .any(|a| matches!(a, ModalAction::SaveGeneralSettings)));
    assert!(modals.status_msg_draft.is_empty());

    // Clicking the first card in the category now inserts m1 (the new first mosaic).
    let after = run(&mut modals, &mut general, &mut actions, vec![]);
    let cards = find_row_rects(&after, |r| (r.height() - 132.0).abs() < 0.5);
    run(
        &mut modals,
        &mut general,
        &mut actions,
        click(cards[0].center()),
    );
    assert_eq!(modals.status_msg_draft, format!("\n{m1}"));
    let _ = std::fs::remove_dir_all(dir);
}
