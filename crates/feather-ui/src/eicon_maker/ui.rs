//! Centered modal UI for the built-in Eicon Studio tool.

use super::state::EiconMakerState;
use super::ui_controls::{
    aligned_label, form_row, row_height, show_border_and_overlay_section, show_presets_section,
};
use super::ui_preview::show_preview_and_log;
use super::{aspect_ratio_matches, CropMode, FrameShape, GridLayout, InputMode};
use crate::fonts::bold_font_family;
use crate::modals::surface::{body_height_before_actions, inset_frame, primary_button};
use crate::modals::{show_centered_modal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Stroke, Vec2};

const HELP_INPUT: &str = "Select or drag any GIF, PNG, JPG, or WebP file.\n\
    Eicon Studio automatically detects whether it is an animated GIF or static image \
    and picks the grid layout that crops the picture the least.";
const HELP_GRID: &str = "Choose the grid layout.\n\n\
    1x1 creates a single 100×100 eicon without slicing.\n\
    2x2 creates 4 output files.\n\
    3x3 creates 9 output files.\n\n\
    When you load a file, Eicon Studio automatically picks the arrangement that crops the least \
    (2x2 for square 1:1 images), and you can override it here anytime.";
const HELP_FRAME: &str = "Choose the output frame shape.\n\n\
    Square keeps normal 100×100 tiles and draws any border around the full grid before slicing.\n\
    Circle masks the full grid canvas first, draws the circular border, and then slices it.\n\
    Circle mode only works with square grids (1x1, 2x2, 3x3).";
const HELP_FIT: &str = "Crop to grid (default) crops every frame to the selected grid's aspect ratio; \
    drag on the preview to pan or adjust zoom.\n\
    Exact ratio enforces a matching input aspect ratio (within 3%).";

pub fn show_eicon_maker_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    modals.eicon_maker.ensure_loaded();
    modals.eicon_maker.poll(ctx);

    let dropped_path = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()));
    if let Some(path) = dropped_path {
        modals.eicon_maker.set_input_path(path);
    }
    let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());

    let mut open = true;
    show_centered_modal(
        ctx,
        "eicon_studio_modal",
        "Eicon Studio",
        [1160.0, 780.0],
        palette,
        &mut open,
        |ui| {
            let em = &mut modals.eicon_maker;
            // Leave comfortable vertical margin for the separator and bottom action buttons.
            let body_h = (body_height_before_actions(ui) - 6.0).max(160.0);
            let total_w = ui.available_width().floor();
            let gap = 12.0_f32;
            let left_w = ((total_w - gap) * 0.56).floor().max(260.0);
            let right_w = (total_w - gap - left_w).max(200.0);

            let (body_rect, _) =
                ui.allocate_exact_size(Vec2::new(total_w, body_h), egui::Sense::hover());

            let left_rect = egui::Rect::from_min_max(
                body_rect.min,
                egui::pos2(body_rect.left() + left_w, body_rect.bottom()),
            );
            let right_rect = egui::Rect::from_min_max(
                egui::pos2(left_rect.right() + gap, body_rect.top()),
                body_rect.max,
            );

            // Left scrollable settings column with explicit uniform card width.
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            left_ui.set_clip_rect(left_rect.expand(1.0));
            let left_card_inner_w = (left_w - 12.0 - 22.0).max(160.0);
            egui::ScrollArea::vertical()
                .id_salt("eicon_studio_controls_scroll")
                .max_width(left_w)
                .max_height(body_h)
                .auto_shrink([false, false])
                .show(&mut left_ui, |ui| {
                    ui.set_max_width(left_w - 12.0);
                    show_input_section(ui, em, palette, left_card_inner_w, actions);
                    ui.add_space(8.0);
                    show_grid_and_frame_section(ui, em, palette, left_card_inner_w);
                    ui.add_space(8.0);
                    show_border_and_overlay_section(ui, em, palette, left_card_inner_w);
                    ui.add_space(8.0);
                    show_presets_section(ui, em, palette, left_card_inner_w);
                    ui.add_space(4.0);
                });

            // Right preview + live log column strictly bounded to right_rect.
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            right_ui.set_clip_rect(right_rect.expand(1.0));
            let right_card_inner_w = (right_w - 22.0).max(160.0);
            show_preview_and_log(
                &mut right_ui,
                em,
                palette,
                right_card_inner_w,
                right_rect.bottom(),
            );

            ui.separator();
            show_action_bar(ui, em, palette, actions);
        },
    );

    if hovering_files {
        paint_drop_overlay(ctx, palette);
    }

    if !open {
        modals.dismiss();
    }
}

