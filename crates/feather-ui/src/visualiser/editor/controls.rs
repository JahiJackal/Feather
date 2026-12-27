//! Reusable controls for the Visualiser's compact floating figure editor card:
//! auto-sizing sub-view dropdown (up to 4 visible options before scrolling), 3D model toggle,
//! and measurement grid.

use crate::theme::ThemePalette;
use crate::visualiser::saved_chars::CharacterViewKind;
use crate::visualiser::stage::{format_short_imperial, format_short_metric};
use crate::visualiser::state::EditorLengthUnit;
use crate::visualiser::views::{
    diameter_cm, estimate_phallic_weight_kg, weight_editor, MAX_KG, MIN_KG,
};
use egui::{Color32, Pos2, RichText, Stroke, Vec2};

pub(super) const SUB_VIEW_COMBO_W: f32 = 98.0;
const SUB_VIEW_MAX_VISIBLE: usize = 4;

pub(super) fn render_sub_view_combo(
    ui: &mut egui::Ui,
    salt: &str,
    active: CharacterViewKind,
    options: &[CharacterViewKind],
    palette: &ThemePalette,
) -> Option<CharacterViewKind> {
    let mut picked = active;
    let btn_h = 26.0_f32;
    let popup_id = ui.make_persistent_id((salt, active.category()));

    let (btn_rect, btn_resp) =
        ui.allocate_exact_size(Vec2::new(SUB_VIEW_COMBO_W, btn_h), egui::Sense::click());
    let is_open = ui.memory(|m| m.is_popup_open(popup_id));
    if btn_resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    let fill = if is_open || btn_resp.hovered() {
        palette.panel_bg
    } else {
        palette.sidebar_bg
    };
    let stroke_col = if is_open || btn_resp.hovered() {
        palette.accent
    } else {
        palette.border
    };
    let p = ui.painter();
    p.rect(
        btn_rect,
        6.0,
        fill,
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );
    p.text(
        Pos2::new(btn_rect.min.x + 8.0, btn_rect.center().y),
        egui::Align2::LEFT_CENTER,
        active.sub_view_label().unwrap_or(""),
        egui::FontId::proportional(11.5),
        palette.text_primary,
    );
    p.text(
        Pos2::new(btn_rect.max.x - 8.0, btn_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        if is_open { "▴" } else { "▾" },
        egui::FontId::proportional(10.0),
        palette.text_muted,
    );

    let visible_count = options.len().clamp(1, SUB_VIEW_MAX_VISIBLE);
    let row_h = 24.0_f32;
    let row_gap = 2.0_f32;
    let content_h =
        (visible_count as f32) * row_h + (visible_count.saturating_sub(1) as f32) * row_gap;
    let popup_est_h = content_h + 16.0;
    let space_below = ui.ctx().screen_rect().bottom() - btn_rect.bottom();
    let above_or_below = if space_below >= popup_est_h + 6.0 {
        egui::AboveOrBelow::Below
    } else {
        egui::AboveOrBelow::Above
    };

    egui::popup_above_or_below_widget(
        ui,
        popup_id,
        &btn_resp,
        above_or_below,
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let render_rows = |ui: &mut egui::Ui, picked: &mut CharacterViewKind| {
                ui.spacing_mut().item_spacing.y = row_gap;
                for &vk in options {
                    if let Some(lbl) = vk.sub_view_label() {
                        let selected = *picked == vk;
                        let item = egui::Button::new(
                            RichText::new(lbl).small().color(if selected {
                                Color32::WHITE
                            } else {
                                palette.text_primary
                            }),
                        )
                        .fill(if selected {
                            palette.accent
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(4.0)
                        .min_size(Vec2::new(ui.available_width(), row_h));
                        if ui.add(item).clicked() {
                            *picked = vk;
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                }
            };
            if options.len() > SUB_VIEW_MAX_VISIBLE {
                egui::ScrollArea::vertical()
                    .max_height(content_h)
                    .show(ui, |ui| render_rows(ui, &mut picked));
            } else {
                render_rows(ui, &mut picked);
            }
        },
    );

    (picked != active).then_some(picked)
}

pub(super) fn model_toggle(ui: &mut egui::Ui, enabled: &mut bool) -> bool {
    ui.checkbox(enabled, "Use 3D model")
        .on_hover_text("Use the 3D model for this figure instead of its linked image")
        .changed()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn edit_measurements_grid(
    ui: &mut egui::Ui,
    salt: &str,
    palette: &ThemePalette,
    phallic_model: bool,
    length_label: bool,
    unit: &mut EditorLengthUnit,
    sizes: &[fchat_storage::SavedVisualiserSize],
    base_cm: f64,
    scale: &mut f64,
    length: &mut f64,
    mut width: Option<&mut Option<f64>>,
    mut weight: Option<&mut f64>,
) {
    let base = if base_cm > 0.0 {
        base_cm
    } else {
        (*length).max(0.5)
    };
    egui::Grid::new(salt)
        .num_columns(2)
        .spacing([10.0, 5.0])
        .show(ui, |ui| {
            let old_scale = (*scale).max(0.001);
            let mut length_changed = false;
            let mut scale_changed = false;

            if !sizes.is_empty() {
                let default_h = sizes[0].height_cm.max(0.5);
                let active_idx = sizes.iter().position(|s| {
                    let s_scale = s.height_cm / default_h;
                    (s_scale - *scale).abs() <= (*scale * 0.015).max(0.005)
                });
                let selected_label = active_idx
                    .map(|i| sizes[i].name.as_str())
                    .unwrap_or("Custom");
                ui.label(RichText::new("Size").small().color(palette.text_muted));
                egui::ComboBox::from_id_salt((salt, "size_preset"))
                    .width(176.0)
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        for (idx, preset) in sizes.iter().enumerate() {
                            let target_scale =
                                (preset.height_cm / default_h).clamp(0.001, 100_000.0);
                            let text = format!("{} ({})", preset.name, preset.label);
                            if ui
                                .selectable_label(active_idx == Some(idx), text)
                                .clicked()
                            {
                                *scale = target_scale;
                                *length = (base * *scale).clamp(0.5, 1_000_000.0);
                                scale_changed = true;
                            }
                        }
                    });
                ui.end_row();
            }

            let primary_lbl = if length_label { "Length" } else { "Height" };
            ui.label(RichText::new(primary_lbl).small().color(palette.text_muted));
            let mut display_len = unit.from_cm(*length);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let hover_hint = format!(
                    "{} ({})",
                    format_short_imperial(*length),
                    format_short_metric(*length)
                );
                let resp = ui
                    .add(
                        egui::DragValue::new(&mut display_len)
                            .speed(unit.speed(length_label))
                            .range(unit.from_cm(0.5)..=unit.from_cm(1_000_000.0))
                            .max_decimals(unit.max_decimals()),
                    )
                    .on_hover_text(hover_hint);
                if resp.changed() {
                    let new_cm = unit.to_cm(display_len).clamp(0.5, 1_000_000.0);
                    *length = new_cm;
                    *scale = (new_cm / base).clamp(0.001, 100_000.0);
                    length_changed = true;
                }
                egui::ComboBox::from_id_salt((salt, "unit"))
                    .width(50.0)
                    .selected_text(unit.label())
                    .show_ui(ui, |ui| {
                        for &u in EditorLengthUnit::ALL {
                            ui.selectable_value(unit, u, u.label());
                        }
                    });
            });
            ui.end_row();

            ui.label(RichText::new("Scale").small().color(palette.text_muted));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let resp = ui.add(
                    egui::DragValue::new(scale)
                        .speed(0.01)
                        .range(0.001..=100_000.0)
                        .max_decimals(2)
                        .suffix("x"),
                );
                if resp.changed() {
                    *scale = (*scale).clamp(0.001, 100_000.0);
                    *length = (base * *scale).clamp(0.5, 1_000_000.0);
                    scale_changed = true;
                }
                if (*scale - 1.0).abs() > 0.005
                    && ui
                        .small_button("1x")
                        .on_hover_text("Reset scale to 1.0x")
                        .clicked()
                {
                    *scale = 1.0;
                    *length = base.clamp(0.5, 1_000_000.0);
                    scale_changed = true;
                }
            });
            ui.end_row();

            if length_changed || scale_changed {
                let ratio = (*scale).max(0.001) / old_scale;
                if let Some(w_opt) = width.as_deref_mut() {
                    if let Some(w) = w_opt {
                        *w = (*w * ratio).clamp(0.1, 1_000_000.0);
                    }
                }
                if let Some(kg) = weight.as_deref_mut() {
                    if phallic_model {
                        let w_val = width.as_deref().copied().flatten();
                        *kg = estimate_phallic_weight_kg(*length, w_val);
                    } else if *kg > 0.0 {
                        *kg = (*kg * ratio.powi(3)).clamp(MIN_KG, MAX_KG);
                    }
                }
            }

            if phallic_model {
                if let Some(w_opt) = width.as_deref_mut() {
                    use std::f64::consts::PI;
                    let girth_cm = diameter_cm(*length, *w_opt) * PI;
                    let imperial = unit.is_imperial();
                    let mut girth_display = if imperial { girth_cm / 2.54 } else { girth_cm };
                    let mut changed = length_changed || scale_changed;
                    ui.label(RichText::new("Girth").small().color(palette.text_muted));
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::DragValue::new(&mut girth_display)
                                    .speed(if imperial { 0.05 } else { 0.1 })
                                    .range(if imperial {
                                        (0.32 / 2.54)..=(1_000_000.0 / 2.54)
                                    } else {
                                        0.32..=1_000_000.0
                                    })
                                    .max_decimals(2)
                                    .suffix(if imperial { " in" } else { " cm" }),
                            )
                            .changed()
                        {
                            let new_girth_cm = if imperial {
                                girth_display * 2.54
                            } else {
                                girth_display
                            };
                            *w_opt = Some(new_girth_cm / PI);
                            changed = true;
                        }
                        if ui
                            .selectable_label(w_opt.is_none(), "Auto")
                            .on_hover_text("Estimate diameter from length")
                            .clicked()
                        {
                            *w_opt = None;
                            changed = true;
                        }
                    });
                    if changed {
                        if let Some(kg) = weight.as_deref_mut() {
                            *kg = estimate_phallic_weight_kg(*length, *w_opt);
                        }
                    }
                    ui.end_row();
                }
            }

            if let Some(kg) = weight {
                ui.label(RichText::new("Weight").small().color(palette.text_muted));
                ui.add(weight_editor(kg).suffix(" kg"));
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::measurements::{
        ProfileCompareContext, ProfileCompareEntry, ProfileCompareMode as Mode,
    };
    use crate::visualiser::{
        comparison::Comparison,
        references::TargetShape,
        saved_chars::{CharacterViewKind, DEFAULT_FOOT_CM},
        VisualizeState,
    };
    use fchat_storage::{GeneralSettings, SavedVisualiserCharacter};

    #[test]
    fn editor_length_units_roundtrip_accurately() {
        for &unit in EditorLengthUnit::ALL {
            let cm = 182.88; // exactly 6 ft / 72 in / 1.8288 m
            let displayed = unit.from_cm(cm);
            assert!((unit.to_cm(displayed) - cm).abs() < 1e-6);
        }
        assert!((EditorLengthUnit::Ft.from_cm(182.88) - 6.0).abs() < 1e-6);
        assert!((EditorLengthUnit::In.from_cm(25.4) - 10.0).abs() < 1e-6);
        assert!((EditorLengthUnit::M.from_cm(175.0) - 1.75).abs() < 1e-6);
    }

    #[test]
    fn character_scale_persists_across_person_foot_and_penis_views() {
        let entry = |cm: f64, width_cm: Option<f64>, shape| ProfileCompareEntry {
            cm,
            label: format!("{cm}cm"),
            shape,
            skin_tone: None,
            nail_color: None,
            foot_length_cm: Some(25.0),
            foot_label: Some("25cm".into()),
            sizes: Vec::new(),
            width_cm,
            image_url: None,
            side_image_url: None,
        };

        let mut vis = VisualizeState::default();
        vis.open_profile_compare(ProfileCompareContext {
            character_name: "Alice".into(),
            own_character_name: Some("Bob".into()),
            active_mode: Mode::Height,
            target_height: Some(entry(170.0, None, TargetShape::Female)),
            target_penis: Some(entry(20.0, Some(5.0), TargetShape::Phallic)),
            own_height: Some(entry(180.0, None, TargetShape::Male)),
            own_penis: Some(entry(18.0, Some(4.0), TargetShape::Phallic)),
            target_volume: None,
            own_volume: None,
        });

        // Scale Alice (Target) to 2x and Bob (Input 0) to 0.5x
        vis.apply_target_scale(2.0);
        vis.custom_inputs[0].apply_scale(0.5);
        assert!((vis.target_cm - 340.0).abs() < 1e-6);
        assert!((vis.custom_inputs[0].height_cm - 90.0).abs() < 1e-6);

        // Switch both to Foot: Alice's 25cm foot -> 50cm, Bob's 25cm foot -> 12.5cm
        let alice = vis.target_character_data.clone().unwrap();
        vis.set_target_view(CharacterViewKind::Foot, alice.clone());
        vis.set_input_view(0, CharacterViewKind::Foot);
        assert!((vis.target_scale - 2.0).abs() < 1e-6);
        assert!((vis.target_cm - 50.0).abs() < 1e-6);
        assert!((vis.custom_inputs[0].scale - 0.5).abs() < 1e-6);
        assert!((vis.custom_inputs[0].height_cm - 12.5).abs() < 1e-6);

        // Switch Alice to Penis: 20cm -> 40cm length, 5cm -> 10cm diameter
        vis.set_target_view(CharacterViewKind::Penis, alice.clone());
        assert!((vis.target_cm - 40.0).abs() < 1e-6);
        assert!((vis.target_width_cm.unwrap() - 10.0).abs() < 1e-6);

        // Saved character scaling applies across Person and Foot in Comparison::for_dialog
        let mut general = GeneralSettings::default();
        general
            .saved_visualiser_characters
            .push(SavedVisualiserCharacter {
                name: "Clara".into(),
                body_shape: "female".into(),
                skin_tone: None,
                nail_color: None,
                height_cm: Some(160.0),
                height_label: None,
                height_image_url: None,
                penis_length_cm: None,
                penis_diameter_cm: None,
                penis_label: None,
                penis_image_url: None,
                penis_side_image_url: None,
                foot_length_cm: None,
                foot_label: None,
                sizes: Vec::new(),
                volume_liters: None,
                volume_infinite: false,
                volume_tier: None,
            });
        vis.selected_saved_chars.insert("Clara".into());
        vis.saved_char_views
            .insert("Clara".into(), CharacterViewKind::Foot);
        vis.saved_char_scales.insert("Clara".into(), 2.0);
        let cmp = Comparison::for_dialog(&vis, &general);
        let clara = cmp
            .figures
            .iter()
            .find(|f| f.title == "Clara")
            .expect("Clara should be in comparison");
        assert!((clara.cm - DEFAULT_FOOT_CM * 2.0).abs() < 1e-6);
    }
}
