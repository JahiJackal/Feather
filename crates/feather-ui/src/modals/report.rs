use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::RichText;
use fchat_core::ChatSession;

pub(super) fn show_report_dialog(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let mut open = true;
    let active_name = sess.active_conversation().name.clone();
    show_centered_modal(
        ctx,
        "report_dialog",
        "Report to Staff (SFC)",
        [480.0, 320.0],
        palette,
        &mut open,
        |ui| {
            ui.label(
                RichText::new(format!("Reporting from tab: {active_name}"))
                    .color(palette.text_muted),
            );
            ui.horizontal(|ui| {
                ui.label("Reported User (optional):");
                ui.text_edit_singleline(&mut modals.report_user);
            });
            ui.label("Reason / Details:");
            egui::ScrollArea::vertical()
                .id_salt("report_text_scroll")
                .max_height(150.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let w = ui.available_width();
                    ui.add(
                        egui::TextEdit::multiline(&mut modals.report_text)
                            .desired_rows(6)
                            .desired_width(w),
                    );
                });
            if ui.button("Submit Report").clicked() && !modals.report_text.trim().is_empty() {
                actions.push(ModalAction::SubmitReport {
                    character: sess.own_character.clone(),
                    report_text: modals.report_text.trim().to_string(),
                    channel: active_name,
                    report_user: if modals.report_user.trim().is_empty() {
                        None
                    } else {
                        Some(modals.report_user.trim().to_string())
                    },
                });
                modals.report_text.clear();
                modals.report_user.clear();
                modals.active = ActiveModal::None;
            }
        },
    );
    if !open {
        modals.active = ActiveModal::None;
    }
}
