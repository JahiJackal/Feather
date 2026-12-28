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
    pub(super) fn paste_image(&mut self, id: egui::Id, conv_key: &str, menu_paste: bool) {
        let ctx = self.ctx;
        let keyboard_paste = image_shortcut(ctx, id);
        if !self.general.image_uploader.enabled
            || self.sess.active_conversation().kind == ConversationKind::Console
            || self.modals.active != ActiveModal::None
            || !(menu_paste || (keyboard_paste && ctx.memory(|m| m.has_focus(id))))
        {
            return;
        }
        if let Some((filename, bytes)) = uploader::read_clipboard_image() {
            self.chat_ui.uploader.start_upload(
                self.rt_handle,
                ctx.clone(),
                conv_key.to_owned(),
                uploader::UploadFile::Bytes(filename, bytes),
                self.general.image_uploader.clone(),
            );
        }
    }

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
        // Active upload progress bars for this conversation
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
                            let status_str = match &u.phase {
                                UploadPhase::Preparing => "Preparing upload...".into(),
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
                                UploadPhase::Error(_) => {
                                    if ui.small_button("×").clicked() {
                                        dismiss_upload_id = Some(u.id);
                                    }
                                    return;
                                }
                            };
                            ui.label(
                                RichText::new(status_str)
                                    .small()
                                    .color(palette.accent_hover),
                            );
                        });
                    });
                    if let UploadPhase::Error(message) = &u.phase {
                        ui.add(
                            egui::Label::new(RichText::new(message).color(palette.danger)).wrap(),
                        );
                    } else {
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
        // Drag & Drop media upload (hover overlay + dropped files)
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
                            "Drop image or video to upload",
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
                if let Some(file) = uploader::UploadFile::from_drop(file) {
                    uploader.start_upload(
                        rt_handle,
                        ctx.clone(),
                        conv_key.to_owned(),
                        file,
                        general.image_uploader.clone(),
                    );
                }
            }
        }

        pasted_url
    }
}

// egui-winit consumes the shortcut press, emitting Paste only for text. The
// release still arrives. Remember text (including URLs consumed by the editor)
// and ordinary V presses across frames so neither can trigger an upload.
fn image_shortcut(ctx: &egui::Context, id: egui::Id) -> bool {
    let key = id.with("skip_paste_release");
    let mut skip = ctx.data(|d| d.get_temp::<bool>(key).unwrap_or_default());
    let mut requested = false;
    ctx.input(|input| {
        for event in &input.raw.events {
            match event {
                egui::Event::Paste(text) if !text.is_empty() => skip = true,
                egui::Event::Key {
                    key: egui::Key::V,
                    pressed,
                    modifiers,
                    ..
                } => {
                    if *pressed {
                        skip = true;
                    } else {
                        requested |=
                            !skip && modifiers.command && !modifiers.shift && !modifiers.alt;
                        skip = false;
                    }
                }
                _ => {}
            }
        }
        skip &= input.modifiers.command || input.key_down(egui::Key::V);
    });
    ctx.data_mut(|d| d.insert_temp(key, skip));
    requested
}

#[cfg(test)]
mod tests {
    use super::image_shortcut;
    use egui::{Context, Event, Id, Key, Modifiers, RawInput};

    fn v(pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key {
            key: Key::V,
            physical_key: Some(Key::V),
            pressed,
            repeat: false,
            modifiers,
        }
    }

    fn frame(ctx: &Context, events: Vec<Event>) -> bool {
        ctx.begin_pass(RawInput {
            events,
            modifiers: Modifiers::COMMAND,
            ..Default::default()
        });
        // Simulate the editor consuming a URL before the upload check.
        ctx.input_mut(|i| i.events.retain(|ev| !matches!(ev, Event::Paste(_))));
        let requested = image_shortcut(ctx, Id::new("composer"));
        let _ = ctx.end_pass();
        requested
    }

    #[test]
    fn image_only_paste_uses_native_release_once() {
        let ctx = Context::default();
        assert!(frame(&ctx, vec![v(false, Modifiers::COMMAND)]));
        assert!(!frame(&ctx, vec![]));
    }

    #[test]
    fn text_paste_suppresses_only_its_own_release() {
        let ctx = Context::default();
        let release = v(false, Modifiers::COMMAND);
        assert!(!frame(
            &ctx,
            vec![Event::Paste("text".into()), release.clone()]
        ));
        assert!(!frame(
            &ctx,
            vec![Event::Paste("https://example.org".into())]
        ));
        assert!(!frame(&ctx, vec![release.clone()]));
        assert!(frame(&ctx, vec![release]));
    }

    #[test]
    fn typing_and_shift_paste_do_not_upload() {
        let ctx = Context::default();
        assert!(!frame(&ctx, vec![v(false, Modifiers::NONE)]));
        assert!(!frame(
            &ctx,
            vec![v(false, Modifiers::COMMAND | Modifiers::SHIFT)]
        ));
        assert!(!frame(&ctx, vec![v(true, Modifiers::NONE)]));
        assert!(!frame(&ctx, vec![v(false, Modifiers::COMMAND)]));
    }
}
