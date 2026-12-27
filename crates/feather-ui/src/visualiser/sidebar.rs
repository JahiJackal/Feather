//! Left controls sidebar for the Measurement Visualiser:
//! - Measurement shape selector & quick actions
//! - Collapsible **Add Input** category to create custom ad-hoc comparison inputs on the fly
//! - Collapsible **Saved Characters** category with comparison checkboxes
//! - Collapsible built-in reference categories (Small Objects, People & Everyday, Famous Buildings)

use super::{
    inputs::{render_add_input_section, render_saved_characters_sidebar_section},
    saved_chars::CharacterViewKind,
};
use crate::fonts::bold_font_family;
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use crate::visualiser::stage::{
    format_short_metric, format_short_weight, StageLayoutMode, VisualizeMode,
};

use super::{RefCategory, RemoteImageState, TargetShape, VisualizeState, REF_OBJECTS};
use crate::visualize_presets::PresetHeightUnit;
use egui::{Color32, RichText, ScrollArea, Stroke, Ui};
use fchat_storage::{GeneralSettings, SavedVisualiserCharacter};

pub struct CustomStageInput {
    pub character: bool,
    pub label: String,
    pub height_cm: f64,
    pub base_height_cm: f64,
    pub scale: f64,
    pub width_cm: Option<f64>,
    pub weight_kg: f64,
    pub shape: TargetShape,
    pub view_kind: CharacterViewKind,
    pub character_data: Option<SavedVisualiserCharacter>,
    pub image_url: Option<String>,
    pub front_image_url: Option<String>,
    pub side_image_url: Option<String>,
    pub(super) shared_tones: Option<super::model::Tones>,
    pub force_model: bool,
    pub remote_state: RemoteImageState,
}

pub struct NewInputDraft {
    pub label: String,
    pub height_str: String,
    pub weight_str: String,
    pub unit: PresetHeightUnit,
    pub shape: TargetShape,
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
            image_url_str: String::new(),
            error: None,
        }
    }
}

/// Render the collapsible left-hand sidebar of the Visualiser modal.
/// Returns `true` if the user clicked **Manage Saved Characters...**.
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
                            } else {
                            // Target weight input when in Weight comparison mode
                            if vis.mode == VisualizeMode::Weight {
                                ui.label(
                                    RichText::new("Your Weight")
                                        .family(bold_font_family())
                                        .color(palette.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    super::views::weight_editor(&mut vis.target_kg).suffix(" kg"),
                                );
                                ui.add_space(8.0);
                            }

                            if vis.supports_horizontal_layouts() {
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
                                let mut side_view = vis.target_view.is_side_view();
                                if ui
                                    .checkbox(&mut side_view, "Side View")
                                    .on_hover_text(
                                        "Show figures from the side",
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
                            let penis_model = vis.is_penis_subject() && !vis.use_remote_image;
                            let foot_model = vis.is_foot_subject() && !vis.use_remote_image;
                            let selected_shape_label = if penis_model {
                                "Phallic (3D)".to_string()
                            } else if foot_model {
                                "Foot (3D)".to_string()
                            } else if vis.use_remote_image && vis.remote_image_url.is_some() {
                                "Linked Image".to_string()
                            } else {
                                vis.target_shape.label().to_string()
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
                                        }
                                        ui.separator();
                                    }
                                    for &sh in TargetShape::ALL {
                                        let is_sel = !vis.use_remote_image && vis.target_shape == sh;
                                        if ui.selectable_label(is_sel, sh.label()).clicked() {
                                            vis.select_shape(sh);
                                        }
                                    }
                                });

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.small_button("Auto-Pick").clicked() {
                                    vis.apply_smart_defaults();
                                }
                                if ui.small_button("Clear Refs").clicked() {
                                    vis.clear_references();
                                }
                            });
                            ui.add_space(4.0);
                            if ui
                                .small_button("Manage Saved Characters...")
                                .on_hover_text("View or remove saved comparison characters in Settings")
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
                                render_add_input_section(ui, now_secs, vis, palette);
                            });

                            // ─── 2. COLLAPSIBLE BUILT-IN CATEGORIES ───────────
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
                            }

                            // ─── 3. COLLAPSIBLE "SAVED CHARACTERS" CATEGORY ───
                            if !general.saved_visualiser_characters.is_empty() {
                                ui.add_space(4.0);
                                ui.separator();
                                render_saved_characters_sidebar_section(
                                    ui, vis, general, palette, actions,
                                );
                            }

                            // ─── 4. COLLAPSIBLE "UI OPTIONS" CATEGORY ─────────
                            ui.add_space(4.0);
                            ui.separator();
                            crate::visualiser::ui_options::render_ui_options_section(
                                ui,
                                &mut vis.ui_options,
                                palette,
                                (vis.mode != VisualizeMode::Volume).then_some(general),
                            );
                        });
                });

    open_preset_settings
}
