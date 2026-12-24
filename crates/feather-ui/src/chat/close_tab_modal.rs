//! Confirmation modal before closing a connected character tab (`ActiveModal::ConfirmCloseTab`).

use crate::fonts::bold_font_family;
use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Stroke};

pub fn show_close_tab_confirm_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let Some((_, char_name)) = modals.pending_close_tab.clone() else {
        modals.active = ActiveModal::None;
        return;
    };

    let mut open = true;
    let mut confirmed = false;
    let mut cancelled = false;

    show_centered_modal(
        ctx,
        "confirm_close_tab",
        "Close Tab?",
        [460.0, 240.0],
        palette,
        &mut open,
        |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Are you sure you want to close")
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(&char_name)
                        .family(bold_font_family())
                        .color(palette.accent_hover),
                );
                ui.label(RichText::new("?").color(palette.text_primary));
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new("This will disconnect this character tab.")
                    .small()
                    .color(palette.text_muted),
            );

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            let footer_w = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(footer_w, 32.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Close Tab")
                                    .family(bold_font_family())
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.danger)
                            .stroke(Stroke::NONE)
                            .corner_radius(6.0)
                            .min_size(egui::vec2(96.0, 30.0)),
                        )
                        .clicked()
                    {
                        confirmed = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Cancel").color(palette.text_primary))
                                .fill(palette.panel_bg)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(6.0)
                                .min_size(egui::vec2(84.0, 30.0)),
                        )
                        .clicked()
                    {
                        cancelled = true;
                    }
                },
            );
        },
    );

    if confirmed {
        actions.push(ModalAction::ConfirmCloseTab);
        modals.active = ActiveModal::None;
    } else if cancelled || !open {
        modals.pending_close_tab = None;
        modals.active = ActiveModal::None;
    }
}
