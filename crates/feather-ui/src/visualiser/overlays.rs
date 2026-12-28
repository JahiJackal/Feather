use super::{
    capture::ShareCapturePhase,
    editor::render_stage_editor,
    saved_chars::{find_saved_character, upsert_saved_character},
    stage::VisualizeMode,
    RemoteImageState, VisualizeState,
};
use crate::{modals::ModalAction, theme::ThemePalette};
use egui::Sense;
use egui::{Color32, Pos2, Rect, RichText, Vec2};
use fchat_storage::GeneralSettings;
pub(crate) fn render_stage_overlays(
    ui: &mut egui::Ui,
    stage_rect: Rect,
    now_secs: f64,
    vis: &mut VisualizeState,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) -> bool {
    let mut open_preset_settings = false;

    // Top-left: sidebar toggle (square button).
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(stage_rect.min.x + 8.0, stage_rect.min.y + 8.0),
            Vec2::new(28.0, 30.0),
        )),
        |ui| {
            let toggle_lbl = if vis.sidebar_open { "✕" } else { "☰" };
            let toggle = egui::Button::new(
                RichText::new(toggle_lbl)
                    .small()
                    .strong()
                    .color(palette.text_primary),
            )
            .fill(palette.panel_bg)
            .stroke(egui::Stroke::new(1.0_f32, palette.border))
            .corner_radius(6.0)
            .min_size(Vec2::splat(24.0));
            if ui
                .add(toggle)
                .on_hover_text("Toggle controls panel")
                .clicked()
            {
                vis.sidebar_open = !vis.sidebar_open;
            }
        },
    );

    // Top-center: segmented mode bar (Length | Weight | Volume), matching the Friends/Members bar.
    let seg_w = 78.0_f32;
    let tabs_w = (VisualizeMode::ALL.len() as f32) * seg_w + 14.0;
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(stage_rect.center().x - tabs_w * 0.5, stage_rect.min.y + 8.0),
            Vec2::new(tabs_w, 32.0),
        )),
        |ui| {
            egui::Frame::new()
                .fill(palette.sidebar_bg)
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(3))
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for m in VisualizeMode::ALL {
                            let selected = vis.mode == *m;
                            let btn =
                                egui::Button::new(RichText::new(m.label()).small().strong().color(
                                    if selected {
                                        Color32::WHITE
                                    } else {
                                        palette.text_muted
                                    },
                                ))
                                .fill(if selected {
                                    palette.accent
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(egui::Stroke::NONE)
                                .corner_radius(4.0)
                                .min_size(Vec2::new(seg_w, 22.0));
                            if ui
                                .add(btn)
                                .on_hover_text(match m {
                                    VisualizeMode::Length => "Compare lengths / heights",
                                    VisualizeMode::Weight => "Compare weights",
                                    VisualizeMode::Volume => "Compare cumshot / liquid volumes",
                                })
                                .clicked()
                                && !selected
                            {
                                vis.switch_mode(*m);
                            }
                        }
                    });
                });
        },
    );

    // Top-right: Save <Character> button & remote image loading/error feedback.
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(stage_rect.max.x - 360.0, stage_rect.min.y + 8.0),
            Vec2::new(352.0, 30.0),
        )),
        |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(ch) = vis.target_character_data.clone() {
                    if !ch.name.trim().is_empty() {
                        let already_saved =
                            find_saved_character(&general.saved_visualiser_characters, &ch.name)
                                .is_some();
                        let btn_text = if already_saved {
                            format!("↻ Update {}", ch.name)
                        } else {
                            format!("★ Save {}", ch.name)
                        };
                        let btn_fill = if already_saved {
                            palette.accent
                        } else {
                            Color32::from_rgb(46, 152, 92)
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(btn_text)
                                        .small()
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(btn_fill)
                                .corner_radius(6.0),
                            )
                            .on_hover_text(
                                "Save this character's measurements & images to your Saved Characters list",
                            )
                            .clicked()
                        {
                            let updated = upsert_saved_character(
                                &mut general.saved_visualiser_characters,
                                ch.clone(),
                            );
                            actions.push(ModalAction::SaveGeneralSettings);
                            let msg = if updated {
                                format!("Updated {} in Saved Characters!", ch.name)
                            } else {
                                format!("Saved {} to Saved Characters!", ch.name)
                            };
                            vis.share_status = Some((msg, false, now_secs + 4.0));
                        }
                    }
                }
                if vis.remote_image_url.is_some() && vis.use_remote_image {
                    match &vis.remote_image_state {
                        RemoteImageState::Loading(_) => {
                            ui.spinner();
                            ui.label(
                                RichText::new("Loading linked image...")
                                    .small()
                                    .color(palette.text_muted),
                            );
                        }
                        RemoteImageState::Error(err) => {
                            ui.label(
                                RichText::new(format!("Image error: {err}"))
                                    .small()
                                    .color(Color32::from_rgb(235, 95, 95)),
                            );
                        }
                        RemoteImageState::Ready { .. } | RemoteImageState::None => {}
                    }
                }
            });
        },
    );

    // Left sidebar overlay (when toggled open).
    if vis.sidebar_open {
        let sidebar_rect = Rect::from_min_max(
            Pos2::new(stage_rect.min.x + 8.0, stage_rect.min.y + 46.0),
            Pos2::new(stage_rect.min.x + 276.0, stage_rect.max.y - 8.0),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(sidebar_rect), |ui| {
            if crate::visualiser::sidebar::render_visualiser_sidebar(
                ui, now_secs, vis, general, palette, actions,
            ) {
                open_preset_settings = true;
            }
        });
    }

    // Bottom-right: round Share button (hidden during screenshot capture so saved images stay clean).
    let mut zoom_left = stage_rect.max.x - 288.0;
    if !vis.is_capturing() {
        let fab_size = 42.0_f32;
        let fab_center = Pos2::new(
            stage_rect.max.x - 16.0 - fab_size * 0.5,
            stage_rect.max.y - 16.0 - fab_size * 0.5,
        );
        let fab_rect = Rect::from_center_size(fab_center, Vec2::splat(fab_size));

        // Bottom-right Zoom slider pill directly to the left of the Share FAB
        let zoom_rect =
            super::zoom::render_zoom_controls(ui, stage_rect, fab_rect, vis, palette);
        zoom_left = zoom_rect.min.x - 16.0;

        // Status toast directly above the Zoom pill / Share FAB
        if let Some((ref msg, is_err, _)) = vis.share_status {
            let toast_col = if is_err {
                Color32::from_rgb(235, 95, 95)
            } else {
                Color32::from_rgb(46, 170, 102)
            };
            let toast_rect = Rect::from_min_max(
                Pos2::new(zoom_rect.min.x - 40.0, fab_rect.min.y - 34.0),
                Pos2::new(fab_rect.max.x, fab_rect.min.y - 6.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(toast_rect), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(24, 28, 36, 224))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).small().strong().color(toast_col));
                        });
                });
            });
        }

        // Round Share FAB with crisp vector share icon (3 connected nodes)
        let fab_resp = ui.allocate_rect(fab_rect, Sense::click());
        let fab_fill = if fab_resp.hovered() || vis.share_menu_open {
            palette.accent_hover
        } else {
            palette.accent
        };
        let p = ui.painter();
        p.circle_filled(
            fab_center + Vec2::new(0.0, 2.0),
            fab_size * 0.5,
            Color32::from_black_alpha(55),
        );
        p.circle_filled(fab_center, fab_size * 0.5, fab_fill);
        if vis.share_upload_rx.is_some() {
            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(fab_rect.shrink(10.0)),
                |ui| {
                    ui.spinner();
                },
            );
        } else {
            let n_left = fab_center + Vec2::new(-6.0, 0.0);
            let n_top = fab_center + Vec2::new(5.5, -6.5);
            let n_bot = fab_center + Vec2::new(5.5, 6.5);
            let stroke = egui::Stroke::new(2.0_f32, Color32::WHITE);
            p.line_segment([n_left, n_top], stroke);
            p.line_segment([n_left, n_bot], stroke);
            for pt in [n_left, n_top, n_bot] {
                p.circle_filled(pt, 3.0, Color32::WHITE);
            }
        }
        if fab_resp.on_hover_text("Share comparison").clicked() {
            vis.share_menu_open = !vis.share_menu_open;
        }

        // Floating 2-option Share menu directly above the FAB
        if vis.share_menu_open {
            let menu_w = 232.0_f32;
            let menu_h = 104.0_f32;
            let menu_rect = Rect::from_min_size(
                Pos2::new(fab_rect.max.x - menu_w, fab_rect.min.y - menu_h - 8.0),
                Vec2::new(menu_w, menu_h),
            );
            let has_uploader = crate::uploader::is_uploader_configured(&general.image_uploader);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(menu_rect), |ui| {
                egui::Frame::new()
                    .fill(palette.panel_bg)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::same(8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(90),
                    })
                    .show(ui, |ui| {
                        ui.set_width(menu_w - 16.0);
                        let img_sub = if has_uploader {
                            format!(
                                "Upload via {} & copy link",
                                crate::uploader::ImageUploadManager::active_provider_label(
                                    &general.image_uploader
                                )
                            )
                        } else {
                            "Save PNG & copy to clipboard".to_string()
                        };
                        let opt1 = egui::Button::new(
                            RichText::new(format!("🖼 Save Image\n{img_sub}"))
                                .small()
                                .color(palette.text_primary),
                        )
                        .fill(palette.sidebar_bg)
                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                        .corner_radius(6.0)
                        .min_size(Vec2::new(ui.available_width(), 38.0));
                        if ui.add(opt1).clicked() {
                            vis.share_menu_open = false;
                            vis.sidebar_open = false;
                            vis.selected = None;
                            vis.share_capture = ShareCapturePhase::DelayFirst;
                            ui.ctx().request_repaint();
                        }
                        ui.add_space(6.0);
                        let opt2 = egui::Button::new(
                            RichText::new("📋 BBCode\nEmbeds live comparison in Feather")
                                .small()
                                .color(palette.text_primary),
                        )
                        .fill(palette.sidebar_bg)
                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                        .corner_radius(6.0)
                        .min_size(Vec2::new(ui.available_width(), 38.0));
                        if ui.add(opt2).on_hover_text("Includes the colors of visible 3D models.").clicked() {
                            let bb =
                                crate::visualiser::share::encode_visualiser_bbcode(vis, general);
                            ui.ctx().copy_text(bb);
                            vis.share_menu_open = false;
                            vis.share_status =
                                Some(("Copied comparison BBCode!".into(), false, now_secs + 4.0));
                        }
                    });
            });
        }
    }

    // Compact floating editor card anchored at bottom-left (clear of sidebar & Share FAB).
    if vis.selected.is_some() {
        let left = if vis.sidebar_open {
            stage_rect.min.x + 284.0
        } else {
            stage_rect.min.x + 12.0
        };
        let max_right = zoom_left.max(left + 220.0);
        let card_w = 324.0_f32.min(max_right - left);
        let top = (stage_rect.max.y - 280.0).max(stage_rect.min.y + 46.0);
        let editor_rect = Rect::from_min_max(
            Pos2::new(left, top),
            Pos2::new(left + card_w, stage_rect.max.y - 12.0),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(editor_rect), |ui| {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                render_stage_editor(ui, card_w, vis, general, palette);
            });
        });
    }

    open_preset_settings
}
