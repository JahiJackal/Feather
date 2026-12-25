use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::bbcode::editor::intercept_bbcode_url_paste;
use crate::modals::ActiveModal;
use crate::uploader;
use crate::uploader::{ImageUploadManager, UploadPhase};
use egui::{Color32, RichText, Stroke, Vec2};
use fchat_core::ConversationKind;
use std::sync::atomic::Ordering;

impl ChatView<'_> {
    pub(super) fn uploads(
        &mut self,
        ui: &mut egui::Ui,
        text_edit_id: egui::Id,
        conv_key: &str,
    ) -> bool {
        let ctx = self.ctx;
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let rt_handle = self.rt_handle;
        let modals = &mut *self.modals;
        let ChatUi { uploader, .. } = &mut *self.chat_ui;

        let conv_kind = sess.active_conversation().kind;
        // Active image upload progress bars for this conversation
        let mut dismiss_upload_id: Option<u64> = None;
        let active_for_conv: Vec<usize> = uploader
            .uploads
            .iter()
            .enumerate()
            .filter(|(_, u)| !u.is_test && u.target_conv_key == conv_key)
            .map(|(i, _)| i)
            .collect();
        for idx in active_for_conv {
            let u = &uploader.uploads[idx];
            let is_err = matches!(u.phase, UploadPhase::Error(_));
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(if is_err {
                    palette.warn_bg
                } else {
                    palette.panel_bg
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if is_err {
                        palette.danger
                    } else {
                        palette.accent
                    },
                ))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("⬆ {}", u.filename))
                                .small()
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("({})", u.provider_label))
                                .small()
                                .color(palette.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if is_err {
                                if ui.small_button("×").clicked() {
                                    dismiss_upload_id = Some(u.id);
                                }
                            }
                            let status_str = match &u.phase {
                                UploadPhase::Optimizing => "Optimizing image...".into(),
                                UploadPhase::Uploading => {
                                    let sent_kb = u.bytes_sent.load(Ordering::Relaxed) / 1024;
                                    let tot_kb =
                                        (u.total_bytes.load(Ordering::Relaxed) / 1024).max(1);
                                    let pct = (u.progress_fraction() * 100.0).round() as u32;
                                    format!("Uploading {sent_kb} / {tot_kb} KB ({pct}%)")
                                }
                                UploadPhase::WaitingResponse => {
                                    "Waiting for host response...".into()
                                }
                                UploadPhase::Error(e) => format!("Failed: {e}"),
                            };
                            ui.label(RichText::new(status_str).small().color(if is_err {
                                palette.danger
                            } else {
                                palette.accent_hover
                            }));
                        });
                    });
                    if !is_err {
                        ui.add_space(3.0);
                        ui.add(
                            egui::ProgressBar::new(u.progress_fraction())
                                .desired_height(6.0)
                                .animate(true)
                                .fill(palette.accent),
                        );
                    }
                });
        }
        if let Some(id) = dismiss_upload_id {
            uploader.dismiss(id);
        }

        // Full-width, full-bleed Chat Input filling everything below the toolbar
        ui.add_space(4.0);
        let pasted_url = intercept_bbcode_url_paste(
            ui.ctx(),
            text_edit_id,
            sess.active_conversation_mut().entered_text_mut(),
        );
        if !pasted_url
            && general.image_uploader.enabled
            && conv_kind != ConversationKind::Console
            && modals.active == ActiveModal::None
            && ctx.memory(|m| m.has_focus(text_edit_id))
        {
            // Detect Ctrl+V (without Shift) when no text was pasted — check OS clipboard for an image
            let (ctrl_v, has_text_paste) = ctx.input(|i| {
                let cv = (i.modifiers.ctrl || i.modifiers.mac_cmd)
                    && !i.modifiers.shift
                    && i.key_pressed(egui::Key::V);
                let txt = i.events.iter().any(|ev| match ev {
                    egui::Event::Paste(s) => !s.is_empty(),
                    _ => false,
                });
                (cv, txt)
            });
            if ctrl_v && !has_text_paste {
                if let Some((fname, img_bytes)) = uploader::read_clipboard_image() {
                    uploader.start_upload(
                        rt_handle,
                        ctx.clone(),
                        conv_key.to_owned(),
                        fname,
                        img_bytes,
                        general.image_uploader.clone(),
                    );
                }
            }
        }

        // Drag & Drop image upload (hover overlay + dropped files)
        if general.image_uploader.enabled
            && conv_kind != ConversationKind::Console
            && modals.active == ActiveModal::None
        {
            let hovered_files = ctx.input(|i| i.raw.hovered_files.clone());
            if !hovered_files.is_empty() {
                let screen = ctx.screen_rect();
                egui::Area::new(egui::Id::new("img_drop_overlay"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(screen.min)
                    .interactable(false)
                    .show(ctx, |ui| {
                        let painter = ui.painter();
                        painter.rect_filled(
                            screen,
                            0.0,
                            Color32::from_rgba_unmultiplied(12, 16, 26, 170),
                        );
                        let box_rect =
                            egui::Rect::from_center_size(screen.center(), Vec2::new(380.0, 140.0));
                        painter.rect_filled(box_rect, 12.0, palette.panel_bg);
                        painter.rect_stroke(
                            box_rect,
                            12.0,
                            Stroke::new(2.0_f32, palette.accent),
                            egui::StrokeKind::Inside,
                        );
                        let provider =
                            ImageUploadManager::active_provider_label(&general.image_uploader);
                        painter.text(
                            box_rect.center() - Vec2::new(0.0, 14.0),
                            egui::Align2::CENTER_CENTER,
                            "Drop image to upload",
                            egui::FontId::proportional(20.0),
                            palette.text_primary,
                        );
                        painter.text(
                            box_rect.center() + Vec2::new(0.0, 16.0),
                            egui::Align2::CENTER_CENTER,
                            format!("Uploading via {provider} → inserts link into chat"),
                            egui::FontId::proportional(13.0),
                            palette.accent_hover,
                        );
                    });
            }

            let dropped_files = ctx.input(|i| i.raw.dropped_files.clone());
            for file in dropped_files {
                if let Some(bytes) = file.bytes {
                    let fname = if file.name.is_empty() {
                        "dropped.png".to_string()
                    } else {
                        file.name.clone()
                    };
                    uploader.start_upload(
                        rt_handle,
                        ctx.clone(),
                        conv_key.to_owned(),
                        fname,
                        bytes.to_vec(),
                        general.image_uploader.clone(),
                    );
                } else if let Some(path) = file.path {
                    if uploader::is_supported_image_path(&path) {
                        if let Ok(bytes) = std::fs::read(&path) {
                            let fname = path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("dropped.png")
                                .to_string();
                            uploader.start_upload(
                                rt_handle,
                                ctx.clone(),
                                conv_key.to_owned(),
                                fname,
                                bytes,
                                general.image_uploader.clone(),
                            );
                        }
                    }
                }
            }
        }

        pasted_url
    }
}
