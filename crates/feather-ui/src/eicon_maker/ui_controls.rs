//! Shared aligned row helpers plus Border, Overlay, and Presets panels for Eicon Studio.

use super::presets::presets_path;
use super::state::EiconMakerState;
use super::{format_rgb_hex, parse_hex_rgb, ColorPreset, MAX_BORDER_WIDTH, MIN_BORDER_WIDTH};
use crate::fonts::bold_font_family;
use crate::modals::surface::inset_frame;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Vec2};

const HELP_BORDER: &str = "Optional outer border added around the full canvas before slicing.\n\
    Choose 'none' for no border, pick a preset color, or choose 'custom' to edit the HEX field or use the color swatch.\n\
    Thickness: 1–20 px (default: 5 px).";
const HELP_OVERLAY: &str = "Optional semi-transparent color tint composited over the full canvas before slicing.\n\
    0% is invisible, 100% is solid color.";
const HELP_PRESETS: &str = "Save and reload named configuration presets.\n\
    Presets store grid, frame shape, border, overlay, and fit settings in eicon_presets.json.";

/// Standard vertically centered form-row height that always matches or exceeds
/// ComboBox / TextEdit / Button height so nothing shifts the row midline mid-row.
pub(super) fn row_height(ui: &egui::Ui) -> f32 {
    let text = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.text_style_height(&egui::TextStyle::Button));
    (text + 2.0 * ui.spacing().button_padding.y + 4.0)
        .ceil()
        .max(ui.spacing().interact_size.y)
        .max(28.0)
}

/// Lay out a full-width form row with every label and control centered on the exact same vertical midline.
pub(super) fn form_row(ui: &mut egui::Ui, width: f32, contents: impl FnOnce(&mut egui::Ui)) {
    let h = row_height(ui);
    ui.allocate_ui_with_layout(
        Vec2::new(width, h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().interact_size.y = h;
            ui.set_min_height(h);
            contents(ui);
        },
    );
}

/// Render a left-aligned, vertically centered label with a fixed column width and optional hover tooltip.
pub(super) fn aligned_label(
    ui: &mut egui::Ui,
    min_width: f32,
    text: impl Into<egui::WidgetText>,
    tooltip: Option<&str>,
) {
    let h = ui.spacing().interact_size.y;
    let (rect, rect_resp) = ui.allocate_exact_size(Vec2::new(min_width, h), egui::Sense::hover());
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let lbl_resp = child.label(text);
    if let Some(tip) = tooltip {
        rect_resp.on_hover_text(tip);
        lbl_resp.on_hover_text(tip);
    }
}

