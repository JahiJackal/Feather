use super::menus::selection_menu;
use super::{BBCodeAction, BBCodeRenderCtx, SelectableAtom, INLINE_ICON_SIZE};
use egui::{Sense, Ui, Vec2};
use fchat_protocol::eicon_url;

pub(super) fn render(
    ui: &mut Ui,
    name: &str,
    rctx: &mut BBCodeRenderCtx<'_>,
    atoms: &mut Vec<SelectableAtom>,
    action: &mut Option<BBCodeAction>,
    groups: &mut super::mosaics::Groups<'_>,
) {
    groups.begin_tile(ui, rctx);
    let texture = match &mut groups.active {
        Some(group) => group.textures.next().flatten(),
        None => rctx
            .images
            .get_or_load(ui.ctx(), &eicon_url(name, rctx.animated_eicons)),
    };
    let resp = if let Some(tex) = texture {
        ui.add(
            egui::Image::new((tex.id(), Vec2::splat(INLINE_ICON_SIZE)))
                .corner_radius(0.0)
                .sense(Sense::click()),
        )
        .on_hover_text(format!(":{name}:\nRight-click to pin or copy"))
    } else {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(INLINE_ICON_SIZE), Sense::click());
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
        let mosaic = groups.active.as_ref().map(|group| &group.mosaic);
        if let Some(mosaic) = mosaic {
            if ui.button("Pin entire mosaic").clicked() {
                *action = Some(BBCodeAction::SaveMosaic(mosaic.bbcode()));
                ui.close_menu();
            }
        }
        if !rctx.eicon_categories.is_empty() {
            ui.menu_button("Pin to category...", |ui| {
                use crate::chat::eicon_picker::CategoryItem;
                let mut choices = |ui: &mut Ui, item: CategoryItem| {
                    for category in rctx.eicon_categories {
                        if ui
                            .selectable_label(item.contains(category), &category.name)
                            .clicked()
                        {
                            *action = Some(BBCodeAction::ToggleCategory(
                                category.name.clone(),
                                item.clone(),
                            ));
                            ui.close_menu();
                        }
                    }
                };
                egui::ScrollArea::vertical()
                    .max_height(320.)
                    .show(ui, |ui| {
                        if mosaic.is_some() {
                            ui.label(format!("Eicon · {name}"));
                        }
                        choices(ui, CategoryItem::Eicon(name.to_owned()));
                        if let Some(mosaic) = mosaic {
                            ui.separator();
                            ui.label("Entire mosaic");
                            choices(ui, CategoryItem::Mosaic(mosaic.bbcode()));
                        }
                    });
            });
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
    groups.finish_tile(ui, &resp, rctx.palette.accent);
}

#[cfg(test)]
#[path = "mosaic_tests.rs"]
mod mosaic_tests;
