use super::{
    fit_media_size, preview_warning, short_url_label, BBCodeAction, ImageCache, MediaStatus,
    ThemePalette,
};
use crate::media::looks_like_media_url;
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::HashSet;

/// Render inline embedded image & video cards below a DM message.
/// Left-clicking an embed expands it in the in-app lightbox; right-clicking offers Copy Link / Open in Browser.
pub fn render_dm_media_embeds(
    ui: &mut Ui,
    urls: &[String],
    scope_id: &str,
    palette: &ThemePalette,
    images: &mut ImageCache,
    collapsed_embeds: &mut HashSet<String>,
) -> Option<BBCodeAction> {
    let mut action = None;
    for (idx, href) in urls.iter().enumerate() {
        let embed_key = format!("{scope_id}:emb:{idx}");
        if collapsed_embeds.contains(&embed_key) {
            if ui
                .small_button(
                    RichText::new(format!("▶ Show embed ({})", short_url_label(href)))
                        .color(palette.text_muted),
                )
                .clicked()
            {
                collapsed_embeds.remove(&embed_key);
            }
            continue;
        }

        match images.get_or_load_media(ui.ctx(), href) {
            MediaStatus::NotMedia => {
                if images.large_video(href) {
                    if ui.button("▶ Load full video (over 25 MB)").clicked() {
                        action = Some(BBCodeAction::OpenMediaLightbox(href.clone()));
                    }
                } else if images.missing_ffmpeg(href) && preview_warning::show(ui, palette) {
                    action = Some(BBCodeAction::OpenUrl(preview_warning::RELEASES.to_owned()));
                }
            }
            MediaStatus::Loading => {
                if let Some(known_size) = images.known_media_size(href) {
                    // Reserve the exact final embed card dimensions so reloading an evicted or
                    // previously-seen picture causes zero layout shift when the texture arrives.
                    let max_w = (ui.available_width() - 8.0).clamp(240.0, 560.0);
                    let disp = fit_media_size(known_size, max_w, 460.0);
                    egui::Frame::new()
                        .fill(palette.panel_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            let (rect, _resp) = ui.allocate_exact_size(disp, Sense::hover());
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                            child.set_clip_rect(ui.clip_rect().intersect(rect));
                            child.vertical_centered(|ui| {
                                let show_label = rect.height() >= 64.0 && rect.width() >= 140.0;
                                let content_h = if show_label { 40.0 } else { 18.0 };
                                ui.add_space(((rect.height() - content_h) * 0.5).max(2.0));
                                ui.spinner();
                                if show_label {
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(short_url_label(href))
                                                .small()
                                                .color(palette.text_muted),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                        });
                } else if looks_like_media_url(href) {
                    egui::Frame::new()
                        .fill(palette.panel_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(if crate::theme::is_compact(ui.ctx()) {
                            4.0
                        } else {
                            6.0
                        })
                        .inner_margin(crate::theme::density_margin(
                            ui.ctx(),
                            egui::Margin::symmetric(8, 6),
                        ))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(format!(
                                        "Loading media preview ({})...",
                                        short_url_label(href)
                                    ))
                                    .small()
                                    .color(palette.text_muted),
                                );
                            });
                        });
                }
            }
            MediaStatus::Ready {
                texture,
                size,
                is_video,
            } => {
                let max_w = (ui.available_width() - 8.0).clamp(240.0, 560.0);
                let disp = fit_media_size(size, max_w, 460.0);
                let card_id = ui.make_persistent_id(("dm_embed_card", &embed_key));

                let mut overlay_clicked = false;
                let mut open_browser = false;
                let mut hide_embed = false;

                egui::Frame::new()
                    .fill(palette.panel_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::ZERO)
                    .show(ui, |ui| {
                        let mut texture = texture;
                        let mut size = size;
                        let mut playing = false;
                        if is_video
                            && ui.is_rect_visible(egui::Rect::from_min_size(
                                ui.next_widget_position(),
                                disp,
                            ))
                        {
                            if let Some(frame) = images
                                .video_player(ui.ctx(), href, false)
                                .and_then(|p| p.texture())
                            {
                                size = frame.size().map(|v| v as u32);
                                texture = frame;
                                playing = true;
                            }
                        }
                        let resp = ui
                            .add(
                                egui::Image::new((texture.id(), disp))
                                    .corner_radius(7.0)
                                    .sense(Sense::click()),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let img_rect = resp.rect;

                        let is_hovered = ui
                            .ctx()
                            .pointer_hover_pos()
                            .map(|p| img_rect.contains(p))
                            .unwrap_or(false);
                        let hov_t =
                            ui.ctx()
                                .animate_bool_with_time(card_id.with("hov"), is_hovered, 0.12);

                        // Subtle bottom-left badge (always visible for videos; shown on hover for images)
                        if is_video || hov_t > 0.05 {
                            let alpha = if is_video {
                                210u8
                            } else {
                                (195.0 * hov_t) as u8
                            };
                            let badge_txt = if is_video {
                                format!(
                                    "▶ {}  {}×{}",
                                    if playing { "VIDEO" } else { "PREVIEW" },
                                    size[0],
                                    size[1]
                                )
                            } else {
                                format!("{}×{}", size[0], size[1])
                            };
                            let galley = ui.fonts(|f| {
                                f.layout_no_wrap(
                                    badge_txt,
                                    egui::FontId::proportional(11.0),
                                    Color32::from_rgba_unmultiplied(245, 247, 255, alpha.max(180)),
                                )
                            });
                            let pad = Vec2::new(7.0, 3.0);
                            let pill_sz = galley.size() + pad * 2.0;
                            let pill_rect = egui::Rect::from_min_size(
                                egui::pos2(img_rect.min.x + 8.0, img_rect.max.y - pill_sz.y - 8.0),
                                pill_sz,
                            );
                            ui.painter().rect_filled(
                                pill_rect,
                                5.0,
                                Color32::from_rgba_unmultiplied(10, 12, 20, alpha),
                            );
                            ui.painter()
                                .galley(pill_rect.min + pad, galley, Color32::WHITE);
                        }

                        // Hover-only top-right floating icon buttons (Open in Browser & Hide)
                        if hov_t > 0.05 {
                            let btn_sz = Vec2::splat(26.0);
                            let gap = 5.0_f32;
                            let margin = 8.0_f32;
                            let hide_rect = egui::Rect::from_min_size(
                                egui::pos2(
                                    img_rect.max.x - margin - btn_sz.x,
                                    img_rect.min.y + margin,
                                ),
                                btn_sz,
                            );
                            let browser_rect = egui::Rect::from_min_size(
                                egui::pos2(hide_rect.min.x - gap - btn_sz.x, hide_rect.min.y),
                                btn_sz,
                            );

                            let draw_icon_btn = |ui: &mut Ui,
                                                 rect: egui::Rect,
                                                 id_suffix: &str,
                                                 icon: &str,
                                                 tooltip: &str|
                             -> bool {
                                let b_resp = ui
                                    .interact(rect, card_id.with(id_suffix), Sense::click())
                                    .on_hover_text(tooltip)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let bg_a = if b_resp.hovered() {
                                    (235.0 * hov_t) as u8
                                } else {
                                    (185.0 * hov_t) as u8
                                };
                                let stroke_a = (120.0 * hov_t) as u8;
                                ui.painter().rect(
                                    rect,
                                    6.0,
                                    Color32::from_rgba_unmultiplied(14, 16, 26, bg_a),
                                    Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(255, 255, 255, stroke_a),
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    icon,
                                    egui::FontId::proportional(13.5),
                                    Color32::from_rgba_unmultiplied(
                                        245,
                                        247,
                                        255,
                                        (255.0 * hov_t) as u8,
                                    ),
                                );
                                b_resp.clicked()
                            };

                            if draw_icon_btn(
                                ui,
                                browser_rect,
                                "open_browser",
                                "↗",
                                "Open in browser",
                            ) {
                                open_browser = true;
                                overlay_clicked = true;
                            }
                            if draw_icon_btn(ui, hide_rect, "hide_embed", "✕", "Hide embed") {
                                hide_embed = true;
                                overlay_clicked = true;
                            }
                        }

                        if open_browser {
                            action = Some(BBCodeAction::OpenUrl(href.clone()));
                        } else if hide_embed {
                            collapsed_embeds.insert(embed_key.clone());
                        } else if resp.clicked() && !overlay_clicked {
                            action = Some(BBCodeAction::OpenMediaLightbox(href.clone()));
                        }

                        resp.context_menu(|ui| {
                            if ui.button("📋 Copy Link").clicked() {
                                ui.ctx().copy_text(href.clone());
                                ui.close_menu();
                            }
                            if ui.button("🔍 View Full Size").clicked() {
                                action = Some(BBCodeAction::OpenMediaLightbox(href.clone()));
                                ui.close_menu();
                            }
                            if ui.button("🌐 Open in Browser").clicked() {
                                action = Some(BBCodeAction::OpenUrl(href.clone()));
                                ui.close_menu();
                            }
                            if ui.button("✕ Hide Embed").clicked() {
                                collapsed_embeds.insert(embed_key.clone());
                                ui.close_menu();
                            }
                        });
                    });
            }
        }
    }
    action
}
