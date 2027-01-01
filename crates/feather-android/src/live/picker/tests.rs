use super::*;
use crate::live::SharedSessions;
use egui::{Context, Event, FullOutput, Pos2, Rect};
use fchat_storage::{sync_pins::PinsSnapshot, SettingsStore};

const PAIR: &str = "[eicon]a[/eicon][eicon]b[/eicon]";

#[test]
fn unicode_selection_limits_and_mosaic_append_preserve_drafts() {
    let p = Picker::open(PickerTarget::Chat("pm".into()), "2:5\n🪶cat!").unwrap();
    let mut text = p.original.clone();
    assert_eq!(p.insert(&Item::Icon("fox".into()), &mut text, 50000), Ok(20));
    assert_eq!(text, "🪶[eicon]fox[/eicon]!");
    assert!(p.insert(&Item::Icon("dog".into()), &mut text, 50000).is_err());
    assert!(Picker::open(PickerTarget::Status, "1:2\n🪶").is_none());
    let mut text = String::new();
    let p = Picker::open(PickerTarget::Status, "0:0\n").unwrap();
    p.insert(&Item::Mosaic(PAIR.into()), &mut text, 50000)
        .unwrap();
    assert_eq!(text, format!("\n{PAIR}"));
    let mut text = "a".repeat(250);
    let p = Picker::open(PickerTarget::Status, &format!("0:0\n{text}")).unwrap();
    assert!(p.insert(&Item::Icon("fox".into()), &mut text, 50000).is_err());
    assert_eq!(text.len(), 250);
}

#[test]
fn category_and_mosaic_edits_propagate_to_open_sessions_and_sync() {
    let dir = tempfile::tempdir().unwrap();
    let mut shared = SharedSessions::default();
    let store = SettingsStore::new(dir.path());
    let general = GeneralSettings {
        pinned_characters: vec!["Nova".into()],
        ..Default::default()
    };
    store.save_general(&general).unwrap();
    let mut alice = shared.create(dir.path(), "demo".into(), String::new(), "Alice".into());
    let mut nova = shared.create(dir.path(), "demo".into(), String::new(), "Nova".into());
    let mut general = general;
    let mut picker = Picker {
        edit: Some(true),
        text: PAIR.into(),
        ..Default::default()
    };
    picker.save_text(&mut alice.library, &mut general);
    picker.edit = Some(false);
    picker.text = "Animals".into();
    picker.save_text(&mut alice.library, &mut general);
    let saved = store.try_load_general().unwrap();
    assert_eq!(saved.eicon_categories[0].mosaics, [PAIR]);
    assert_eq!(saved.pinned_characters, ["Nova"]);
    assert_eq!(PinsSnapshot::read(&store).unwrap().eicon_mosaics, [PAIR]);
    nova.library
        .refresh(&mut nova.session.lock().unwrap().settings);
    assert_eq!(
        nova.session.lock().unwrap().settings.eicon_categories[0].name,
        "Animals"
    );
}

fn frame(
    ctx: &Context,
    live: &mut Live,
    w: f32,
    events: Vec<Event>,
) -> (FullOutput, Option<Field>) {
    let mut field = None;
    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 780.))),
            events,
            ..Default::default()
        },
        |ctx| field = live.show(ctx),
    );
    (out, field)
}
fn tap(ctx: &Context, live: &mut Live, w: f32, pos: Pos2) {
    for pressed in [true, false] {
        frame(
            ctx,
            live,
            w,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}
fn find(out: &FullOutput, name: &str) -> Pos2 {
    out.shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == name => Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {name}"))
}

#[test]
fn phone_and_tablet_picker_favorite_category_and_insert() {
    for w in [360., 1024.] {
        let dir = tempfile::tempdir().unwrap();
        let mut live = Live::new(dir.path(), "demo".into(), String::new(), "Alice".into());
        live.finish(Prompt::Private, "SBob");
        live.session.lock().unwrap().chat.status = fchat_core::ConnectionStatus::Connected;
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let prompt = frame(&ctx, &mut live, w, vec![]).1.unwrap().prompt;
        live.finish(prompt, "E2:5\n🪶cat!");
        let (out, field) = frame(&ctx, &mut live, w, vec![]);
        assert!(matches!(field.unwrap().prompt, Prompt::IconSearch(_)));
        tap(&ctx, &mut live, w, find(&out, "•••"));
        for name in [
            "Favorite for Alice",
            "Pin for all characters",
            "+ Create category and pin",
        ] {
            let out = frame(&ctx, &mut live, w, vec![]).0;
            tap(&ctx, &mut live, w, find(&out, name));
        }
        let edit = frame(&ctx, &mut live, w, vec![]).1.unwrap().prompt;
        live.finish(edit, "SPets");
        let store = SettingsStore::new(dir.path());
        assert_eq!(store.load_character("Alice").favorite_eicons, ["cat"]);
        assert_eq!(store.load_general().pinned_eicons, ["cat"]);
        assert_eq!(store.load_general().eicon_categories[0].eicons, ["cat"]);
        let out = frame(&ctx, &mut live, w, vec![]).0;
        tap(&ctx, &mut live, w, find(&out, "Insert"));
        let editor = frame(&ctx, &mut live, w, vec![]).1.unwrap();
        assert_eq!(editor.prompt.fields().2, "🪶[eicon]cat[/eicon]!");
        assert_eq!(editor.choice.unwrap().1, 20);
        assert_eq!(store.load_character("Alice").recent_eicons, ["cat"]);
    }
}

#[test]
fn status_picker_stays_local_and_never_submits() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "demo".into(), String::new(), "Alice".into());
    live.screen = Screen::Status;
    live.finish(Prompt::StatusMessage(String::new()), "E3:3\nhi ");
    live.picker.as_mut().unwrap().pending = Some(Item::Icon("wave".into()));
    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    frame(&ctx, &mut live, 380., vec![]);
    assert_eq!(live.status_editor.message, "hi [eicon]wave[/eicon]");
    assert!(live.session.lock().unwrap().chat.own_status_msg.is_empty());
}

#[test]
fn change_tabs_after_search_and_save_a_mosaic_on_phone() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "demo".into(), String::new(), "Alice".into());
    live.finish(Prompt::Private, "SBob");
    live.session.lock().unwrap().chat.status = fchat_core::ConnectionStatus::Connected;
    let ctx = Context::default();
    crate::rich::install_fonts(&ctx);
    let w = 360.;
    let prompt = frame(&ctx, &mut live, w, vec![]).1.unwrap().prompt;
    live.finish(prompt, "E0:3\ncat");
    for label in ["Mosaics", "+ Mosaic"] {
        let out = frame(&ctx, &mut live, w, vec![]).0;
        let pos = find(&out, label);
        assert!(pos.x < w, "off-screen {label}");
        tap(&ctx, &mut live, w, pos);
        assert!(live.picker.as_ref().unwrap().query.is_empty());
    }
    let prompt = frame(&ctx, &mut live, w, vec![]).1.unwrap().prompt;
    live.finish(prompt, &format!("S{PAIR}"));
    assert_eq!(
        SettingsStore::new(dir.path()).load_general().eicon_mosaics,
        [PAIR]
    );
    let out = frame(&ctx, &mut live, w, vec![]).0;
    tap(&ctx, &mut live, w, find(&out, "Insert"));
    let editor = frame(&ctx, &mut live, w, vec![]).1.unwrap();
    assert_eq!(editor.prompt.fields().2, format!("cat\n{PAIR}"));
}