fn show_input_section(
    ui: &mut egui::Ui,
    em: &mut EiconMakerState,
    palette: &ThemePalette,
    inner_w: f32,
    actions: &mut Vec<ModalAction>,
) {
    let rh = row_height(ui);
    inset_frame(palette)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Input File")
                        .family(bold_font_family())
                        .color(palette.text_primary),
                )
                .on_hover_text(HELP_INPUT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let detected_text = match em.detected_mode() {
                        Some(InputMode::Gif) => {
                            RichText::new("Detected: GIF").small().color(palette.accent_hover)
                        }
                        Some(InputMode::Image) => {
                            RichText::new("Detected: Image").small().color(palette.accent_hover)
                        }
                        None => RichText::new("Auto-detects GIF, PNG, JPG & WebP")
                            .small()
                            .color(palette.text_muted),
                    };
                    ui.label(detected_text).on_hover_text(HELP_INPUT);
                });
            });
            ui.add_space(6.0);

            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, rh),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if ui
                        .button("Browse")
                        .on_hover_text("Choose a GIF, PNG, JPG, or WebP file")
                        .clicked()
                    {
                        actions.push(ModalAction::PickEiconMakerInput);
                    }
                    let edit_w = ui.available_width().max(80.0);
                    ui.add_sized(
                        [edit_w, rh - 2.0],
                        egui::TextEdit::singleline(&mut em.input_path)
                            .hint_text("Select or drag & drop a GIF, PNG, JPG, or WebP..."),
                    )
                    .on_hover_text(HELP_INPUT);
                },
            );

            ui.add_space(6.0);
            form_row(ui, inner_w, |ui| {
                aligned_label(
                    ui,
                    54.0,
                    RichText::new("Output:").small().color(palette.text_muted),
                    Some("Optional custom folder where generated eicons are saved."),
                );
                let rem_w = ui.available_width().max(120.0);
                let has_override = !em.output_dir_override.trim().is_empty();
                let hint = match em.detected_mode() {
                    Some(InputMode::Image) => format!(
                        "Default: eicon_image_output_{} next to input",
                        em.config.grid.label()
                    ),
                    _ => format!(
                        "Default: eicon_output_{} next to input",
                        em.config.grid.label()
                    ),
                };
                ui.allocate_ui_with_layout(
                    Vec2::new(rem_w, rh),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if has_override
                            && ui
                                .small_button("×")
                                .on_hover_text("Reset to default folder next to input")
                                .clicked()
                        {
                            em.output_dir_override.clear();
                        }
                        if ui
                            .button("Folder")
                            .on_hover_text("Choose a custom output directory")
                            .clicked()
                        {
                            actions.push(ModalAction::PickEiconMakerOutputDir);
                        }
                        let edit_w = ui.available_width().max(80.0);
                        ui.add_sized(
                            [edit_w, rh - 2.0],
                            egui::TextEdit::singleline(&mut em.output_dir_override).hint_text(hint),
                        )
                        .on_hover_text("Leave blank to save beside the input file.");
                    },
                );
            });
        });
}

