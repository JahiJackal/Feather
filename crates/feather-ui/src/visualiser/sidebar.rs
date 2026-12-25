//! Left controls sidebar for the Measurement Visualiser:
//! - Measurement shape selector & quick actions
//! - Collapsible **Add Input** category to create custom ad-hoc comparison inputs on the fly
//! - Collapsible **Custom Presets** category with checkboxes and one-click **Copy BBCode** buttons
//! - Collapsible built-in reference categories (Small Objects, People & Everyday, Famous Buildings)

use crate::fonts::bold_font_family;
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use crate::visualiser::preset_cache::seed_preset_texture;
use crate::visualiser::stage::{
    format_short_metric, format_short_weight, StageLayoutMode, VisualizeMode,
};
use crate::visualize_modal::{
    RefCategory, RemoteImageState, TargetShape, VisualizeState, REF_OBJECTS,
};
use crate::visualize_presets::{
    format_preset_bbcode, format_visualiser_bbcode, DownloadedRemotePreset, PresetHeightUnit,
};
use egui::{Color32, RichText, ScrollArea, Stroke, Ui};
use fchat_storage::{CustomVisualiserPreset, GeneralSettings};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use uuid::Uuid;

pub struct CustomStageInput {
    pub label: String,
    pub height_cm: f64,
    pub width_cm: Option<f64>,
    pub weight_kg: f64,
    pub shape: TargetShape,
    pub custom_preset_id: Option<String>,
    pub image_url: Option<String>,
    pub front_image_url: Option<String>,
    pub side_image_url: Option<String>,
    pub remote_rx: Option<Receiver<Result<DownloadedRemotePreset, String>>>,
    pub remote_state: RemoteImageState,
}

pub struct NewInputDraft {
    pub label: String,
    pub height_str: String,
    pub weight_str: String,
    pub unit: PresetHeightUnit,
    pub shape: TargetShape,
    pub custom_preset_id: Option<String>,
    pub image_url_str: String,
    pub error: Option<String>,
}

impl Default for NewInputDraft {
    fn default() -> Self {
        Self {
            label: String::new(),
            height_str: "170".to_string(),
            weight_str: "70".to_string(),
            unit: PresetHeightUnit::Cm,
            shape: TargetShape::Male,
            custom_preset_id: None,
            image_url_str: String::new(),
            error: None,
        }
    }
}

