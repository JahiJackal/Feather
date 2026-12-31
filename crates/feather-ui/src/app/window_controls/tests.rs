use super::{render_titlebar_menu_inner, TitleBarAction};
use crate::app::tools_menu::ToolChoice;
use crate::theme::ThemePalette;
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, Vec2};
use fchat_storage::GeneralSettings;

fn frame(ctx: &Context, events: Vec<Event>) -> (egui::FullOutput, Option<TitleBarAction>, Rect) {
    let mut action = None;
    let mut trigger_rect = Rect::NOTHING;
    let out = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            let palette = ThemePalette::for_settings(&GeneralSettings::default());
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let (action_inner, trigger) = render_titlebar_menu_inner(ui, &palette);
                    action = action_inner;
                    trigger_rect = trigger.rect;
                });
        },
    );
    (out, action, trigger_rect)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

fn click(ctx: &Context, pos: Pos2) -> Option<TitleBarAction> {
    frame(ctx, vec![Event::PointerMoved(pos)]);
    frame(ctx, vec![button(pos, true)]);
    frame(ctx, vec![button(pos, false)]).1
}

fn text_center(out: &egui::FullOutput, text: &str) -> Pos2 {
    out.shapes
        .iter()
        .find_map(|shape| {
            if let egui::Shape::Text(text_shape) = &shape.shape {
                if text_shape.galley.text() == text {
                    return Some(text_shape.pos + text_shape.galley.size() * 0.5);
                }
            }
            None
        })
        .unwrap_or_else(|| panic!("missing text {text}"))
}

fn open_menu(ctx: &Context) {
    let (_, _, trigger) = frame(ctx, vec![]);
    click(ctx, trigger.center());
}

fn context() -> Context {
    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    ctx
}

#[test]
fn menu_trigger_opens_and_settings_is_selectable() {
    let ctx = context();
    open_menu(&ctx);

    let (out, _, _) = frame(&ctx, vec![]);
    let settings = text_center(&out, "Settings");
    let action = click(&ctx, settings);
    assert!(matches!(action, Some(TitleBarAction::Settings)));
}

#[test]
fn tools_are_top_level_entries_and_return_the_chosen_tool() {
    let ctx = context();
    open_menu(&ctx);

    let (out, _, _) = frame(&ctx, vec![]);
    for label in [
        "Settings",
        "Manage Data",
        "Visualiser",
        "Eicon Studio",
        "BBCode Editor",
        "Profile Metadata",
        "Logs",
    ] {
        let _ = text_center(&out, label);
    }

    let visualiser = text_center(&out, "Visualiser");
    let action = click(&ctx, visualiser);
    assert!(matches!(
        action,
        Some(TitleBarAction::Tool(ToolChoice::Visualiser))
    ));
}
