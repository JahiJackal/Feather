use super::*;
use crate::bbcode_select::active_selection_bbcode;
use crate::media::ImageCache;
use crate::theme::ThemePalette;
use egui::{pos2, Event, PointerButton, Pos2};
use fchat_storage::ThemeKind;

#[test]
fn drag_across_four_icons_and_save_from_context_menu() {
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
    let text =
        "[eicon]mary00[/eicon][eicon]mary01[/eicon]\n[eicon]mary10[/eicon][eicon]mary11[/eicon]";
    let nodes = fchat_bbcode::BBCodeParser::chat().parse(text);
    let mut action = None;
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                events,
                predicted_dt: 0.2,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut rctx = BBCodeRenderCtx {
                        palette: &palette,
                        colorblind: Default::default(),
                        show_gender_markers: false,
                        animated_eicons: false,
                        base_font_size: 14.,
                        characters: &Default::default(),
                        images: &mut images,
                        revealed_spoilers: &mut Default::default(),
                        scope_id: "mosaic",
                        hover_preview_links: false,
                        allow_visualiser_embeds: false,
                        inlines: None,
                        underline_users: false,
                        pinned_eicons: &[],
                        char_pinned_eicons: &[],
                    };
                    if let Some(result) = crate::bbcode_render::render_bbcode(ui, &nodes, &mut rctx)
                    {
                        action = Some(result);
                    }
                });
            },
        )
    };
    let button = |pos: Pos2, button, pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            },
        ]
    };
    let start = pos2(16., 20.);
    let end = pos2(98., 90.);
    frame(vec![]);
    frame(button(start, PointerButton::Primary, true));
    frame(vec![Event::PointerMoved(end)]);
    frame(button(end, PointerButton::Primary, false));
    assert_eq!(
        active_selection_bbcode(&ctx, "mosaic").as_deref(),
        Some(text)
    );
    frame(button(end, PointerButton::Secondary, true));
    frame(button(end, PointerButton::Secondary, false));
    frame(vec![]);
    let output = frame(vec![]);
    let save = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == "Save as mosaic" => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("mosaic menu entry");
    frame(button(save, PointerButton::Primary, true));
    frame(button(save, PointerButton::Primary, false));
    assert!(matches!(action,Some(BBCodeAction::SaveMosaic(code)) if code==text));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn save_selected_draft_then_click_mosaics_tab_and_append_preview() {
    use crate::bbcode::editor::{eicon, Input};
    use crate::chat::eicon_picker::show_eicon_picker;
    use crate::modals::{ActiveModal, ModalStates};
    use crate::settings::preferences::Preferences;
    use egui::text::{CCursor, CCursorRange};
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
    let mut general = Preferences::new(Default::default());
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::StatusSwitcher;
    let code = "[eicon]a[/eicon][eicon]b[/eicon]";
    dialogs.status_msg_draft = format!("🌙{code}!");
    let id = dialogs.widget_id(eicon::STATUS_INPUT_ID);
    let mut state = egui::text_edit::TextEditState::default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(1),
        CCursor::new(code.len() + 1),
    )));
    state.store(&ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
    let mut frame = |dialogs: &mut ModalStates, events| {
        ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 700.))),
                predicted_dt: 0.2,
                ..Default::default()
            },
            |ctx| {
                if dialogs.active == ActiveModal::EIconPicker {
                    show_eicon_picker(
                        ctx,
                        dialogs,
                        None,
                        &mut general,
                        &palette,
                        &mut images,
                        &Default::default(),
                        false,
                        &mut vec![],
                    );
                } else {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        Input::Status.show(
                            ui,
                            id,
                            &mut dialogs.status_msg_draft,
                            &mut general,
                            &palette,
                        );
                    });
                }
            },
        )
    };
    let mut click = |dialogs: &mut ModalStates, pos, button| {
        frame(dialogs, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                dialogs,
                vec![Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
        frame(dialogs, vec![]);
        frame(dialogs, vec![])
    };
    let label = |output: &egui::FullOutput, name: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == name => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    let output = click(&mut dialogs, pos2(40., 19.), PointerButton::Secondary);
    click(
        &mut dialogs,
        label(&output, "Save as mosaic"),
        PointerButton::Primary,
    );
    eicon::open(&mut dialogs);
    let output = click(&mut dialogs, pos2(440., 110.), PointerButton::Primary);
    let output = click(
        &mut dialogs,
        label(&output, "Mosaics"),
        PointerButton::Primary,
    );
    let card = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect)
                if rect.fill == palette.sidebar_bg && rect.rect.height() == 132. =>
            {
                Some(rect.rect.center())
            }
            _ => None,
        })
        .expect("saved mosaic preview");
    click(&mut dialogs, card, PointerButton::Primary);
    assert_eq!(dialogs.active, ActiveModal::StatusSwitcher);
    assert_eq!(dialogs.status_msg_draft, format!("🌙{code}!\n{code}"));
    let _ = std::fs::remove_dir_all(dir);
}
