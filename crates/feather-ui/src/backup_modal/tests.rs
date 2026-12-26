use super::*;
use std::sync::Arc;

fn click_welcome(label: &str) -> (ModalStates, Vec<ModalAction>) {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let mut general = GeneralSettings::default();
    palette.apply_to_egui(&ctx, general.font_size);
    let mut modals = ModalStates::default();
    modals.active = ActiveModal::ImportBackup;
    modals.backup_inventory_loaded = true;
    modals.horizon.welcome = true;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Example/settings");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("pinned"), r#"{"channels":["Example"]}"#).unwrap();
    modals.horizon.sources.push(Arc::new(
        fchat_storage::inspect_horizon_folder(dir.path()).unwrap(),
    ));
    let mut actions = Vec::new();
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(720., 480.),
                )),
                events,
                ..Default::default()
            },
            |ctx| show_backup_center_modal(ctx, &mut modals, &mut general, &palette, &mut actions),
        )
    };
    frame(vec![]);
    let output = frame(vec![]);
    let pos = output
        .shapes
        .iter()
        .find_map(|shape| {
            if let egui::Shape::Text(t) = &shape.shape {
                if t.galley.text() == label {
                    let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                    assert!(shape.clip_rect.contains_rect(rect), "clipped {label}");
                    return Some(rect.center());
                }
            }
            None
        })
        .unwrap_or_else(|| panic!("missing {label}"));
    frame(vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }]);
    }
    (modals, actions)
}

#[test]
fn welcome_import_is_one_click_and_skipping_does_not_copy() {
    let (_, actions) = click_welcome("Import from Horizon");
    assert!(matches!(actions.as_slice(), [ModalAction::ImportHorizon]));
    let (state, actions) = click_welcome("Not now");
    assert!(actions.is_empty());
    assert_eq!(state.active, ActiveModal::None);
    assert!(!state.horizon.welcome);
}
