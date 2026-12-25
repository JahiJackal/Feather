use super::{BBCodeAction, SelectableAtom};
use crate::bbcode_select::active_selection_bbcode;
use egui::Ui;

pub(super) fn selection_menu(ui: &mut Ui, scope: &str, action: &mut Option<BBCodeAction>) {
    let Some(text) = active_selection_bbcode(ui.ctx(), scope) else {
        return;
    };
    if let Some(code) = crate::chat::eicon_picker::save_mosaic_button(ui, &text) {
        *action = Some(BBCodeAction::SaveMosaic(code));
    }
    if ui.button("📋 Copy Selection (BBCode)").clicked() {
        ui.ctx().copy_text(text);
        ui.close_menu();
    }
}

pub(super) fn text_menu(
    resp: &egui::Response,
    scope_id: &str,
    span: &[SelectableAtom],
    action: &mut Option<BBCodeAction>,
) {
    let resp_id = resp.id;
    resp.context_menu(|ui| {
        if let Some((lbl, cm)) =
            crate::unit_convert::get_rclick_length_measurement(ui.ctx(), resp_id)
        {
            if ui.button(format!("📏 Visualise \"{lbl}\"")).clicked() {
                *action = Some(BBCodeAction::VisualizeMeasurement {
                    label: lbl,
                    cm,
                    image_url: None,
                });
                ui.close_menu();
            }
            ui.separator();
        }
        selection_menu(ui, scope_id, action);
        if let Some(full_bb) = crate::bbcode_select::cached_full_bbcode(ui.ctx(), scope_id) {
            if ui.button("📋 Copy Full BBCode").clicked() {
                ui.ctx().copy_text(full_bb);
                ui.close_menu();
            }
        } else if ui.button("📋 Copy (BBCode)").clicked() {
            ui.ctx()
                .copy_text(crate::bbcode_select::serialize_all_atoms(span));
            ui.close_menu();
        }
    });
}
