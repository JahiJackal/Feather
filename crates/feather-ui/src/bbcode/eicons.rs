use super::{BBCodeAction, BBCodeRenderCtx, SelectableAtom};
use crate::bbcode_select::active_selection_bbcode;
use egui::{Sense, Ui, Vec2};
use fchat_protocol::eicon_url;

fn selection_menu(ui: &mut Ui, scope: &str, action: &mut Option<BBCodeAction>) {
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

pub(super) fn attach_bbcode_text_context_menu(
    resp: &egui::Response,
    scope_id: &str,
    span_bbcode: String,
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
            ui.ctx().copy_text(span_bbcode.clone());
            ui.close_menu();
        }
    });
}

pub(super) fn render(
    ui: &mut Ui,
    name: &str,
    rctx: &mut BBCodeRenderCtx<'_>,
    atoms: &mut Vec<SelectableAtom>,
    action: &mut Option<BBCodeAction>,
    interactive: bool,
) {
    let url = eicon_url(name, rctx.animated_eicons);
    if !interactive {
        if let Some(tex) = rctx.images.get_or_load(ui.ctx(), &url) {
            ui.add(
                egui::Image::new((tex.id(), Vec2::splat(50.0)))
                    .corner_radius(0.0)
                    .sense(Sense::empty()),
            );
        } else {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(50.0), Sense::empty());
            ui.painter().rect_filled(rect, 0.0, rctx.palette.panel_bg);
        }
        return;
    }
    let resp = if let Some(tex) = rctx.images.get_or_load(ui.ctx(), &url) {
        ui.add(
            egui::Image::new((tex.id(), Vec2::splat(50.0)))
                .corner_radius(0.0)
                .sense(Sense::click()),
        )
        .on_hover_text(format!(":{name}:\nRight-click to pin or copy"))
    } else {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(50.0), Sense::click());
        ui.painter().rect_filled(rect, 0.0, rctx.palette.panel_bg);
        resp.on_hover_text(format!("Loading :{name}:"))
    };
    atoms.push(SelectableAtom::Atomic {
        rect: resp.rect,
        bbcode: format!("[eicon]{name}[/eicon]"),
    });
    let is_char_pinned = rctx
        .char_pinned_eicons
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name));
    let is_global_pinned = rctx
        .pinned_eicons
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name));
    let scope_id = rctx.scope_id;
    resp.context_menu(|ui| {
        let char_pin_label = if is_char_pinned {
            format!("📌 Unpin {name} for this character")
        } else {
            format!("📌 Pin {name} for this character")
        };
        if ui.button(char_pin_label).clicked() {
            *action = Some(BBCodeAction::TogglePinEIcon {
                name: name.to_owned(),
                global: false,
            });
            ui.close_menu();
        }
        let global_pin_label = if is_global_pinned {
            format!("🌐 Unpin {name} for all characters")
        } else {
            format!("🌐 Pin {name} for all characters")
        };
        if ui.button(global_pin_label).clicked() {
            *action = Some(BBCodeAction::TogglePinEIcon {
                name: name.to_owned(),
                global: true,
            });
            ui.close_menu();
        }
        ui.separator();
        if ui
            .button(format!("📋 Copy [eicon]{name}[/eicon]"))
            .clicked()
        {
            ui.ctx().copy_text(format!("[eicon]{name}[/eicon]"));
            ui.close_menu();
        }
        selection_menu(ui, scope_id, action);
    });
}

#[cfg(test)]
#[path = "mosaic_tests.rs"]
mod mosaic_tests;
