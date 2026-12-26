//! Reusable controls for the Visualiser's compact floating figure editor card:
//! auto-sizing sub-view dropdown (up to 4 visible options before scrolling), 3D model toggle,
//! and measurement grid.

use crate::theme::ThemePalette;
use crate::visualiser::saved_chars::CharacterViewKind;
use crate::visualiser::views::{diameter_cm, estimate_phallic_weight_kg, weight_editor};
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
    length: &mut f64,
    width: &mut Option<f64>,
    weight: &mut f64,
) {
    egui::Grid::new(salt)
        .num_columns(2)
        .spacing([10.0, 5.0])
        .show(ui, |ui| {
            let primary_lbl = if length_label { "Length" } else { "Height" };
            ui.label(RichText::new(primary_lbl).small().color(palette.text_muted));
            let length_changed = ui
                .add(
                    egui::DragValue::new(length)
                        .speed(if length_label { 0.1 } else { 1. })
                        .range(0.5..=1_000_000.)
                        .max_decimals(1)
                        .suffix(" cm"),
                )
                .changed();
            ui.end_row();

            if phallic_model {
                use std::f64::consts::PI;
                let mut girth = diameter_cm(*length, *width) * PI;
                let mut changed = length_changed;
                ui.label(RichText::new("Girth").small().color(palette.text_muted));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::DragValue::new(&mut girth)
                                .speed(0.1)
                                .range(0.32..=1_000_000.)
                                .max_decimals(2)
                                .suffix(" cm"),
                        )
                        .changed()
                    {
                        *width = Some(girth / PI);
                        changed = true;
                    }
                    if ui
                        .selectable_label(width.is_none(), "Auto")
                        .on_hover_text("Estimate diameter from length")
                        .clicked()
                    {
                        *width = None;
                        changed = true;
                    }
                });
                if changed {
                    *weight = estimate_phallic_weight_kg(*length, *width);
                }
                ui.end_row();
            }

            ui.label(RichText::new("Weight").small().color(palette.text_muted));
            ui.add(weight_editor(weight).suffix(" kg"));
            ui.end_row();
        });
}
