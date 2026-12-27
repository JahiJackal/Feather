//! Compact floating card shown when a figure is selected on the Visualiser stage.

mod controls;

use self::controls::{
    edit_measurements_grid, model_toggle, render_sub_view_combo, SUB_VIEW_COMBO_W,
};
use super::{
    references::{TargetShape, REF_OBJECTS},
    saved_chars::{
        character_supports_view, find_saved_character, resolve_character_view,
        CharacterViewCategory, CharacterViewKind,
    },
    ItemRef, VisualizeState,
};
use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};
use fchat_storage::{GeneralSettings, SavedVisualiserCharacter};

fn stage_item_name(sel: &ItemRef, vis: &VisualizeState) -> String {
    match sel {
        ItemRef::Target => vis.subject.clone().unwrap_or_else(|| vis.label.clone()),
        ItemRef::Input(idx) => vis
            .custom_inputs
            .get(*idx)
            .map(|i| i.label.clone())
            .unwrap_or_default(),
        ItemRef::SavedChar(name) => name.clone(),
        ItemRef::Builtin(kind) => REF_OBJECTS
            .iter()
            .find(|r| r.kind == *kind)
            .map(|r| r.name.to_string())
            .unwrap_or_default(),
    }
}

pub(super) fn render_stage_editor(
    ui: &mut egui::Ui,
    card_w: f32,
    vis: &mut VisualizeState,
    general: &GeneralSettings,
    palette: &ThemePalette,
) {
    let Some(sel) = vis.selected.clone() else {
        return;
    };
    if !vis.has_item(&sel) {
        vis.selected = None;
        return;
    }
    let is_target = matches!(sel, ItemRef::Target);
    let title = stage_item_name(&sel, vis);

    // Resolve character profile data & active view for smart Person / Foot / Penis switching.
    let switch_ctx: Option<(SavedVisualiserCharacter, CharacterViewKind)> = match &sel {
        ItemRef::Target => vis
            .target_character_data
            .clone()
            .or_else(|| {
                let name = vis
                    .subject
                    .as_deref()
                    .map(|s| s.split_once("'s ").map(|(o, _)| o).unwrap_or(s))?;
                find_saved_character(&general.saved_visualiser_characters, name).cloned()
            })
            .map(|ch| (ch, vis.target_view)),
        ItemRef::Input(idx) => vis
            .custom_inputs
            .get(*idx)
            .and_then(|inp| inp.character_data.clone().map(|ch| (ch, inp.view_kind))),
        ItemRef::SavedChar(name) => {
            find_saved_character(&general.saved_visualiser_characters, name)
                .cloned()
                .map(|ch| {
                    let req = vis
                        .saved_char_views
                        .get(name)
                        .copied()
                        .unwrap_or(vis.target_view);
                    let cur = resolve_character_view(&ch, req)
                        .map(|(vk, _)| vk)
                        .unwrap_or(req);
                    (ch, cur)
                })
        }
        ItemRef::Builtin(_) => None,
    };

    let card_fill = Color32::from_rgba_unmultiplied(
        palette.panel_bg.r(),
        palette.panel_bg.g(),
        palette.panel_bg.b(),
        242,
    );
    egui::Frame::new()
        .fill(card_fill)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(10))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(if palette.dark { 115 } else { 42 }),
        })
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                let inner_w = (card_w - 20.0).max(200.0);
                ui.set_width(inner_w);

                // Header: Centered figure title + top-right close button
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(inner_w, 22.0), egui::Sense::hover());
                let title_rect = Rect::from_min_max(
                    Pos2::new(hdr_rect.min.x + 24.0, hdr_rect.min.y),
                    Pos2::new(
                        (hdr_rect.max.x - 24.0).max(hdr_rect.min.x + 40.0),
                        hdr_rect.max.y,
                    ),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(title_rect), |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&title)
                                    .family(bold_font_family())
                                    .color(palette.text_primary),
                            )
                            .truncate(),
                        );
                    });
                });
                let close_rect = Rect::from_min_max(
                    Pos2::new(hdr_rect.max.x - 20.0, hdr_rect.min.y + 1.0),
                    Pos2::new(hdr_rect.max.x, hdr_rect.max.y - 1.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(close_rect), |ui| {
                    let close = egui::Button::new(
                        RichText::new("✕").small().color(palette.text_muted),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::splat(20.0));
                    if ui.add(close).on_hover_text("Close").clicked() {
                        vis.selected = None;
                    }
                });

                // View switcher row: centered [Person | Foot | Penis] + contextual sub-view dropdown
                let mut next_view: Option<CharacterViewKind> = None;
                if let Some((ref ch, active_view)) = switch_ctx {
                    if CharacterViewKind::ALL
                        .iter()
                        .any(|&vk| character_supports_view(ch, vk))
                    {
                        ui.add_space(6.0);
                        let active_cat = active_view.category();
                        let sub_views = active_cat.sub_views();
                        let seg_w = 50.0_f32;
                        let bar_w =
                            seg_w * (CharacterViewCategory::ALL.len() as f32) + 4.0 + 6.0;
                        let row_w = if sub_views.is_empty() {
                            bar_w
                        } else {
                            bar_w + 8.0 + SUB_VIEW_COMBO_W
                        };
                        let left_pad = ((inner_w - row_w) * 0.5).max(0.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if left_pad > 0.0 {
                                ui.add_space(left_pad);
                            }
                            egui::Frame::new()
                                .fill(palette.sidebar_bg)
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::same(2))
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        for &cat in CharacterViewCategory::ALL {
                                            let default_vk = cat.default_view();
                                            let enabled = character_supports_view(ch, default_vk);
                                            let active = active_cat == cat;
                                            let btn = egui::Button::new(
                                                RichText::new(cat.label())
                                                    .small()
                                                    .strong()
                                                    .color(if active {
                                                        Color32::WHITE
                                                    } else if enabled {
                                                        palette.text_primary
                                                    } else {
                                                        palette.text_muted
                                                    }),
                                            )
                                            .fill(if active {
                                                palette.accent
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(4.0)
                                            .min_size(Vec2::new(seg_w, 22.0));
                                            if ui.add_enabled(enabled, btn).clicked() && !active {
                                                next_view = Some(default_vk);
                                            }
                                        }
                                    });
                                });

                            if !sub_views.is_empty() {
                                ui.add_space(8.0);
                                if let Some(picked) = render_sub_view_combo(
                                    ui,
                                    "stage_editor_sub_view",
                                    active_view,
                                    sub_views,
                                    palette,
                                ) {
                                    next_view = Some(picked);
                                }
                            }
                        });
                    }
                } else {
                    // Standalone Penis / Foot figure without attached character profile data.
                    let standalone_view = match &sel {
                        ItemRef::Target
                            if matches!(
                                vis.target_shape,
                                TargetShape::Phallic | TargetShape::Foot
                            ) =>
                        {
                            Some(vis.target_view)
                        }
                        ItemRef::Input(idx) => vis.custom_inputs.get(*idx).and_then(|inp| {
                            matches!(inp.shape, TargetShape::Phallic | TargetShape::Foot)
                                .then_some(inp.view_kind)
                        }),
                        _ => None,
                    };
                    if let Some(active_view) = standalone_view {
                        let sub_views = active_view.category().sub_views();
                        if !sub_views.is_empty() {
                            ui.add_space(6.0);
                            let row_w = 36.0 + 6.0 + SUB_VIEW_COMBO_W;
                            let left_pad = ((inner_w - row_w) * 0.5).max(0.0);
                            ui.horizontal(|ui| {
                                if left_pad > 0.0 {
                                    ui.add_space(left_pad);
                                }
                                ui.label(RichText::new("View").small().color(palette.text_muted));
                                if let Some(picked) = render_sub_view_combo(
                                    ui,
                                    "stage_editor_standalone_sub_view",
                                    active_view,
                                    sub_views,
                                    palette,
                                ) {
                                    next_view = Some(picked);
                                }
                            });
                        }
                    }
                }

                if let Some(vk) = next_view {
                    match (&sel, switch_ctx.as_ref()) {
                        (ItemRef::Target, Some((ch, _))) => {
                            vis.set_target_view(vk, ch.clone());
                        }
                        (ItemRef::Target, None) => {
                            vis.set_target_sub_view(vk);
                        }
                        (ItemRef::Input(idx), Some(_)) => {
                            vis.set_input_view(*idx, vk);
                        }
                        (ItemRef::Input(idx), None) => {
                            vis.set_input_sub_view(*idx, vk);
                        }
                        (ItemRef::SavedChar(name), _) => {
                            vis.saved_char_models.remove(name);
                            vis.saved_char_views.insert(name.clone(), vk);
                        }
                        (ItemRef::Builtin(_), _) => {}
                    }
                }

                // 3D model override + measurements grid
                match &sel {
                    ItemRef::SavedChar(name) => {
                        if let Some((ch, _)) = &switch_ctx {
                            let view = vis
                                .saved_char_views
                                .get(name)
                                .copied()
                                .unwrap_or(vis.target_view);
                            if let Some((v, r)) = resolve_character_view(ch, view) {
                                if v.is_penis() && r.image_url.is_some() {
                                    ui.add_space(6.0);
                                    let mut enabled = vis.saved_char_models.contains(name);
                                    if model_toggle(ui, &mut enabled) {
                                        if enabled {
                                            vis.saved_char_models.insert(name.clone());
                                        } else {
                                            vis.saved_char_models.remove(name);
                                        }
                                    }
                                }
                                ui.add_space(6.0);
                                let mut scale =
                                    vis.saved_char_scales.get(name).copied().unwrap_or(1.0);
                                let mut length = (r.height_cm * scale).clamp(0.5, 1_000_000.0);
                                edit_measurements_grid(
                                    ui,
                                    "stage_editor_saved_grid",
                                    palette,
                                    false,
                                    v.is_penis() || v.is_foot(),
                                    &mut vis.editor_unit,
                                    &ch.sizes,
                                    r.height_cm,
                                    &mut scale,
                                    &mut length,
                                    None,
                                    None,
                                );
                                if (scale - 1.0).abs() > 1e-6 {
                                    vis.saved_char_scales.insert(name.clone(), scale);
                                } else {
                                    vis.saved_char_scales.remove(name);
                                }
                            }
                        }
                    }
                    ItemRef::Target => {
                        if vis.is_penis_subject() && vis.remote_image_url.is_some() {
                            ui.add_space(6.0);
                            let mut enabled = !vis.use_remote_image;
                            if model_toggle(ui, &mut enabled) {
                                vis.use_remote_image = !enabled;
                            }
                        }
                        ui.add_space(6.0);
                        let phallic_model = vis.is_penis_subject() && !vis.use_remote_image;
                        let length_label = vis.is_penis_subject() || vis.is_foot_subject();
                        let target_sizes = switch_ctx
                            .as_ref()
                            .map(|(ch, _)| ch.sizes.as_slice())
                            .unwrap_or(&[]);
                        edit_measurements_grid(
                            ui,
                            "stage_editor_target_grid",
                            palette,
                            phallic_model,
                            length_label,
                            &mut vis.editor_unit,
                            target_sizes,
                            vis.target_base_cm,
                            &mut vis.target_scale,
                            &mut vis.target_cm,
                            Some(&mut vis.target_width_cm),
                            Some(&mut vis.target_kg),
                        );
                    }
                    ItemRef::Input(idx) => {
                        let editor_unit = &mut vis.editor_unit;
                        if let Some(inp) = vis.custom_inputs.get_mut(*idx) {
                            if inp.view_kind.is_penis() && inp.image_url.is_some() {
                                ui.add_space(6.0);
                                model_toggle(ui, &mut inp.force_model);
                            }
                            ui.add_space(6.0);
                            let inp_sizes = inp
                                .character_data
                                .as_ref()
                                .map(|ch| ch.sizes.as_slice())
                                .unwrap_or(&[]);
                            edit_measurements_grid(
                                ui,
                                "stage_editor_input_grid",
                                palette,
                                inp.view_kind.is_penis()
                                    && (inp.force_model || inp.image_url.is_none()),
                                inp.view_kind.is_penis() || inp.view_kind.is_foot(),
                                editor_unit,
                                inp_sizes,
                                inp.base_height_cm,
                                &mut inp.scale,
                                &mut inp.height_cm,
                                Some(&mut inp.width_cm),
                                Some(&mut inp.weight_kg),
                            );
                        }
                    }
                    ItemRef::Builtin(_) => {}
                }

                // Footer: reorder buttons (inputs) + Remove button (non-target items)
                let show_reorder =
                    matches!(sel, ItemRef::Input(_)) && vis.custom_inputs.len() > 1;
                if !is_target || show_reorder {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if let ItemRef::Input(idx) = sel {
                            if vis.custom_inputs.len() > 1 {
                                if ui
                                    .add_enabled(idx > 0, egui::Button::new("←").small())
                                    .on_hover_text("Move left among your added inputs")
                                    .clicked()
                                {
                                    vis.custom_inputs.swap(idx, idx - 1);
                                    vis.selected = Some(ItemRef::Input(idx - 1));
                                }
                                if ui
                                    .add_enabled(
                                        idx + 1 < vis.custom_inputs.len(),
                                        egui::Button::new("→").small(),
                                    )
                                    .on_hover_text("Move right among your added inputs")
                                    .clicked()
                                {
                                    vis.custom_inputs.swap(idx, idx + 1);
                                    vis.selected = Some(ItemRef::Input(idx + 1));
                                }
                            }
                        }

                        if !is_target {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let rm = egui::Button::new(
                                        RichText::new("Remove")
                                            .small()
                                            .color(Color32::from_rgb(240, 110, 110)),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(240, 110, 110, 90),
                                    ))
                                    .corner_radius(4.0);
                                    if ui.add(rm).clicked() {
                                        match &sel {
                                            ItemRef::Input(idx) => {
                                                vis.remove_input(*idx);
                                            }
                                            ItemRef::SavedChar(name) => {
                                                vis.remove_saved_character(name);
                                            }
                                            ItemRef::Builtin(k) => {
                                                vis.selected_refs.remove(k);
                                            }
                                            ItemRef::Target => {}
                                        }
                                        vis.selected = None;
                                    }
                                },
                            );
                        }
                    });
                }
            });
        });
}

impl VisualizeState {
    fn has_item(&self, sel: &ItemRef) -> bool {
        match sel {
            ItemRef::Target => true,
            ItemRef::Input(i) => *i < self.custom_inputs.len(),
            ItemRef::SavedChar(name) => self.selected_saved_chars.contains(name),
            ItemRef::Builtin(k) => self.selected_refs.contains(k),
        }
    }
}
