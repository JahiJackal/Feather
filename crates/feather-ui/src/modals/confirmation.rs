use super::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use egui::{RichText, Stroke};
use fchat_core::ChatSession;

struct Prompt<'a> {
    id: &'static str,
    title: &'static str,
    verb: &'static str,
    subject: Option<&'a str>,
    detail: &'static str,
    confirm: &'static str,
    action: ModalAction,
}

impl<'a> Prompt<'a> {
    fn for_modal(modals: &'a ModalStates, session: Option<&'a ChatSession>) -> Option<Self> {
        Some(match modals.active {
            ActiveModal::ConfirmLogout => Self {
                id: "confirm_logout_character",
                title: "Log Out Character?",
                verb: "log out",
                subject: Some(&session?.own_character),
                detail: "This will disconnect this character tab and return to the login screen.",
                confirm: "Log Out",
                action: ModalAction::ConfirmLogout,
            },
            ActiveModal::ConfirmCloseTab => Self {
                id: "confirm_close_tab",
                title: "Close Tab?",
                verb: "close",
                subject: Some(&modals.pending_close_tab.as_ref()?.1),
                detail: "This will disconnect this character tab.",
                confirm: "Close Tab",
                action: ModalAction::ConfirmCloseTab,
            },
            ActiveModal::ConfirmQuit => Self {
                id: "confirm_quit_app",
                title: "Quit Feather?",
                verb: "quit Feather",
                subject: None,
                detail: "This will disconnect all character tabs.",
                confirm: "Quit",
                action: ModalAction::ConfirmQuit,
            },
            _ => return None,
        })
    }
}

pub(super) fn show(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    session: Option<&ChatSession>,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let Some(prompt) = Prompt::for_modal(modals, session) else {
        modals.active = ActiveModal::None;
        return;
    };
    let mut open = true;
    let mut confirmed = false;
    let mut cancelled = false;
    show_centered_modal(
        ctx,
        prompt.id,
        prompt.title,
        super::surface::ModalSize::FitContent { width: 460. },
        palette,
        &mut open,
        |ui| {
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                let question = format!("Are you sure you want to {}", prompt.verb);
                if let Some(name) = prompt.subject {
                    ui.label(RichText::new(question).color(palette.text_primary));
                    ui.label(
                        RichText::new(name)
                            .family(bold_font_family())
                            .color(palette.accent_hover),
                    );
                    ui.label(RichText::new("?").color(palette.text_primary));
                } else {
                    ui.label(RichText::new(format!("{question}?")).color(palette.text_primary));
                }
            });
            ui.add_space(6.);
            ui.label(
                RichText::new(prompt.detail)
                    .small()
                    .color(palette.text_muted),
            );
            ui.add_space(12.);
            ui.separator();
            ui.add_space(8.);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 32.),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.;
                    confirmed = ui
                        .add(
                            super::surface::primary_button(prompt.confirm, palette.danger)
                                .stroke(Stroke::NONE)
                                .min_size(egui::vec2(96., 30.)),
                        )
                        .clicked();
                    cancelled = ui
                        .add(
                            egui::Button::new(RichText::new("Cancel").color(palette.text_primary))
                                .fill(palette.panel_bg)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(6.)
                                .min_size(egui::vec2(84., 30.)),
                        )
                        .clicked();
                },
            );
        },
    );
    if confirmed {
        actions.push(prompt.action);
        modals.active = ActiveModal::None;
    } else if cancelled || !open {
        modals.dismiss();
    }
}
