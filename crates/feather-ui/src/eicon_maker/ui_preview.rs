//! Right-column live preview stage (checkerboard, grid cut lines, crop drag) and log panel.

use super::state::EiconMakerState;
use super::ui_controls::{form_row, row_height};
use super::{
    aspect_ratio_matches, fit_zoom_for_dimensions, simplify_ratio, CropMode, MAX_CROP_ZOOM,
    MIN_CROP_ZOOM,
};
use crate::fonts::bold_font_family;
use crate::modals::surface::inset_frame;
use crate::theme::ThemePalette;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

pub(super) fn show_preview_and_log(
    ui: &mut egui::Ui,
    em: &mut EiconMakerState,
    palette: &ThemePalette,
    card_inner_w: f32,
    column_bottom: f32,
) {
    let preview_tex = em.preview.poll_and_prepare(ui.ctx(), &em.config).cloned();
    let meta = em.preview.source.as_ref().map(|s| s.meta.clone());
    let load_err = em.preview.load_error.clone();
    let loading = em.preview.is_loading();
    let column_h = (column_bottom - ui.cursor().top()).max(260.0);

    inset_frame(palette)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(card_inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Live Preview")
                        .family(bold_font_family())
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (cw, ch) = em.config.grid.canvas_size();
                    ui.label(
                        RichText::new(format!("{} · {cw}×{ch} px", em.config.grid.label()))
                            .small()
                            .color(palette.text_muted),
                    );
                });
            });
            ui.add_space(6.0);

            let stage_w = card_inner_w.max(160.0);
            let stage_h = (column_h * 0.46).clamp(180.0, 310.0).min(stage_w);
            let (stage_rect, stage_resp) =
                ui.allocate_exact_size(Vec2::new(stage_w, stage_h), Sense::click_and_drag());

            ui.painter().rect_filled(stage_rect, 6.0, palette.body_bg);
            ui.painter().rect_stroke(
                stage_rect,
                6.0,
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );

            if let Some(tex) = preview_tex {
                let (cw, ch) = em.config.grid.canvas_size();
                let aspect = cw as f32 / ch.max(1) as f32;
                let inner = stage_rect.shrink(10.0);
                let fit_w = inner.width().min(inner.height() * aspect);
                let fit_h = fit_w / aspect;
                let img_rect = Rect::from_center_size(inner.center(), Vec2::new(fit_w, fit_h));

                paint_checkerboard(ui.painter(), img_rect, palette.dark);
                ui.painter().image(
                    tex.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                paint_grid_overlay(
                    ui.painter(),
                    img_rect,
                    em.config.grid.cols(),
                    em.config.grid.rows(),
                );

                // Interactive crop pan by dragging on the preview when Crop mode is enabled.
                if em.config.crop_mode == CropMode::Crop && stage_resp.dragged() {
                    let delta = stage_resp.drag_delta();
                    let sens = 2.0 / fit_w.max(60.0);
                    em.config.crop_pan_x = (em.config.crop_pan_x - delta.x * sens).clamp(-1.0, 1.0);
                    em.config.crop_pan_y = (em.config.crop_pan_y - delta.y * sens).clamp(-1.0, 1.0);
                }
                if em.config.crop_mode == CropMode::Crop && stage_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
            } else if loading {
                ui.painter().text(
                    stage_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Loading preview...",
                    egui::FontId::proportional(13.0),
                    palette.text_muted,
                );
            } else if let Some(err) = load_err {
                ui.painter().text(
                    stage_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    err,
                    egui::FontId::proportional(12.0),
                    palette.danger,
                );
            } else {
                ui.painter().text(
                    stage_rect.center() - Vec2::new(0.0, 8.0),
                    egui::Align2::CENTER_CENTER,
                    "No file selected",
                    egui::FontId::proportional(13.5),
                    palette.text_muted,
                );
                ui.painter().text(
                    stage_rect.center() + Vec2::new(0.0, 12.0),
                    egui::Align2::CENTER_CENTER,
                    "Drop a GIF, PNG, JPG, or WebP here",
                    egui::FontId::proportional(11.5),
                    palette.text_muted,
                );
            }

            if let Some(m) = &meta {
                ui.add_space(6.0);
                let (rw, rh) = simplify_ratio(m.orig_width, m.orig_height);
                let matches = aspect_ratio_matches(m.orig_width, m.orig_height, em.config.grid);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{}×{} ({rw}:{rh})", m.orig_width, m.orig_height))
                            .small()
                            .color(palette.text_primary),
                    );
                    if m.is_gif {
                        ui.label(
                            RichText::new(format!(
                                "· GIF ({} frame{})",
                                m.total_frames,
                                if m.total_frames == 1 { "" } else { "s" }
                            ))
                            .small()
                            .color(palette.text_muted),
                        );
                    } else {
                        ui.label(
                            RichText::new("· Image")
                                .small()
                                .color(palette.text_muted),
                        );
                    }
                    let req = em.config.grid.ratio_label();
                    if em.config.crop_mode == CropMode::Crop {
                        ui.label(
                            RichText::new(format!("· Cropping to {req}"))
                                .small()
                                .color(palette.accent_hover),
                        );
                    } else if matches {
                        ui.label(
                            RichText::new(format!("· Matches {req}"))
                                .small()
                                .color(palette.success),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!("· Needs {req}"))
                                .small()
                                .color(palette.danger),
                        );
                    }
                });
            }

            if em.config.crop_mode == CropMode::Crop {
                ui.add_space(4.0);
                let rh = row_height(ui);
                let fit_dims = meta.as_ref().map(|m| (m.orig_width, m.orig_height));
                form_row(ui, card_inner_w, |ui| {
                    ui.label(RichText::new("Crop zoom:").small().color(palette.text_muted))
                        .on_hover_text(
                            "Zoom out below 1.0× to fit the entire image inside the grid, \
                             or zoom in above 1.0× to crop closer.",
                        );
                    let rem_w = ui.available_width().max(110.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(rem_w, rh),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui
                                .small_button("Reset")
                                .on_hover_text("Reset crop pan and zoom to 1.00× (fill)")
                                .clicked()
                            {
                                em.config.crop_pan_x = 0.0;
                                em.config.crop_pan_y = 0.0;
                                em.config.crop_zoom = 1.0;
                            }
                            if let Some((w, h)) = fit_dims {
                                if ui
                                    .small_button("Fit")
                                    .on_hover_text("Zoom out so the entire image fits inside the grid")
                                    .clicked()
                                {
                                    em.config.crop_pan_x = 0.0;
                                    em.config.crop_pan_y = 0.0;
                                    em.config.crop_zoom =
                                        fit_zoom_for_dimensions(w, h, em.config.grid);
                                }
                            }
                            let slider_space = (ui.available_width() - 78.0).clamp(48.0, 220.0);
                            ui.spacing_mut().slider_width = slider_space;
                            ui.add(
                                egui::Slider::new(
                                    &mut em.config.crop_zoom,
                                    MIN_CROP_ZOOM..=MAX_CROP_ZOOM,
                                )
                                .fixed_decimals(2)
                                .suffix("×"),
                            );
                        },
                    );
                });
                ui.add(
                    egui::Label::new(
                        RichText::new("Drag directly on the preview to pan the crop region.")
                            .small()
                            .color(palette.text_muted),
                    )
                    .wrap(),
                );
            }
        });

    ui.add_space(8.0);

    // Log panel filling the remaining height cleanly within column_bottom.
    let remaining_outer_h = (column_bottom - ui.cursor().top()).max(96.0);
    inset_frame(palette)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(card_inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Log")
                        .family(bold_font_family())
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Clear")
                        .on_hover_text("Clear export log")
                        .clicked()
                    {
                        em.log_lines.clear();
                    }
                });
            });
            ui.add_space(4.0);

            let inner_log_w = (card_inner_w - 18.0).max(120.0);
            let scroll_h = (remaining_outer_h - 68.0).max(52.0);
            egui::Frame::new()
                .fill(palette.body_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(inner_log_w);
                    egui::ScrollArea::vertical()
                        .id_salt("eicon_studio_log_scroll")
                        .max_width(inner_log_w)
                        .max_height(scroll_h)
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if em.log_lines.is_empty() {
                                ui.label(
                                    RichText::new(
                                        "Export progress and tile file sizes will appear here.",
                                    )
                                    .small()
                                    .color(palette.text_muted),
                                );
                            } else {
                                let text = em.log_lines.join("\n");
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(text)
                                            .monospace()
                                            .size(11.5)
                                            .color(palette.text_primary),
                                    )
                                    .wrap(),
                                );
                            }
                        });
                });
        });
}

