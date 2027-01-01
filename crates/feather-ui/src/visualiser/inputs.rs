use super::measurements::LengthUnit;
use super::saved_chars::{character_supports_view, resolve_character_view, saved_character_volume};
use super::volume::format_container_summary;
use super::{
    references::TargetShape,
    saved_chars::CharacterViewKind,
    sidebar::CustomStageInput,
    stage::{format_short_imperial, format_short_metric, format_short_weight, VisualizeMode},
    RemoteImageState, VisualizeState,
};
use crate::visualize_presets::format_visualiser_bbcode;
use crate::{fonts::bold_font_family, modals::ModalAction, theme::ThemePalette};
use egui::{Color32, RichText, Ui};
use fchat_storage::GeneralSettings;
pub(super) fn render_saved_characters_sidebar_section(
    ui: &mut Ui,
    vis: &mut VisualizeState,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let default_view = vis.target_view;
    egui::CollapsingHeader::new(
        RichText::new(format!(
            "Saved Characters ({})",
            general.saved_visualiser_characters.len()
        ))
        .small()
        .family(bold_font_family())
        .color(palette.accent_hover),
    )
    .id_salt("vis_cat_saved_chars")
    .default_open(true)
    .show(ui, |ui| {
        let mut remove_idx: Option<usize> = None;
        for (idx, ch) in general.saved_visualiser_characters.iter().enumerate() {
            let mut checked = vis.selected_saved_chars.contains(&ch.name);
            let lbl = if vis.mode == VisualizeMode::Volume {
                if let Some((vol, _)) = saved_character_volume(ch) {
                    format!("{} ({})", ch.name, format_container_summary(vol))
                } else {
                    format!("{} (no volume)", ch.name)
                }
            } else {
                let view = vis
                    .saved_char_views
                    .get(&ch.name)
                    .copied()
                    .unwrap_or(default_view);
                if let Some((actual_view, res)) = resolve_character_view(ch, view) {
                    if vis.mode == VisualizeMode::Weight && res.weight_kg > 0.0 {
                        format!("{} ({})", ch.name, format_short_weight(res.weight_kg))
                    } else if actual_view.is_penis() {
                        format!("{} ({})", ch.name, format_short_imperial(res.height_cm))
                    } else {
                        format!("{} ({})", ch.name, format_short_metric(res.height_cm))
                    }
                } else {
                    ch.name.clone()
                }
            };
            let enabled = if vis.mode == VisualizeMode::Volume {
                saved_character_volume(ch).is_some()
            } else {
                CharacterViewKind::ALL
                    .iter()
                    .any(|&vk| character_supports_view(ch, vk))
            };
            ui.horizontal(|ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    if ui
                        .checkbox(&mut checked, RichText::new(lbl).small())
                        .changed()
                    {
                        if checked {
                            vis.selected_saved_chars.insert(ch.name.clone());
                            vis.saved_char_views
                                .entry(ch.name.clone())
                                .or_insert(default_view);
                        } else {
                            vis.remove_saved_character(&ch.name);
                        }
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text("Remove from Saved Characters")
                        .clicked()
                    {
                        remove_idx = Some(idx);
                    }
                });
            });
        }
        if let Some(idx) = remove_idx {
            let removed = general.saved_visualiser_characters.remove(idx);
            vis.remove_saved_character(&removed.name);
            actions.push(ModalAction::SaveGeneralSettings);
        }
    });
}

