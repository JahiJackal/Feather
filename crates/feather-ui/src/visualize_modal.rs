//! Measurement visualiser dialog and on-demand media loading.
use crate::modals::{show_centered_modal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use crate::visualiser::{
    comparison::Comparison,
    detail,
    overlays::render_stage_overlays,
    saved_chars::clear_saved_char_cache,
    stage::{
        format_short_imperial, format_short_metric, format_short_weight,
        format_short_weight_imperial, VisualizeMode,
    },
    volume::{format_container_summary, format_short_volume_imperial, format_short_volume_metric},
    volume_display_subject,
};
pub(crate) use crate::visualiser::{references::infer_profile_shape, TargetShape, VisualizeState};
use egui::{Sense, Vec2};
use fchat_storage::GeneralSettings;
pub fn show_visualize_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    session: Option<&fchat_core::ChatSession>,
    general: &mut GeneralSettings,
    images: &mut crate::media::ImageCache,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let own_character = session.map(|s| s.own_character.as_str());
    let now_secs = ctx.input(|i| i.time);
    let mut open = true;
    let mut open_preset_settings = false;
    let vis = &mut modals.visualize;
    vis.ui_options.sync_default_background(palette.dark);

    if vis.mode != VisualizeMode::Volume && !vis.is_capturing() {
        if let Some(url) = vis
            .remote_image_url
            .as_deref()
            .filter(|_| vis.use_remote_image)
        {
            vis.remote_image_state.poll(ctx, url);
        }
        for input in &mut vis.custom_inputs {
            if input.force_model {
                continue;
            }
            if let Some(url) = input.image_url.as_deref() {
                input.remote_state.poll(ctx, url);
            }
        }
    }

    // Poll any in-flight canvas share auto-upload
    if let Some(rx) = &vis.share_upload_rx {
        match rx.try_recv() {
            Ok(Ok(url)) => {
                ctx.copy_text(url.clone());
                vis.share_status = Some((
                    "Uploaded & copied link to clipboard!".into(),
                    false,
                    now_secs + 4.5,
                ));
                vis.share_upload_rx = None;
            }
            Ok(Err(err)) => {
                vis.share_status = Some((format!("Upload failed: {err}"), true, now_secs + 6.0));
                vis.share_upload_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                vis.share_status = Some(("Upload cancelled.".into(), true, now_secs + 4.0));
                vis.share_upload_rx = None;
            }
        }
    }

    if let Some((_, _, exp)) = vis.share_status {
        if now_secs >= exp {
            vis.share_status = None;
        }
    }

    let (axis_metric, axis_imperial, lead) = match vis.mode {
        VisualizeMode::Length => (
            format_short_metric(vis.target_cm),
            format_short_imperial(vis.target_cm),
            vis.label.clone(),
        ),
        VisualizeMode::Weight => (
            format_short_weight(vis.target_kg),
            format_short_weight_imperial(vis.target_kg),
            format_short_weight(vis.target_kg),
        ),
        VisualizeMode::Volume => (
            format_short_volume_metric(vis.target_volume),
            format_short_volume_imperial(vis.target_volume),
            format_container_summary(vis.target_volume),
        ),
    };
    let display_subject = if vis.mode == VisualizeMode::Volume {
        volume_display_subject(vis)
    } else {
        vis.subject.clone()
    };
    let title = if let Some(subj) = &display_subject {
        format!(
            "Visualise: {subj} — {lead}  ({} • {})",
            axis_metric, axis_imperial
        )
    } else {
        format!("Visualise: {lead}  ({} • {})", axis_metric, axis_imperial)
    };

    // Match the Profile modal's 92% viewport dimensions so silhouettes & pictures have generous room
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() * 0.92)
        .min(screen.width() - 32.0)
        .max(320.0);
    let modal_h = (screen.height() * 0.92)
        .min(screen.height() - 32.0)
        .max(260.0);

    show_centered_modal(
        ctx,
        "visualize_measurement",
        title,
        [modal_w, modal_h],
        palette,
        &mut open,
        |ui| {
            let total_w = ui.available_width();
            let total_h = ui.available_height();

            // Full-window stage (click to select figures, drag to pan when zoomed, scroll to zoom).
            let (stage_rect, stage_resp) =
                ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click_and_drag());

            if !vis.is_capturing() {
                if stage_resp.hovered() {
                    let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                    if scroll_y.abs() > 0.1 {
                        let old_zoom = vis.stage_zoom;
                        let factor = (scroll_y * 0.0025).exp();
                        let new_zoom = (old_zoom * factor).clamp(
                            crate::visualiser::zoom::STAGE_ZOOM_MIN,
                            crate::visualiser::zoom::STAGE_ZOOM_MAX,
                        );
                        if (new_zoom - old_zoom).abs() > 1e-4 {
                            let anchor =
                                ctx.input(|i| i.pointer.hover_pos()).unwrap_or_else(|| {
                                    crate::visualiser::zoom::default_zoom_anchor(stage_rect, vis)
                                });
                            vis.stage_pan = crate::visualiser::zoom::zoom_around_anchor(
                                stage_rect,
                                old_zoom,
                                new_zoom,
                                vis.stage_pan,
                                anchor,
                            );
                            vis.stage_zoom = new_zoom;
                        }
                    }
                }
                if vis.stage_zoom > 1.0001 {
                    if stage_resp.dragged() {
                        vis.stage_pan = crate::visualiser::zoom::pan_stage_by_delta(
                            stage_rect,
                            vis.stage_zoom,
                            vis.stage_pan,
                            stage_resp.drag_delta(),
                        );
                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    } else if stage_resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                } else {
                    vis.stage_pan = Vec2::ZERO;
                }
            }

            let painter = ui.painter_at(stage_rect);
            detail::begin(ctx, vis.is_capturing());
            let mut build = |vis: &VisualizeState| {
                Comparison::for_dialog(vis, general).prepare(ctx, images, Some(vis), own_character)
            };
            if vis.is_capturing() {
                vis.capture_frame(&painter, stage_rect, now_secs, general, &mut build);
                if vis.is_capturing() {
                    detail::finish(ctx);
                    return;
                }
                ctx.request_repaint();
            }
            {
                let paint_rect = crate::visualiser::zoom::virtual_stage_rect(
                    stage_rect,
                    vis.stage_zoom,
                    vis.stage_pan,
                );
                let stage = build(vis);
                let hit_rects = stage.paint(&painter, paint_rect, vis.selected.as_ref(), None);
                crate::visualiser::hover::handle_stage_hover_and_click(
                    ctx,
                    &painter,
                    stage_rect,
                    &stage_resp,
                    &hit_rects,
                    &stage.ids,
                    vis,
                    palette,
                );
            }
            detail::finish(ctx);
            // Draw the controls on top of the graph (omitted during canvas capture so saved PNGs have zero UI).
            if !vis.is_capturing()
                && render_stage_overlays(ui, stage_rect, now_secs, vis, general, palette, actions)
            {
                open_preset_settings = true;
            }
        },
    );

    if open_preset_settings {
        vis.release_loaded_media();
        modals.settings_tab = crate::settings::SettingsTab::Visualiser;
        modals.open_settings(general);
    } else if !open {
        vis.release_loaded_media();
        clear_saved_char_cache(ctx);
        modals.dismiss();
    }
}
