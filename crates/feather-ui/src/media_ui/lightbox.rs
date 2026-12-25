use super::{fit_media_size, ImageCache, MediaStatus, ModalAction, ThemePalette};
use egui::{Color32, RichText, ScrollArea, Sense, Stroke, Vec2};

/// Image viewer and on-demand original video player.
pub fn render_media_lightbox(
    ctx: &egui::Context,
    url: &str,
    zoom: &mut Option<f32>,
    palette: &ThemePalette,
    images: &mut ImageCache,
    actions: &mut Vec<ModalAction>,
) -> bool {
    let mut close_lightbox = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut status = images.get_or_load_media(ctx, url);
    let mut player = images.video_player(ctx, url, true);
    let thumbnail_only =
        player.is_none() && matches!(status, MediaStatus::Ready { is_video: true, .. });
    if let Some(video) = player.as_ref() {
        status = match video.texture() {
            Some(texture) => MediaStatus::Ready {
                size: texture.size().map(|v| v as u32),
                texture,
                is_video: true,
            },
            None => MediaStatus::Loading,
        };
    }
    let screen = ctx.screen_rect();

    egui::Area::new(crate::modals::state::scoped_id(
        ctx,
        "feather_embed_lightbox",
    ))
    .order(egui::Order::Foreground)
    .fixed_pos(screen.min)
    .show(ctx, |ui| {
        let backdrop_resp = ui.allocate_rect(screen, Sense::click());
        ui.painter()
            .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(8, 10, 18, 228));
        if backdrop_resp.clicked() {
            close_lightbox = true;
        }

        let margin = 24.0_f32;
        let content_rect = screen.shrink(margin);
        let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));

        content_ui.vertical(|ui| {
            // Top controls bar
            egui::Frame::new()
                .fill(palette.panel_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(7.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if let MediaStatus::Ready { size, is_video, .. } = &status {
                            let badge = if thumbnail_only {
                                "PREVIEW"
                            } else if *is_video {
                                "▶ VIDEO"
                            } else {
                                "🖼 IMAGE"
                            };
                            ui.label(
                                RichText::new(format!("{badge}  {} × {}", size[0], size[1]))
                                    .small()
                                    .color(if *is_video {
                                        palette.warning
                                    } else {
                                        palette.text_muted
                                    }),
                            );
                            ui.separator();
                        }

                        ui.selectable_value(zoom, None, "Fit");
                        ui.selectable_value(zoom, Some(1.0), "100%");
                        ui.selectable_value(zoom, Some(1.5), "150%");
                        ui.selectable_value(zoom, Some(2.0), "200%");

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✕ Close").clicked() {
                                close_lightbox = true;
                            }
                            if ui.button("🌐 Browser").clicked() {
                                actions.push(ModalAction::OpenUrl(url.to_string()));
                            }
                            if ui.button("📋 Copy Link").clicked() {
                                ui.ctx().copy_text(url.to_string());
                            }
                        });
                    });
                });

            ui.add_space(8.0);

            let footer = if player.is_some() { 92. } else { 32. };
            let stage_h = (ui.available_height() - footer).max(40.);
            let stage_w = ui.available_width().max(240.0);

            ScrollArea::both()
                .id_salt(("embed_lightbox_scroll", url))
                .max_height(stage_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| match status {
                        MediaStatus::Ready { texture, size, .. } => {
                            let disp = match *zoom {
                                None => fit_media_size(size, stage_w - 16.0, stage_h - 16.0),
                                Some(z) => Vec2::new((size[0] as f32) * z, (size[1] as f32) * z),
                            };
                            ui.add_space(((stage_h - disp.y) * 0.5).max(0.));
                            let img_resp = ui.add(
                                egui::Image::new((texture.id(), disp))
                                    .corner_radius(6.0)
                                    .sense(Sense::click()),
                            );
                            if img_resp.clicked() {
                                if let Some(video) = player.as_mut() {
                                    video.toggle(ui.ctx());
                                }
                            }
                            img_resp.context_menu(|ui| {
                                if ui.button("📋 Copy Link").clicked() {
                                    ui.ctx().copy_text(url.to_string());
                                    ui.close_menu();
                                }
                                if ui.button("🌐 Open in Browser").clicked() {
                                    actions.push(ModalAction::OpenUrl(url.to_string()));
                                    ui.close_menu();
                                }
                            });
                        }
                        MediaStatus::Loading if player.is_some() => {
                            ui.allocate_space(Vec2::new(1., stage_h));
                        }
                        MediaStatus::Loading => {
                            ui.add_space(24.0);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Loading media...");
                            });
                        }
                        MediaStatus::NotMedia => {
                            ui.colored_label(palette.danger, "Could not load media.");
                        }
                    });
                });

            ui.add_space(4.0);
            if let Some(video) = player.as_mut() {
                video.controls(ui);
            }
            if thumbnail_only {
                if ui
                    .link("Only a thumbnail is available. Play in browser")
                    .clicked()
                {
                    actions.push(ModalAction::OpenUrl(url.to_owned()));
                }
            } else {
                ui.label(
                    RichText::new(super::short_url_label(url))
                        .small()
                        .color(palette.text_muted),
                );
            }
        });
    });

    close_lightbox
}
