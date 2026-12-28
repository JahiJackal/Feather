use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{RichText, Stroke};
use fchat_storage::GeneralSettings;

pub fn render(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let up = &mut general.image_uploader;
    ui.checkbox(
        &mut up.enabled,
        "Enable image and video uploads in conversations",
    );
    ui.add_space(4.0);

    let active_label = match up.active_provider.as_str() {
        "catbox" => "Catbox (catbox.moe)".to_string(),
        "imgchest" => "ImgChest (api.imgchest.com)".to_string(),
        other => format!("ShareX: {}", other.strip_prefix("sharex:").unwrap_or(other)),
    };
    ui.horizontal(|ui| {
        ui.label("Active Uploader:");
        egui::ComboBox::from_id_salt("img_uploader_provider_cb")
            .width(280.0)
            .selected_text(active_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut up.active_provider,
                    "catbox".to_string(),
                    "Catbox (catbox.moe)",
                );
                ui.selectable_value(
                    &mut up.active_provider,
                    "imgchest".to_string(),
                    "ImgChest (api.imgchest.com)",
                );
                for sx in &up.sharex_uploaders {
                    let name = sx.display_name();
                    let key = format!("sharex:{name}");
                    ui.selectable_value(&mut up.active_provider, key, format!("ShareX: {name}"));
                }
            });
        if ui
            .add_enabled(!modals.uploader_test_busy, egui::Button::new("Test Active"))
            .clicked()
        {
            actions.push(ModalAction::TestImageUploader(None));
        }
    });

    let mut video = up.supports_video();
    if ui
        .checkbox(&mut video, "Supports video (MP4 and WebM)")
        .changed()
    {
        up.video_support.insert(up.active_provider.clone(), video);
    }

    if modals.uploader_test_busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                RichText::new("Uploading test image...")
                    .small()
                    .color(palette.text_muted),
            );
        });
    } else if let Some(res) = &modals.uploader_test_result {
        match res {
            Ok(url) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("✓ Test succeeded:")
                            .small()
                            .color(palette.success),
                    );
                    if ui.link(RichText::new(url).small()).clicked() {
                        actions.push(ModalAction::OpenUrl(url.clone()));
                    }
                });
            }
            Err(err) => {
                ui.label(
                    RichText::new(format!("✗ Test failed: {err}"))
                        .small()
                        .color(palette.danger),
                );
            }
        }
    }

    ui.separator();
    ui.label(RichText::new("Built-in Providers").strong());
    ui.horizontal(|ui| {
        ui.label("Catbox Userhash (optional):");
        ui.add(
            egui::TextEdit::singleline(&mut up.catbox_userhash)
                .hint_text("Leave empty for anonymous Catbox uploads")
                .desired_width(280.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label("ImgChest API Key:");
        ui.add(
            egui::TextEdit::singleline(&mut up.imgchest_api_key)
                .password(true)
                .hint_text("Bearer token from imgchest.com")
                .desired_width(280.0),
        );
    });

    ui.separator();
    ui.horizontal(|ui| {
        ui.label(RichText::new("ShareX Custom Uploaders (.sxcu)").strong());
        if ui.button("📂 Import .sxcu File...").clicked() {
            actions.push(ModalAction::PickSxcuFile);
        }
    });
    ui.label(
        RichText::new(
            "Supports ShareX .sxcu JSON configs with RequestMethod, RequestURL, Headers, Arguments, FileFormName, and $json:...$ / {json:...} URL patterns.",
        )
        .small()
        .color(palette.text_muted),
    );
    if let Some((msg, is_err)) = &modals.sxcu_status {
        ui.label(RichText::new(msg).small().color(if *is_err {
            palette.danger
        } else {
            palette.success
        }));
    }

    let mut remove_idx: Option<usize> = None;
    let mut activate_key: Option<String> = None;
    let mut test_key: Option<String> = None;
    if up.sharex_uploaders.is_empty() {
        ui.label(
            RichText::new("No custom ShareX uploaders imported yet.")
                .small()
                .color(palette.text_muted),
        );
    } else {
        for (idx, sx) in up.sharex_uploaders.iter().enumerate() {
            let name = sx.display_name();
            let key = format!("sharex:{name}");
            let is_active = up.active_provider == key;
            egui::Frame::new()
                .fill(palette.sidebar_bg)
                .stroke(Stroke::new(
                    1.0_f32,
                    if is_active {
                        palette.accent
                    } else {
                        palette.border
                    },
                ))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .corner_radius(6.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&name).strong().color(if is_active {
                                palette.accent_hover
                            } else {
                                palette.text_primary
                            }));
                            ui.label(
                                RichText::new(format!("{} {}", sx.request_method, sx.request_url))
                                    .small()
                                    .color(palette.text_muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() {
                                remove_idx = Some(idx);
                            }
                            if ui
                                .add_enabled(
                                    !modals.uploader_test_busy,
                                    egui::Button::new("Test").small(),
                                )
                                .clicked()
                            {
                                test_key = Some(key.clone());
                            }
                            if !is_active && ui.small_button("Use").clicked() {
                                activate_key = Some(key.clone());
                            }
                        });
                    });
                });
        }
    }
    if let Some(k) = activate_key {
        up.active_provider = k;
    }
    if let Some(k) = test_key {
        actions.push(ModalAction::TestImageUploader(Some(k)));
    }
    if let Some(idx) = remove_idx {
        let removed_key = format!("sharex:{}", up.sharex_uploaders[idx].display_name());
        up.sharex_uploaders.remove(idx);
        up.video_support.remove(&removed_key);
        if up.active_provider == removed_key {
            up.active_provider = "catbox".into();
        }
    }

    egui::CollapsingHeader::new("Paste .sxcu JSON manually")
        .default_open(false)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut modals.sxcu_paste_buf)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY)
                    .code_editor()
                    .hint_text("Paste contents of a ShareX .sxcu file here..."),
            );
            if ui.button("Add Custom Uploader").clicked() {
                match crate::uploader::parse_sxcu(&modals.sxcu_paste_buf) {
                    Ok(cfg) => {
                        let name = cfg.display_name();
                        up.sharex_uploaders
                            .retain(|u| !u.display_name().eq_ignore_ascii_case(&name));
                        up.sharex_uploaders.push(cfg);
                        up.active_provider = format!("sharex:{name}");
                        modals.sxcu_paste_buf.clear();
                        modals.sxcu_status =
                            Some((format!("Imported ShareX uploader '{name}'."), false));
                    }
                    Err(err) => {
                        modals.sxcu_status = Some((err, true));
                    }
                }
            }
        });

    ui.separator();
    ui.label(RichText::new("Image Optimization & Link Format").strong());
    ui.checkbox(
        &mut up.optimize_images,
        "Smart optimize before upload (resize large images, opaque PNG → JPEG, preserve GIFs & alpha)",
    );
    if up.optimize_images {
        ui.horizontal(|ui| {
            ui.label("Max dimension (px):");
            ui.add(
                egui::DragValue::new(&mut up.max_dimension)
                    .range(256..=8192)
                    .speed(16),
            );
            ui.add_space(12.0);
            ui.label("JPEG Quality:");
            ui.add(egui::Slider::new(&mut up.jpeg_quality, 50..=100));
        });
    }
    ui.checkbox(
        &mut up.wrap_in_url_tag,
        "Wrap uploaded links in BBCode with an Image or Video label",
    );
}
