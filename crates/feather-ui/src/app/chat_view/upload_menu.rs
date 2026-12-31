use crate::icons::{toolbar_icon_button, IconKind};
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use crate::uploader::{self, UploadHistory};
use fchat_storage::ImageUploaderSettings;

pub(super) fn button(
    ui: &mut egui::Ui,
    up: &ImageUploaderSettings,
    history: &mut UploadHistory,
    conv_key: &str,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let response = toolbar_icon_button(
        ui,
        IconKind::ImageUpload,
        &format!(
            "{}\nRight-click to choose a host or see upload history.",
            uploader::destinations(up)
        ),
        false,
        palette.text_muted,
        palette.button_hover_bg(),
        palette.accent,
        palette.text_primary,
    );
    if response.clicked() {
        actions.push(ModalAction::PickImageToUpload {
            conv_key: conv_key.into(),
            provider: None,
        });
    }
    response.context_menu(|ui| {
        ui.set_max_width(330.);
        ui.menu_button(
            format!("Upload history ({})", history.entries.len()),
            |ui| {
                history_menu(ui, history, actions);
            },
        );
        ui.separator();
        ui.strong("Upload once with");
        egui::ScrollArea::vertical()
            .max_height(300.)
            .show(ui, |ui| {
                for (key, name) in uploader::choices(up) {
                    let valid = uploader::validate_for(up, &key);
                    let hint = match &valid {
                        Err(message) => message.as_str(),
                        Ok(_) if up.supports_video_for(&key) => "Images and videos",
                        Ok(_) => "Images only",
                    };
                    let response = ui
                        .add_enabled(valid.is_ok(), egui::Button::new(name))
                        .on_disabled_hover_text(hint)
                        .on_hover_text(hint);
                    if response.clicked() {
                        actions.push(ModalAction::PickImageToUpload {
                            conv_key: conv_key.into(),
                            provider: Some(key),
                        });
                        ui.close_menu();
                    }
                }
            });
    });
    if !response.context_menu_opened() {
        history.confirm_delete = None;
    }
}

fn history_menu(ui: &mut egui::Ui, history: &mut UploadHistory, actions: &mut Vec<ModalAction>) {
    ui.set_width(310.);
    if history.entries.is_empty() {
        ui.label("No completed uploads in this tab.");
        return;
    }
    ui.small("Last 50 uploads in this tab. Forget removes only the local entry.");
    let mut forget = None;
    egui::ScrollArea::vertical()
        .max_height(315.)
        .show(ui, |ui| {
            for item in &history.entries {
                ui.separator();
                ui.push_id(item.id, |ui| {
                    ui.add(
                        egui::Label::new(format!(
                            "{} · {} · {}",
                            item.time, item.provider, item.filename
                        ))
                        .truncate(),
                    );
                    ui.add(egui::Label::new(egui::RichText::new(&item.url).small()).truncate())
                        .on_hover_text(&item.url);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Copy link").clicked() {
                            ui.ctx().copy_text(item.url.clone());
                            ui.close_menu();
                        }
                        if ui.button("Forget").clicked() {
                            forget = Some(item.id);
                        }
                        if item.deletion_url.is_some() && ui.button("Delete on host…").clicked() {
                            history.confirm_delete = Some(item.id);
                        }
                    });
                    if let Some(link) = &item.deletion_url {
                        if history.confirm_delete == Some(item.id) {
                            let host = reqwest::Url::parse(link)
                                .ok()
                                .and_then(|url| url.host_str().map(str::to_owned))
                                .unwrap_or_default();
                            ui.label(format!("Opening {host} may permanently delete this file."));
                            ui.horizontal(|ui| {
                                if ui.button("Open deletion link").clicked() {
                                    actions.push(ModalAction::OpenUrl(link.clone()));
                                    history.confirm_delete = None;
                                    ui.close_menu();
                                }
                                if ui.button("Cancel").clicked() {
                                    history.confirm_delete = None;
                                }
                            });
                        }
                    }
                });
            }
        });
    if let Some(id) = forget {
        history.forget(id);
    }
    if ui.button("Clear local history").clicked() {
        *history = UploadHistory::default();
        ui.close_menu();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, Shape};

    #[test]
    fn right_click_selects_one_host_for_the_current_conversation() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let up = ImageUploaderSettings::default();
        let mut history = UploadHistory::default();
        let mut actions = vec![];
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(800., 600.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        button(ui, &up, &mut history, "pm", &palette, &mut actions);
                    });
                },
            )
        };
        let click = |pos, button, pressed| {
            vec![Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            }]
        };
        let pos = egui::pos2(20., 20.);
        frame(vec![]);
        frame(vec![Event::PointerMoved(pos)]);
        frame(click(pos, PointerButton::Secondary, true));
        frame(click(pos, PointerButton::Secondary, false));
        let out = frame(vec![]);
        let label = |name| {
            out.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == name => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
        };
        assert!(label("Upload history (0)").is_some());
        let pos = label("Litterbox").unwrap();
        frame(vec![Event::PointerMoved(pos)]);
        frame(click(pos, PointerButton::Primary, true));
        frame(click(pos, PointerButton::Primary, false));
        assert!(
            matches!(actions.as_slice(), [ModalAction::PickImageToUpload { conv_key, provider:Some(key) }] if conv_key == "pm" && key == "litterbox")
        );
        assert_eq!(up.active_provider, "catbox");
    }

    #[test]
    fn opening_a_deletion_link_requires_a_second_click() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let up = ImageUploaderSettings::default();
        let mut history = UploadHistory::default();
        history.entries.push_back(uploader::history::Entry {
            id: 1,
            time: "12:00".into(),
            filename: "test.png".into(),
            provider: "Example".into(),
            url: "https://example.org/view".into(),
            deletion_url: Some("https://example.org/remove".into()),
        });
        let mut frame = |events| {
            let mut actions = vec![];
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(950., 650.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        button(ui, &up, &mut history, "pm", &palette, &mut actions);
                    });
                },
            );
            (out, actions)
        };
        let label = |out: &egui::FullOutput, name: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == name => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let click = |pos, button, pressed| {
            vec![Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            }]
        };
        let pos = egui::pos2(20., 20.);
        frame(vec![]);
        frame(vec![Event::PointerMoved(pos)]);
        frame(click(pos, PointerButton::Secondary, true));
        frame(click(pos, PointerButton::Secondary, false));
        let pos = label(&frame(vec![]).0, "Upload history (1)");
        frame(vec![Event::PointerMoved(pos)]);
        frame(vec![]);
        let pos = label(&frame(vec![]).0, "Delete on host…");
        frame(vec![Event::PointerMoved(pos)]);
        frame(click(pos, PointerButton::Primary, true));
        assert!(frame(click(pos, PointerButton::Primary, false))
            .1
            .is_empty());
        let pos = label(&frame(vec![]).0, "Open deletion link");
        frame(vec![Event::PointerMoved(pos)]);
        frame(click(pos, PointerButton::Primary, true));
        let actions = frame(click(pos, PointerButton::Primary, false)).1;
        assert!(
            matches!(actions.as_slice(),[ModalAction::OpenUrl(url)] if url == "https://example.org/remove")
        );
    }
}