fn show_grid_and_frame_section(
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
                RichText::new("Grid & Frame")
                    .family(bold_font_family())
                    .color(palette.text_primary),
            );
            ui.add_space(6.0);

            form_row(ui, inner_w, |ui| {
                aligned_label(ui, 44.0, "Grid:", Some(HELP_GRID));
                egui::ComboBox::from_id_salt("eicon_studio_grid")
                    .width(84.0)
                    .selected_text(em.config.grid.label())
                    .show_ui(ui, |ui| {
                        for grid in GridLayout::ALL {
                            ui.selectable_value(&mut em.config.grid, grid, grid.label());
                        }
                    })
                    .response
                    .on_hover_text(HELP_GRID);

                ui.add_space(16.0);

                aligned_label(ui, 50.0, "Frame:", Some(HELP_FRAME));
                egui::ComboBox::from_id_salt("eicon_studio_frame")
                    .width(96.0)
                    .selected_text(em.config.frame_shape.label())
                    .show_ui(ui, |ui| {
                        for shape in FrameShape::ALL {
                            ui.selectable_value(&mut em.config.frame_shape, shape, shape.label());
                        }
                    })
                    .response
                    .on_hover_text(HELP_FRAME);
            });

            ui.add_space(6.0);
            form_row(ui, inner_w, |ui| {
                aligned_label(ui, 44.0, "Fit:", Some(HELP_FIT));
                egui::ComboBox::from_id_salt("eicon_studio_crop_mode")
                    .width(120.0)
                    .selected_text(em.config.crop_mode.label())
                    .show_ui(ui, |ui| {
                        for cm in CropMode::ALL {
                            ui.selectable_value(&mut em.config.crop_mode, cm, cm.label());
                        }
                    })
                    .response
                    .on_hover_text(HELP_FIT);
            });

            if em.config.frame_shape == FrameShape::Circle && !em.config.grid.is_square() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Circle frame only works with square grids (1x1, 2x2, 3x3). Switch Frame to Square or choose a square grid.",
                    )
                    .small()
                    .color(palette.danger),
                );
            }

            if em.config.crop_mode == CropMode::Exact {
                if let Some(src) = &em.preview.source {
                    if !aspect_ratio_matches(
                        src.meta.orig_width,
                        src.meta.orig_height,
                        em.config.grid,
                    ) {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Aspect ratio mismatch: {} requires {}.",
                                    em.config.grid.label(),
                                    em.config.grid.ratio_label()
                                ))
                                .small()
                                .color(palette.danger),
                            );
                            if ui.small_button("Switch to Crop to grid").clicked() {
                                em.config.crop_mode = CropMode::Crop;
                            }
                        });
                    }
                }
            }
        });
}

fn show_action_bar(
    ui: &mut egui::Ui,
    em: &mut EiconMakerState,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let w = ui.available_width();
    let h = row_height(ui).max(28.0);
    ui.allocate_ui_with_layout(
        Vec2::new(w, h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let gen_label = if em.running {
                "Generating..."
            } else {
                "Generate Eicons"
            };
            if ui
                .add_enabled(!em.running, primary_button(gen_label, palette.accent))
                .clicked()
            {
                em.start_export(ui.ctx());
            }

            if em.running && ui.button("Cancel").clicked() {
                em.cancel_export();
            }

            if let Some(out_dir) = em.last_output_dir.clone() {
                if ui
                    .button("Open Output Folder")
                    .on_hover_text(out_dir.display().to_string())
                    .clicked()
                {
                    actions.push(ModalAction::OpenPath(out_dir));
                }
            }

            if let Some((msg, is_err)) = &em.status {
                let first_line = msg.lines().next().unwrap_or(msg);
                let col = if *is_err {
                    palette.danger
                } else {
                    palette.success
                };
                ui.add(egui::Label::new(RichText::new(first_line).small().color(col)).truncate())
                    .on_hover_text(msg);
            }
        },
    );
}

fn paint_drop_overlay(ctx: &egui::Context, palette: &ThemePalette) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("eicon_studio_drop_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            let painter = ui.painter();
            painter.rect_filled(
                screen,
                0.0,
                Color32::from_rgba_unmultiplied(12, 16, 26, 165),
            );
            let box_rect = egui::Rect::from_center_size(screen.center(), Vec2::new(360.0, 120.0));
            painter.rect_filled(box_rect, 12.0, palette.panel_bg);
            painter.rect_stroke(
                box_rect,
                12.0,
                Stroke::new(2.0_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
            painter.text(
                box_rect.center() - Vec2::new(0.0, 12.0),
                egui::Align2::CENTER_CENTER,
                "Drop file for Eicon Studio",
                egui::FontId::proportional(19.0),
                palette.text_primary,
            );
            painter.text(
                box_rect.center() + Vec2::new(0.0, 14.0),
                egui::Align2::CENTER_CENTER,
                "Accepts GIF, PNG, JPG, or WebP",
                egui::FontId::proportional(12.5),
                palette.accent_hover,
            );
        });
}
