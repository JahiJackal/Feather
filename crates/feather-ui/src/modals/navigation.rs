use crate::modals::{show_centered_modal, ActiveModal, ModalStates};
use crate::theme::ThemePalette;
use egui::{RichText, ScrollArea};
use fchat_core::{ChatSession, UnreadState, COMMAND_HELP, CONSOLE_KEY};
use fchat_protocol::Status;

pub(super) fn show_quick_jump(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
) {
    let mut open = true;
    show_centered_modal(
        ctx,
        "quick_jump",
        "Quick Jump (Ctrl+T)",
        [480.0, 380.0],
        palette,
        &mut open,
        |ui| {
            let te = ui.add(
                egui::TextEdit::singleline(&mut modals.quick_jump_query)
                    .hint_text("Find a channel, PM, friend, or character...")
                    .desired_width(f32::INFINITY),
            );
            if modals.quick_jump_focus_req {
                te.request_focus();
                modals.quick_jump_focus_req = false;
            }
            ui.separator();

            let q = modals.quick_jump_query.to_lowercase();
            let mut candidates: Vec<(i32, String, String, bool)> = Vec::new(); // (score, key, label, is_new_pm)

            if q.is_empty() || "console".contains(&q) {
                let s = if sess.console.unread == UnreadState::Mention {
                    300
                } else {
                    10
                };
                candidates.push((s, CONSOLE_KEY.to_string(), "🏠 Console".into(), false));
            }
            for pm in &sess.private_convs {
                if q.is_empty() || pm.name.to_lowercase().contains(&q) {
                    let s = match pm.unread {
                        UnreadState::Mention => 400,
                        UnreadState::Unread => 200,
                        UnreadState::None => 50,
                    };
                    candidates.push((s, pm.key.clone(), format!("💬 {}", pm.name), false));
                }
            }
            for ch in &sess.channel_convs {
                if q.is_empty() || ch.name.to_lowercase().contains(&q) {
                    let s = match ch.unread {
                        UnreadState::Mention => 350,
                        UnreadState::Unread => 180,
                        UnreadState::None => 40,
                    };
                    candidates.push((s, ch.key.clone(), format!("# {}", ch.name), false));
                }
            }
            // Online friends & bookmarks not yet open
            let chars = sess.characters_read();
            for ch in chars.values() {
                if (ch.is_friend || ch.is_bookmarked) && ch.status != Status::Offline {
                    if q.is_empty() || ch.name.to_lowercase().contains(&q) {
                        let low = ch.name.to_lowercase();
                        if !candidates.iter().any(|(_, k, _, _)| k == &low) {
                            candidates.push((
                                20,
                                ch.name.clone(),
                                format!("★ {} ({})", ch.name, ch.status.display_name()),
                                true,
                            ));
                        }
                    }
                }
            }
            drop(chars);
            candidates.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase()))
            });
            candidates.truncate(12);

            let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.spacing_mut().button_padding.y = 4.;
            ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                        for (idx, (_, key, label, is_new_pm)) in candidates.iter().enumerate() {
                            let clicked = ui.selectable_label(idx == 0, label).clicked()
                                || (idx == 0 && enter_pressed);
                            if clicked {
                                if *is_new_pm {
                                    let k = sess.ensure_private_conversation(key);
                                    sess.select_conversation(&k);
                                } else {
                                    sess.select_conversation(key);
                                }
                                modals.active = ActiveModal::None;
                                return;
                            }
                        }
                        let trimmed = modals.quick_jump_query.trim().to_string();
                        if !trimmed.is_empty() {
                            ui.separator();
                            let clicked = ui
                                .button(
                                    RichText::new(format!("Open new PM with '{trimmed}'"))
                                        .color(palette.accent_hover),
                                )
                                .clicked()
                                || (candidates.is_empty() && enter_pressed);
                            if clicked {
                                let k = sess.ensure_private_conversation(&trimmed);
                                sess.select_conversation(&k);
                                modals.active = ActiveModal::None;
                            }
                        }
                    });
                });
        },
    );
    if !open {
        modals.active = ActiveModal::None;
    }
}

pub(super) fn show_command_help(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    palette: &ThemePalette,
) {
    let mut open = true;
    show_centered_modal(
        ctx,
        "command_help",
        "Slash Commands Reference",
        [680.0, 520.0],
        palette,
        &mut open,
        |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("cmd_help_grid")
                    .striped(true)
                    .num_columns(3)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Command").strong());
                        ui.label(RichText::new("Syntax").strong());
                        ui.label(RichText::new("Description").strong());
                        ui.end_row();
                        for entry in COMMAND_HELP {
                            ui.label(
                                RichText::new(entry.name)
                                    .strong()
                                    .color(palette.accent_hover),
                            );
                            ui.label(RichText::new(entry.syntax).monospace().small());
                            ui.label(entry.description);
                            ui.end_row();
                        }
                    });
            });
        },
    );
    if !open {
        modals.active = ActiveModal::None;
    }
}

pub(super) fn show_add_pm(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
) {
    let mut open = true;
    show_centered_modal(
        ctx,
        "add_pm",
        "Open Private Message",
        [380.0, 150.0],
        palette,
        &mut open,
        |ui| {
            ui.label("Character name:");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut modals.pm_partner_input)
                    .desired_width(f32::INFINITY),
            );
            if (ui.button("Open PM").clicked()
                || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
                && !modals.pm_partner_input.trim().is_empty()
            {
                let name = modals.pm_partner_input.trim().to_string();
                let key = sess.ensure_private_conversation(&name);
                sess.select_conversation(&key);
                modals.pm_partner_input.clear();
                modals.active = ActiveModal::None;
            }
        },
    );
    if !open {
        modals.active = ActiveModal::None;
    }
}
