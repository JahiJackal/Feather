use super::*;
use crate::bbcode_select::active_selection_bbcode;
use crate::media::ImageCache;
use crate::theme::ThemePalette;
use egui::{pos2, Event, PointerButton, Pos2};
use fchat_storage::ThemeKind;

#[test]
fn drag_across_four_icons_and_save_from_context_menu() {
    check_context_menu("Save as mosaic");
}

#[test]
fn hover_and_pin_entire_mosaic_without_selection() {
    check_context_menu("Pin entire mosaic");
}

#[test]
fn pin_mosaic_to_existing_category_without_selection() {
    check_context_menu("Pin to category...");
}

fn check_context_menu(choice: &str) {
    let mut general = fchat_storage::GeneralSettings::default();
    if choice == "Pin to category..." {
        general.eicon_categories.push(fchat_storage::EiconCategory {
            name: "Faces".into(),
            ..Default::default()
        });
    }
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
                        eicon_categories: &general.eicon_categories,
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
    frame(vec![Event::PointerMoved(end)]);
    let hovered = frame(vec![]);
    assert_eq!(hovered.shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.fill == palette.accent.gamma_multiply(0.30) && r.rect.size() == Vec2::splat(50.))).count(), 4);
    if choice == "Save as mosaic" {
        frame(button(start, PointerButton::Primary, true));
        frame(vec![Event::PointerMoved(end)]);
        frame(button(end, PointerButton::Primary, false));
        assert_eq!(
            active_selection_bbcode(&ctx, "mosaic").as_deref(),
            Some(text)
        );
    }
    frame(button(end, PointerButton::Secondary, true));
    frame(button(end, PointerButton::Secondary, false));
    frame(vec![]);
    let output = frame(vec![]);
    let label = |out: &egui::FullOutput, name: &str| {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text().contains(name) => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        label(&output, "Pin to category...").len(),
        general.eicon_categories.len()
    );
    assert_eq!(label(&output, "Pin mary11 for this character").len(), 1);
    let mut save = label(&output, choice)[0];
    if choice == "Pin to category..." {
        frame(vec![Event::PointerMoved(save)]);
        frame(vec![]);
        let submenu = frame(vec![]);
        let buttons = label(&submenu, "Faces");
        assert_eq!(buttons.len(), 2);
        save = buttons[1];
        frame(vec![Event::PointerMoved(save)]);
    }
    frame(button(save, PointerButton::Primary, true));
    frame(button(save, PointerButton::Primary, false));
    if choice == "Pin to category..." {
        let Some(BBCodeAction::ToggleCategory(category, item)) = action else {
            panic!("missing category action")
        };
        item.clone().toggle_saved(&mut general, &category);
        assert_eq!(general.eicon_mosaics, [text]);
        assert_eq!(general.eicon_categories[0].mosaics, [text]);
        assert!(general.eicon_categories[0].eicons.is_empty());
        item.toggle_saved(&mut general, &category);
        assert!(general.eicon_categories[0].mosaics.is_empty());
        assert_eq!(general.eicon_mosaics, [text]);
    } else {
        assert!(matches!(action,Some(BBCodeAction::SaveMosaic(code)) if code==text));
    }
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
    let session = crate::bbcode::editor::completion::test_session(&dir);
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
                            Some(&session),
                            &mut images,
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