pub(super) fn render_add_input_section(
    ui: &mut Ui,
    now_secs: f64,
    vis: &mut VisualizeState,
    palette: &ThemePalette,
) {
    let draft = &mut vis.new_input_draft;
    ui.add(
        egui::TextEdit::singleline(&mut draft.label)
            .desired_width(ui.available_width())
            .hint_text("Name (e.g. Bob, Sword)"),
    );
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut draft.height_str)
                .desired_width(72.0)
                .hint_text("170"),
        );
        egui::ComboBox::from_id_salt("vis_new_input_unit_cb")
            .selected_text(draft.unit.label())
            .width(52.0)
            .show_ui(ui, |ui| {
                for &u in LengthUnit::ALL {
                    ui.selectable_value(&mut draft.unit, u, u.menu_label());
                }
            });
    });
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Weight:").small().color(palette.text_muted));
        ui.add(
            egui::TextEdit::singleline(&mut draft.weight_str)
                .desired_width(72.0)
                .hint_text("70"),
        );
        ui.label(RichText::new("kg").small().color(palette.text_muted));
    });
    ui.add_space(3.0);
    egui::ComboBox::from_id_salt("vis_new_input_shape_cb")
        .selected_text(draft.shape.label())
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for &sh in TargetShape::ALL {
                ui.selectable_value(&mut draft.shape, sh, sh.label());
            }
        });

    ui.add_space(3.0);
    ui.add(
        egui::TextEdit::singleline(&mut draft.image_url_str)
            .desired_width(ui.available_width())
            .hint_text("Image URL (optional, https://...)"),
    );

    ui.add_space(4.0);
    if ui
        .add(
            egui::Button::new(
                RichText::new("+ Add to Stage")
                    .small()
                    .color(Color32::WHITE),
            )
            .fill(palette.accent),
        )
        .clicked()
    {
        match draft.height_str.trim().parse::<f64>() {
            Ok(v)
                if (super::measurements::MIN_CM..=super::measurements::MAX_CM)
                    .contains(&draft.unit.to_cm(v)) =>
            {
                let cm = draft.unit.to_cm(v);
                let weight_kg = draft
                    .weight_str
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|w| w.is_finite() && *w > 0.0)
                    .map(|w| w.clamp(super::views::MIN_KG, super::views::MAX_KG))
                    .unwrap_or(0.0);
                let lbl = if draft.label.trim().is_empty() {
                    format!("{} {}", draft.height_str.trim(), draft.unit.label())
                } else {
                    draft.label.trim().to_string()
                };
                let url_trimmed = draft.image_url_str.trim();
                let image_url = if url_trimmed.is_empty() {
                    None
                } else {
                    Some(url_trimmed.to_string())
                };
                vis.custom_inputs.push(CustomStageInput {
                    character: false,
                    label: lbl,
                    height_cm: cm,
                    base_height_cm: cm,
                    scale: 1.0,
                    width_cm: None,
                    weight_kg,
                    shape: draft.shape,
                    view_kind: CharacterViewKind::for_shape(draft.shape, false),
                    character_data: None,
                    image_url: image_url.clone(),
                    front_image_url: image_url,
                    side_image_url: None,
                    colors: Default::default(),
                    shared_tones: None,
                    force_model: false,
                    remote_state: RemoteImageState::None,
                });
                draft.label.clear();
                draft.image_url_str.clear();
                draft.error = None;
            }
            _ => {
                draft.error =
                    Some("Enter a length from 0.01 mm to 93 Gly (93 billion light-years).".into());
            }
        }
    }

    if let Some(ref err) = draft.error {
        ui.label(
            RichText::new(err)
                .small()
                .color(Color32::from_rgb(235, 95, 95)),
        );
    }

    if !vis.custom_inputs.is_empty() {
        ui.add_space(4.0);
        let mut remove_idx: Option<usize> = None;
        for (idx, inp) in vis.custom_inputs.iter().enumerate() {
            ui.horizontal(|ui| {
                if matches!(inp.remote_state, RemoteImageState::Loading(_)) {
                    ui.spinner();
                }
                let measure = if vis.mode == VisualizeMode::Weight {
                    format_short_weight(inp.weight_kg)
                } else {
                    format_short_metric(inp.height_cm)
                };
                let lbl_resp = ui.label(
                    RichText::new(format!("{} ({})", inp.label, measure))
                        .small()
                        .color(if matches!(inp.remote_state, RemoteImageState::Error(_)) {
                            Color32::from_rgb(235, 95, 95)
                        } else {
                            palette.text_primary
                        }),
                );
                if let RemoteImageState::Error(ref err) = inp.remote_state {
                    lbl_resp.on_hover_text(format!("Image error: {err}"));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").on_hover_text("Remove input").clicked() {
                        remove_idx = Some(idx);
                    }
                    if let Some(ref url) = inp.image_url {
                        if let Some(bb) = format_visualiser_bbcode(url, inp.height_cm) {
                            if ui
                                .small_button("BB")
                                .on_hover_text(format!("Copy BBCode: {bb}"))
                                .clicked()
                            {
                                ui.ctx().copy_text(bb);
                                vis.share_status = Some((
                                    format!("Copied BBCode for \"{}\"!", inp.label),
                                    false,
                                    now_secs + 4.0,
                                ));
                            }
                        }
                    }
                });
            });
        }
        if let Some(idx) = remove_idx {
            vis.remove_input(idx);
        }
    }
}