/// Render the collapsible left-hand sidebar of the Visualiser modal.
/// Returns `true` if the user clicked **Manage Custom Presets...**.
pub fn render_visualiser_sidebar(
    ui: &mut Ui,
    now_secs: f64,
    vis: &mut VisualizeState,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) -> bool {
    let mut open_preset_settings = false;

    let sidebar_w = ui.available_width();
    let total_h = ui.available_height();

    let glass_fill = Color32::from_rgba_unmultiplied(
        palette.sidebar_bg.r(),
        palette.sidebar_bg.g(),
        palette.sidebar_bg.b(),
        210,
    );
    egui::Frame::new()
        .fill(glass_fill)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(10))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(if palette.dark { 120 } else { 40 }),
        })
        .show(ui, |ui| {
            ui.set_width(sidebar_w - 20.0);
            ui.set_min_height((total_h - 20.0).max(200.0));

                    ScrollArea::vertical()
                        .id_salt("vis_controls_scroll")
                        .max_height((total_h - 20.0).max(200.0))
                        .show(ui, |ui| {
                            if let Some((char_name, active_mode, has_h, has_p, has_v)) = vis
                                .profile_compare
                                .as_ref()
                                .map(|pc| {
                                    (
                                        pc.character_name.clone(),
                                        pc.active_mode,
                                        pc.target_height.is_some(),
                                        pc.target_penis.is_some(),
                                        pc.target_volume.is_some(),
                                    )
                                })
                                .filter(|(_, _, h, p, v)| *h || *p || *v)
                            {
                                ui.label(
                                    RichText::new(format!("Compare ({char_name})"))
                                        .family(bold_font_family())
                                        .color(palette.accent_hover),
                                );
                                ui.add_space(4.0);
                                let mut next_mode = active_mode;
                                egui::ComboBox::from_id_salt("vis_profile_compare_mode_cb")
                                    .selected_text(active_mode.label())
                                    .width(ui.available_width())
                                    .show_ui(ui, |ui| {
                                        if has_h {
                                            ui.selectable_value(
                                                &mut next_mode,
                                                crate::profile::measurements::ProfileCompareMode::Height,
                                                crate::profile::measurements::ProfileCompareMode::Height.label(),
                                            );
                                        }
                                        if has_p {
                                            ui.selectable_value(
                                                &mut next_mode,
                                                crate::profile::measurements::ProfileCompareMode::Penis,
                                                crate::profile::measurements::ProfileCompareMode::Penis.label(),
                                            );
                                        }
                                        if has_v {
                                            ui.selectable_value(
                                                &mut next_mode,
                                                crate::profile::measurements::ProfileCompareMode::Volume,
                                                crate::profile::measurements::ProfileCompareMode::Volume.label(),
                                            );
                                        }
                                    });
                                if next_mode != active_mode {
                                    vis.apply_profile_compare_mode(next_mode);
                                }
                                ui.add_space(6.0);
                                ui.separator();
                                ui.add_space(6.0);
                            }

                            if vis.mode == VisualizeMode::Volume {
                                crate::visualiser::volume_sidebar::render_volume_sidebar_controls(
                                    ui, vis, palette,
                                );
                                return;
                            }

                            ui.checkbox(&mut vis.avatar_only_cards, "Profile Pic Only")
                                .on_hover_text(
                                    "Show only the character's profile picture instead of the full measurement card",
                                );
                            ui.add_space(6.0);

                            // Target weight input when in Weight comparison mode
                            if vis.mode == VisualizeMode::Weight {
                                ui.label(
                                    RichText::new("Your Weight")
                                        .family(bold_font_family())
                                        .color(palette.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::DragValue::new(&mut vis.target_kg)
                                        .speed(1.0)
                                        .range(0.5..=2_000.0)
                                        .suffix(" kg")
                                        .max_decimals(1),
                                );
                                ui.add_space(8.0);
                            }

                            if vis.is_penis_mode() {
                                ui.label(
                                    RichText::new("View Mode")
                                        .family(bold_font_family())
                                        .color(palette.text_primary),
                                );
                                ui.add_space(4.0);
                                egui::Frame::new()
                                    .fill(palette.panel_bg)
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::same(3))
                                    .stroke(Stroke::new(1.0_f32, palette.border))
                                    .show(ui, |ui| {
                                        ui.set_width((ui.available_width() - 6.0).max(160.0));
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            let n = StageLayoutMode::ALL.len() as f32;
                                            let seg_w = ((ui.available_width() - 3.0 * (n - 1.0)) / n)
                                                .max(48.0);
                                            for &lm in StageLayoutMode::ALL {
                                                let active = vis.penis_layout == lm;
                                                let btn = egui::Button::new(
                                                    RichText::new(lm.label())
                                                        .small()
                                                        .strong()
                                                        .color(if active {
                                                            Color32::WHITE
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
                                                .min_size(egui::Vec2::new(seg_w, 22.0));
                                                if ui
                                                    .add(btn)
                                                    .on_hover_text(lm.tooltip())
                                                    .clicked()
                                                {
                                                    vis.penis_layout = lm;
                                                }
                                            }
                                        });
                                    });
                                ui.add_space(6.0);
                                let mut side_view = vis.penis_side_view;
                                if ui
                                    .checkbox(&mut side_view, "Side View")
                                    .on_hover_text(
                                        "Switch to the side-view silhouette and custom FPM side-view image",
                                    )
                                    .changed()
                                {
                                    vis.set_penis_side_view(side_view);
                                }
                                ui.add_space(8.0);
                            }

                            ui.label(
                                RichText::new("Your Measurement Shape")
                                    .family(bold_font_family())
                                    .color(palette.text_primary),
                            );
                            ui.add_space(4.0);
                            let selected_shape_label =
                                if vis.use_remote_image && vis.remote_image_url.is_some() {
                                    "Linked Image".to_string()
                                } else {
                                    vis.custom_target_preset_id
                                        .as_ref()
                                        .and_then(|cid| {
                                            general
                                                .custom_visualiser_presets
                                                .iter()
                                                .find(|p| &p.id == cid)
                                                .map(|p| format!("Custom: {}", p.name))
                                        })
                                        .unwrap_or_else(|| vis.target_shape.label().to_string())
                                };
                            egui::ComboBox::from_id_salt("vis_target_shape_cb")
                                .selected_text(selected_shape_label)
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    if vis.remote_image_url.is_some() {
                                        if ui
                                            .selectable_label(vis.use_remote_image, "Linked Image")
                                            .clicked()
                                        {
                                            vis.use_remote_image = true;
                                            vis.custom_target_preset_id = None;
                                        }
                                        ui.separator();
                                    }
                                    for &sh in TargetShape::ALL {
                                        let is_sel = !vis.use_remote_image
                                            && vis.custom_target_preset_id.is_none()
                                            && vis.target_shape == sh;
                                        if ui.selectable_label(is_sel, sh.label()).clicked() {
                                            vis.target_shape = sh;
                                            vis.custom_target_preset_id = None;
                                            vis.use_remote_image = false;
                                        }
                                    }
                                    if !general.custom_visualiser_presets.is_empty() {
                                        ui.separator();
                                        for preset in &general.custom_visualiser_presets {
                                            let is_sel = !vis.use_remote_image
                                                && vis.custom_target_preset_id.as_deref()
                                                    == Some(preset.id.as_str());
                                            let lbl = format!("Custom: {}", preset.name);
                                            if ui.selectable_label(is_sel, lbl).clicked() {
                                                vis.custom_target_preset_id =
                                                    Some(preset.id.clone());
                                                vis.use_remote_image = false;
                                            }
                                        }
                                    }
                                });

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.small_button("Auto-Pick").clicked() {
                                    vis.apply_smart_defaults();
                                }
                                if ui.small_button("Clear Refs").clicked() {
                                    vis.selected_refs.clear();
                                    vis.selected_custom_refs.clear();
                                    vis.custom_inputs.clear();
                                }
                            });
                            ui.add_space(4.0);
                            if ui
                                .small_button("Manage Custom Presets...")
                                .on_hover_text("Add or edit custom PNG/SVG presets in Settings")
                                .clicked()
                            {
                                open_preset_settings = true;
                            }

                            // ─── 1. COLLAPSIBLE "ADD INPUT" CATEGORY ──────────
                            ui.add_space(6.0);
                            ui.separator();
                            let add_title = if vis.custom_inputs.is_empty() {
                                "Add Input".to_string()
                            } else {
                                format!("Add Input ({})", vis.custom_inputs.len())
                            };
                            egui::CollapsingHeader::new(
                                RichText::new(add_title)
                                    .small()
                                    .family(bold_font_family())
                                    .color(palette.accent_hover),
                            )
                            .id_salt("vis_cat_add_input")
                            .default_open(false)
                            .show(ui, |ui| {
                                render_add_input_section(
                                    ui, now_secs, vis, general, palette, actions,
                                );
                            });

                            // ─── 2. COLLAPSIBLE "CUSTOM PRESETS" CATEGORY ─────
                            if !general.custom_visualiser_presets.is_empty() {
                                ui.add_space(4.0);
                                ui.separator();
                                egui::CollapsingHeader::new(
                                    RichText::new(format!(
                                        "Custom Presets ({})",
                                        general.custom_visualiser_presets.len()
                                    ))
                                    .small()
                                    .family(bold_font_family())
                                    .color(palette.accent_hover),
                                )
                                .id_salt("vis_cat_custom_presets")
                                .default_open(true)
                                .show(ui, |ui| {
                                    for preset in &general.custom_visualiser_presets {
                                        let mut checked =
                                            vis.selected_custom_refs.contains(&preset.id);
                                        let lbl = if vis.mode == VisualizeMode::Weight {
                                            format!(
                                                "{} ({})",
                                                preset.name,
                                                format_short_weight(preset.weight_kg)
                                            )
                                        } else {
                                            format!(
                                                "{} ({})",
                                                preset.name,
                                                format_short_metric(preset.height_cm)
                                            )
                                        };
                                        ui.horizontal(|ui| {
                                            if ui
                                                .checkbox(
                                                    &mut checked,
                                                    RichText::new(lbl).small(),
                                                )
                                                .changed()
                                            {
                                                if checked {
                                                    vis.selected_custom_refs
                                                        .insert(preset.id.clone());
                                                } else {
                                                    vis.selected_custom_refs.remove(&preset.id);
                                                }
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let bb_opt = format_preset_bbcode(preset);
                                                    let has_url = bb_opt.is_some();
                                                    let tip = match &bb_opt {
                                                        Some(bb) => format!("Copy BBCode to share: {bb}"),
                                                        None => "No image URL saved — set its URL in Settings → Visualiser to copy BBCode.".to_string(),
                                                    };
                                                    if ui
                                                        .add_enabled(
                                                            has_url,
                                                            egui::Button::new(
                                                                RichText::new("BBCode").small(),
                                                            ),
                                                        )
                                                        .on_hover_text(tip)
                                                        .on_disabled_hover_text(
                                                            "No image URL saved — set its URL in Settings → Visualiser to copy BBCode.",
                                                        )
                                                        .clicked()
                                                    {
                                                        if let Some(bb) = bb_opt {
                                                            ui.ctx().copy_text(bb);
                                                            vis.share_status = Some((
                                                                format!(
                                                                    "Copied BBCode for \"{}\"!",
                                                                    preset.name
                                                                ),
                                                                false,
                                                                now_secs + 4.0,
                                                            ));
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    }
                                });
                            }

                            // ─── 3. COLLAPSIBLE BUILT-IN CATEGORIES ───────────
                            let cats = [
                                (RefCategory::Small, "Small Objects", "vis_cat_small"),
                                (
                                    RefCategory::PeopleAndEveryday,
                                    "People & Everyday",
                                    "vis_cat_people",
                                ),
                                (
                                    RefCategory::Buildings,
                                    "Famous Buildings",
                                    "vis_cat_buildings",
                                ),
                            ];
                            for (cat, cat_title, salt) in cats {
                                ui.add_space(4.0);
                                ui.separator();
                                let selected_count = REF_OBJECTS
                                    .iter()
                                    .filter(|r| r.category == cat && vis.selected_refs.contains(&r.kind))
                                    .count();
                                let header_lbl = if selected_count > 0 {
                                    format!("{cat_title} ({selected_count})")
                                } else {
                                    cat_title.to_string()
                                };
                                egui::CollapsingHeader::new(
                                    RichText::new(header_lbl)
                                        .small()
                                        .family(bold_font_family())
                                        .color(palette.accent_hover),
                                )
                                .id_salt(salt)
                                .default_open(selected_count > 0 || cat == RefCategory::PeopleAndEveryday)
                                .show(ui, |ui| {
                                    for spec in REF_OBJECTS.iter().filter(|r| r.category == cat) {
                                        let mut checked = vis.selected_refs.contains(&spec.kind);
                                        let lbl = if vis.mode == VisualizeMode::Weight {
                                            format!(
                                                "{} ({})",
                                                spec.name,
                                                format_short_weight(spec.weight_kg)
                                            )
                                        } else {
                                            format!(
                                                "{} ({})",
                                                spec.name,
                                                format_short_metric(spec.height_cm)
                                            )
                                        };
                                        if ui
                                            .checkbox(&mut checked, RichText::new(lbl).small())
                                            .changed()
                                        {
                                            if checked {
                                                vis.selected_refs.insert(spec.kind);
                                            } else {
                                                vis.selected_refs.remove(&spec.kind);
                                            }
                                        }
                                    }
                                });
                            }
                        });
                });

    open_preset_settings
}

fn render_add_input_section(
    ui: &mut Ui,
    now_secs: f64,
    vis: &mut VisualizeState,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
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
                for u in PresetHeightUnit::ALL {
                    ui.selectable_value(&mut draft.unit, u, u.label());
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
    let shape_lbl = draft
        .custom_preset_id
        .as_ref()
        .and_then(|cid| {
            general
                .custom_visualiser_presets
                .iter()
                .find(|p| &p.id == cid)
                .map(|p| format!("Custom: {}", p.name))
        })
        .unwrap_or_else(|| draft.shape.label().to_string());
    egui::ComboBox::from_id_salt("vis_new_input_shape_cb")
        .selected_text(shape_lbl)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for &sh in TargetShape::ALL {
                let sel = draft.custom_preset_id.is_none() && draft.shape == sh;
                if ui.selectable_label(sel, sh.label()).clicked() {
                    draft.shape = sh;
                    draft.custom_preset_id = None;
                }
            }
            if !general.custom_visualiser_presets.is_empty() {
                ui.separator();
                for preset in &general.custom_visualiser_presets {
                    let sel = draft.custom_preset_id.as_deref() == Some(preset.id.as_str());
                    if ui
                        .selectable_label(sel, format!("Custom: {}", preset.name))
                        .clicked()
                    {
                        draft.custom_preset_id = Some(preset.id.clone());
                    }
                }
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
            egui::Button::new(RichText::new("+ Add to Stage").small().color(Color32::WHITE))
                .fill(palette.accent),
        )
        .clicked()
    {
        match draft.height_str.trim().parse::<f64>() {
            Ok(v) if v.is_finite() && v > 0.0 => {
                let cm = draft.unit.to_cm(v).max(0.5);
                let weight_kg = draft
                    .weight_str
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|w| w.is_finite() && *w > 0.0)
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
                    label: lbl,
                    height_cm: cm,
                    width_cm: None,
                    weight_kg,
                    shape: draft.shape,
                    custom_preset_id: draft.custom_preset_id.clone(),
                    image_url: image_url.clone(),
                    front_image_url: image_url,
                    side_image_url: None,
                    remote_rx: None,
                    remote_state: RemoteImageState::None,
                });
                draft.label.clear();
                draft.image_url_str.clear();
                draft.error = None;
            }
            _ => {
                draft.error = Some("Enter a valid positive number.".into());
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
        let mut save_idx: Option<usize> = None;
        for (idx, inp) in vis.custom_inputs.iter().enumerate() {
            ui.horizontal(|ui| {
                if matches!(inp.remote_state, RemoteImageState::Loading) {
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
                            if ui
                                .small_button("Save")
                                .on_hover_text("Save as a reusable URL-backed Custom Preset")
                                .clicked()
                            {
                                save_idx = Some(idx);
                            }
                        }
                    }
                });
            });
        }
        if let Some(idx) = save_idx {
            if let Some(inp) = vis.custom_inputs.get(idx) {
                if let Some(ref url) = inp.image_url {
                    let id = Uuid::new_v4().to_string();
                    if let RemoteImageState::Ready {
                        ref texture,
                        aspect,
                        ..
                    } = inp.remote_state
                    {
                        seed_preset_texture(ui.ctx(), &id, texture.clone(), aspect);
                    }
                    general.custom_visualiser_presets.push(CustomVisualiserPreset {
                        id,
                        name: inp.label.clone(),
                        height_cm: inp.height_cm,
                        weight_kg: 0.0,
                        image_path: PathBuf::new(),
                        source_url: Some(url.clone()),
                    });
                    actions.push(ModalAction::SaveGeneralSettings);
                    vis.share_status = Some((
                        format!("Saved \"{}\" as preset!", inp.label),
                        false,
                        now_secs + 4.0,
                    ));
                }
            }
        }
        if let Some(idx) = remove_idx {
            vis.custom_inputs.remove(idx);
        }
    }
}