pub(super) fn show_border_and_overlay_section(
    ui: &mut egui::Ui,
    em: &mut EiconMakerState,
    palette: &ThemePalette,
    inner_w: f32,
) {
    inset_frame(palette)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.label(
                RichText::new("Border & Overlay")
                    .family(bold_font_family())
                    .color(palette.text_primary),
            );
            ui.add_space(6.0);

            color_row(
                ui,
                palette,
                inner_w,
                "eicon_border",
                "Border:",
                HELP_BORDER,
                &mut em.config.border_color,
                &mut em.config.border_hex,
            );
            ui.add_space(5.0);
            form_row(ui, inner_w, |ui| {
                aligned_label(ui, 72.0, "Thickness:", Some(HELP_BORDER));
                ui.spacing_mut().slider_width = (ui.available_width() - 96.0).clamp(60.0, 280.0);
                ui.add(
                    egui::Slider::new(
                        &mut em.config.border_width,
                        MIN_BORDER_WIDTH..=MAX_BORDER_WIDTH,
                    )
                    .suffix(" px"),
                )
                .on_hover_text(HELP_BORDER);
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            color_row(
                ui,
                palette,
                inner_w,
                "eicon_overlay",
                "Overlay:",
                HELP_OVERLAY,
                &mut em.config.overlay_color,
                &mut em.config.overlay_hex,
            );
            ui.add_space(5.0);
            form_row(ui, inner_w, |ui| {
                aligned_label(ui, 72.0, "Opacity:", Some(HELP_OVERLAY));
                ui.spacing_mut().slider_width = (ui.available_width() - 96.0).clamp(60.0, 280.0);
                ui.add(egui::Slider::new(&mut em.config.overlay_opacity, 0..=100).suffix("%"))
                    .on_hover_text(HELP_OVERLAY);
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn color_row(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    inner_w: f32,
    id_salt: &str,
    label: &str,
    help: &str,
    selection: &mut ColorPreset,
    hex_str: &mut String,
) {
    let rh = row_height(ui);
    form_row(ui, inner_w, |ui| {
        aligned_label(ui, 72.0, label, Some(help));
        let prev = *selection;
        egui::ComboBox::from_id_salt((id_salt, "combo"))
            .width(102.0)
            .selected_text(selection.label())
            .show_ui(ui, |ui| {
                for preset in ColorPreset::ALL {
                    ui.selectable_value(selection, preset, preset.label());
                }
            })
            .response
            .on_hover_text(help);
        if *selection != prev {
            if let Some(preset_hex) = selection.preset_hex() {
                *hex_str = preset_hex.to_string();
            }
        }

        let is_custom = *selection == ColorPreset::Custom;
        ui.add_enabled(
            is_custom,
            egui::TextEdit::singleline(hex_str)
                .desired_width(86.0)
                .hint_text("#a03cff"),
        )
        .on_hover_text(help)
        .on_disabled_hover_text(help);

        let mut rgb = selection
            .preset_rgb()
            .or_else(|| parse_hex_rgb(hex_str).ok())
            .unwrap_or([160, 60, 255]);
        if ui
            .color_edit_button_srgb(&mut rgb)
            .on_hover_text("Pick a custom color")
            .changed()
        {
            *hex_str = format_rgb_hex(rgb);
            *selection = ColorPreset::Custom;
        }

        if is_custom && parse_hex_rgb(hex_str).is_err() {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width().max(60.0), rh),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(RichText::new("Use #RRGGBB").small().color(palette.danger));
                },
            );
        }
    });
}

pub(super) fn show_presets_section(
    ui: &mut egui::Ui,
    em: &mut EiconMakerState,
    palette: &ThemePalette,
    inner_w: f32,
) {
    let rh = row_height(ui);
    inset_frame(palette)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.label(
                RichText::new("Presets")
                    .family(bold_font_family())
                    .color(palette.text_primary),
            )
            .on_hover_text(HELP_PRESETS);
            ui.add_space(6.0);

            form_row(ui, inner_w, |ui| {
                aligned_label(ui, 54.0, "Name:", Some(HELP_PRESETS));
                let rem_w = ui.available_width().max(120.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(rem_w, rh),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if ui
                            .button("Save / Update")
                            .on_hover_text(HELP_PRESETS)
                            .clicked()
                        {
                            em.save_current_preset();
                        }
                        let edit_w = ui.available_width().max(80.0);
                        ui.add_sized(
                            [edit_w, rh - 2.0],
                            egui::TextEdit::singleline(&mut em.preset_name_input)
                                .hint_text("Preset name..."),
                        )
                        .on_hover_text(HELP_PRESETS);
                    },
                );
            });

            ui.add_space(5.0);
            form_row(ui, inner_w, |ui| {
                aligned_label(ui, 54.0, "Saved:", Some(HELP_PRESETS));
                let names: Vec<String> = em.presets.keys().cloned().collect();
                let selected_lbl = if em.selected_preset.is_empty() {
                    "(none)"
                } else {
                    em.selected_preset.as_str()
                };
                egui::ComboBox::from_id_salt("eicon_studio_preset_combo")
                    .width((inner_w - 245.0).clamp(130.0, 240.0))
                    .selected_text(selected_lbl)
                    .show_ui(ui, |ui| {
                        for name in &names {
                            ui.selectable_value(&mut em.selected_preset, name.clone(), name);
                        }
                    })
                    .response
                    .on_hover_text(HELP_PRESETS);
                let has_sel =
                    !em.selected_preset.is_empty() && em.presets.contains_key(&em.selected_preset);
                if ui.add_enabled(has_sel, egui::Button::new("Load")).clicked() {
                    em.load_selected_preset();
                }
                if em.confirm_delete_preset.as_deref() == Some(em.selected_preset.as_str())
                    && has_sel
                {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Confirm").color(Color32::WHITE))
                                .fill(palette.danger),
                        )
                        .clicked()
                    {
                        em.delete_selected_preset();
                    }
                    if ui.button("Cancel").clicked() {
                        em.confirm_delete_preset = None;
                    }
                } else if ui
                    .add_enabled(has_sel, egui::Button::new("Delete"))
                    .clicked()
                {
                    em.confirm_delete_preset = Some(em.selected_preset.clone());
                }
            });

            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Saved in: {}", presets_path().display()))
                        .small()
                        .color(palette.text_muted),
                )
                .truncate(),
            )
            .on_hover_text(presets_path().display().to_string());
        });
}
