use super::menus::selection_menu;
use super::{BBCodeAction, BBCodeRenderCtx, SelectableAtom};
use egui::{Sense, Ui, Vec2};
use fchat_protocol::eicon_url;

pub(super) fn render(
    ui: &mut Ui,
    name: &str,
    rctx: &mut BBCodeRenderCtx<'_>,
    atoms: &mut Vec<SelectableAtom>,
    action: &mut Option<BBCodeAction>,
) {
    let url = eicon_url(name, rctx.animated_eicons);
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
