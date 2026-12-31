use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
mod destinations;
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

    destinations::render(ui, up, modals, actions, palette);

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
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("ShareX Custom Uploaders (.sxcu)").strong());
        if ui.button("📂 Import .sxcu File...").clicked() {
            actions.push(ModalAction::PickSxcuFile);
        }
    });
    ui.label(
        RichText::new(
            "Import only trusted configs. URL and ErrorMessage support {response}, {header:Location}, {json:data.url} and {regex:pattern|group}.",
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
        modals.uploader_test_result = None;
        up.active_provider = k;
    }
    if let Some(k) = test_key {
        actions.push(ModalAction::TestImageUploader(Some(k)));
    }
    if let Some(idx) = remove_idx {
        let removed_key = format!("sharex:{}", up.sharex_uploaders[idx].display_name());
        up.sharex_uploaders.remove(idx);
        modals.uploader_test_result = None;
        up.video_support.remove(&removed_key);
        up.webp_disabled_hosts.remove(&removed_key);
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
                        modals.uploader_test_result = None;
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
    ui.label(RichText::new("File Names, Image Optimization & Links").strong());
    ui.checkbox(
        &mut up.randomize_filename,
        "Randomize file names before uploading",
    )
    .on_hover_text(
        "Hide the original name from the host. File contents and metadata may still identify you.",
    );
    ui.checkbox(&mut up.optimize_images, "Optimize images before upload");
    if up.optimize_images {
        ui.horizontal_wrapped(|ui| {
            ui.label("Max dimension (px)");
            ui.add(
                egui::DragValue::new(&mut up.max_dimension)
                    .range(256..=8192)
                    .speed(16),
            );
        });
        ui.checkbox(&mut up.prefer_webp, "Prefer WebP for still images");
        if up.prefer_webp {
            ui.horizontal_wrapped(|ui| {
                ui.label("WebP quality");
                ui.add(egui::Slider::new(&mut up.webp_quality, 1..=100));
                ui.small("100 = lossless");
            });
            ui.checkbox(&mut up.webp_only_if_smaller, "Keep the original if WebP is larger")
                .on_hover_text("When no resize is needed, keep smaller or equal-sized originals, including their metadata.");
            ui.small("WebP preserves transparency. Disable it above for hosts that reject it.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(if up.prefer_webp {
                "Fallback JPEG quality"
            } else {
                "JPEG quality"
            });
            ui.add(egui::Slider::new(&mut up.jpeg_quality, 50..=100));
        });
        ui.small("The fallback uses JPEG for opaque images and PNG for transparency. GIFs and animations stay unchanged.");
    }
    ui.checkbox(
        &mut up.wrap_in_url_tag,
        "Wrap uploaded links in BBCode with an Image or Video label",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2, Rect, Shape};

    #[test]
    fn active_host_controls_and_validation_follow_the_selection() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let mut modals = ModalStates::default();
        let mut settings = GeneralSettings::default();
        let mut frame = |provider: &str, key: &str, events| {
            settings.image_uploader.active_provider = provider.into();
            settings.image_uploader.imgbb_api_key = key.into();
            let mut actions = Vec::new();
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(350., 950.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        render(ui, &mut modals, &mut settings, &palette, &mut actions);
                    });
                },
            );
            let labels = out
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Text(t) => {
                        Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
                    }
                    _ => None,
                })
                .collect::<std::collections::HashMap<_, _>>();
            (labels, actions)
        };
        for (id, control) in [
            ("litterbox", "24 hours"),
            ("chevereto", "Chevereto upload URL"),
            ("imgbb", "No expiration"),
        ] {
            let (labels, _) = frame(id, "", vec![]);
            assert!(labels.contains_key(control), "{id}: {labels:?}");
            assert_eq!(labels.contains_key("ImgBB API key"), id == "imgbb");
        }
        for key in ["", "secret-test-value"] {
            let (labels, _) = frame("imgbb", key, vec![]);
            assert!(!labels.contains_key("secret-test-value"));
            let pos = labels["Test Active"];
            assert!(pos.x < 350.);
            frame("imgbb", key, vec![Event::PointerMoved(pos)]);
            let mut click = |pressed| {
                frame(
                    "imgbb",
                    key,
                    vec![Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    }],
                )
                .1
            };
            click(true);
            assert_eq!(
                matches!(
                    click(false).as_slice(),
                    [ModalAction::TestImageUploader(None)]
                ),
                !key.is_empty()
            );
        }
    }
}
