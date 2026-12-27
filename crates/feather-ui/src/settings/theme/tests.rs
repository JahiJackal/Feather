use super::*;
use crate::theme::custom::{export, import};
use fchat_storage::SettingsStore;

#[test]
fn all_presets_roundtrip_including_translucent_backgrounds() {
    for base in ThemeKind::ALL {
        let mut settings = GeneralSettings {
            theme: base,
            account: "private-account".into(),
            ..Default::default()
        };
        let before = ThemePalette::for_settings(&settings);
        let json = export(&settings).unwrap();
        assert!(!json.contains("private-account"));
        let copy = import(json.as_bytes()).unwrap();
        assert_eq!(copy.colors.len(), 19);
        settings.add_theme(copy);
        assert_eq!(ThemePalette::for_settings(&settings), before);
    }
}

#[test]
fn edits_and_imports_keep_builtins_and_existing_themes_intact_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(dir.path());
    let mut settings = GeneralSettings::default();
    let original = ThemePalette::for_settings(&settings);
    settings
        .edit_theme()
        .colors
        .insert("accent".into(), [1, 2, 3, 255]);
    settings
        .edit_theme()
        .colors
        .insert("ad_bg".into(), [45, 65, 85, 6]);
    let json = export(&settings).unwrap();
    assert!(json.contains("#2D415506"));
    settings.add_theme(import(json.as_bytes()).unwrap());
    assert_ne!(
        settings.custom_themes[0].name,
        settings.custom_themes[1].name
    );
    settings.edit_theme().colors.remove("accent");
    assert_eq!(
        ThemePalette::for_settings(&settings).accent,
        original.accent
    );
    store.save_general(&settings).unwrap();
    let mut restored = store.load_general();
    assert_eq!(restored, settings);
    restored.remove_active_theme();
    assert_eq!(ThemePalette::for_settings(&restored), original);
    restored.select_custom_theme(0);
    assert_eq!(
        ThemePalette::for_settings(&restored).accent,
        Color32::from_rgb(1, 2, 3)
    );
    restored.select_builtin_theme(settings.theme);
    assert_eq!(ThemePalette::for_settings(&restored), original);
}

#[test]
fn invalid_or_cancelled_import_does_not_replace_the_active_theme() {
    let mut editor = ThemeEditor::default();
    let mut settings = GeneralSettings::default();
    settings.edit_theme().name = "My palette".into();
    let before = settings.clone();
    for bad in [
        "{}",
        "not json",
        r##"{"version":2,"name":"bad","base":"Dark","colors":{"accent":"#fefefe"}}"##,
        r##"{"version":1,"name":"bad","base":"Dark","colors":{"accent":"#01020304"}}"##,
        r##"{"version":1,"name":"bad","base":"Dark","colors":{"body_bg":"#😊12"}}"##,
        r##"{"version":1,"name":"bad","base":"Dark","colors":{"unknown":"#ffffff"}}"##,
    ] {
        editor.imported(&mut settings, Some(import(bad.as_bytes())));
        assert!(matches!(editor.status, Some(Err(_))));
        assert_eq!(settings, before);
    }
    editor.imported(&mut settings, None);
    assert_eq!(settings, before);
}

#[test]
fn theme_controls_fit_and_editing_hex_creates_a_copy() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let mut editor = ThemeEditor::default();
    let mut settings = GeneralSettings::default();
    let initial = hex(ThemePalette::for_settings(&settings)
        .body_bg
        .to_srgba_unmultiplied());
    let mut actions = Vec::new();
    let mut frame = |width, events| {
        let palette = ThemePalette::for_settings(&settings);
        palette.apply_to_egui(&ctx, settings.font_size);
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 1050.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let available = ui.available_width();
                    render(ui, &mut editor, &mut settings, &mut actions);
                    assert!(
                        ui.min_rect().width() <= available + 1.,
                        "{} > {}",
                        ui.min_rect().width(),
                        available
                    );
                });
            },
        )
    };
    for w in [510., 536., 690.] {
        frame(w, vec![]);
    }
    let find = |output: &egui::FullOutput, label: &str| {
        output
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    if t.galley.text() == label {
                        let pos = t.pos + t.galley.size() * 0.5;
                        assert!(s.clip_rect.contains(pos), "clipped {label}");
                        return Some(pos);
                    }
                }
                None
            })
            .unwrap_or_else(|| panic!("missing {label}"))
    };
    let mut click = |label: &str| {
        let pos = find(&frame(690., vec![]), label);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(690., vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(690., vec![button(false)]);
    };
    click(&initial);
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    frame(
        690.,
        vec![
            key(egui::Key::A, egui::Modifiers::COMMAND),
            egui::Event::Text("#123456".into()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    frame(690., vec![]);
    assert_eq!(settings.custom_themes.len(), 1);
    assert_eq!(
        ThemePalette::for_settings(&settings).body_bg,
        Color32::from_rgb(0x12, 0x34, 0x56)
    );
}