fn paint_checkerboard(painter: &egui::Painter, rect: Rect, dark: bool) {
    let cell = 10.0_f32;
    let c1 = if dark {
        Color32::from_rgb(38, 41, 48)
    } else {
        Color32::from_rgb(228, 230, 235)
    };
    let c2 = if dark {
        Color32::from_rgb(52, 56, 66)
    } else {
        Color32::from_rgb(206, 210, 218)
    };
    painter.rect_filled(rect, 0.0, c1);
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 1 {
                let min_x = rect.left() + c as f32 * cell;
                let min_y = rect.top() + r as f32 * cell;
                let tile = Rect::from_min_max(
                    Pos2::new(min_x, min_y),
                    Pos2::new((min_x + cell).min(rect.right()), (min_y + cell).min(rect.bottom())),
                );
                painter.rect_filled(tile, 0.0, c2);
            }
        }
    }
}

fn paint_grid_overlay(painter: &egui::Painter, rect: Rect, cols: u32, rows: u32) {
    let line_dark = Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 145));
    let line_light = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 190));

    for c in 1..cols {
        let x = rect.left() + rect.width() * (c as f32 / cols as f32);
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], line_dark);
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], line_light);
    }
    for r in 1..rows {
        let y = rect.top() + rect.height() * (r as f32 / rows as f32);
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], line_dark);
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], line_light);
    }

    if cols * rows > 1 {
        let mut num = 1u32;
        for r in 0..rows {
            for c in 0..cols {
                let x = rect.left() + rect.width() * (c as f32 / cols as f32) + 6.0;
                let y = rect.top() + rect.height() * (r as f32 / rows as f32) + 5.0;
                let badge = Rect::from_min_size(Pos2::new(x, y), Vec2::new(16.0, 15.0));
                painter.rect_filled(badge, 3.0, Color32::from_rgba_unmultiplied(12, 14, 20, 155));
                painter.text(
                    badge.center(),
                    egui::Align2::CENTER_CENTER,
                    num.to_string(),
                    egui::FontId::proportional(10.0),
                    Color32::WHITE,
                );
                num += 1;
            }
        }
    }
}
