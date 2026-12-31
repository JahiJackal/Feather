use super::{ModalAction, ModalStates, ThemePalette};
use crate::uploader::{choices, provider_label, validate_for};
use egui::RichText;
use fchat_storage::ImageUploaderSettings;

pub(super) fn render(
    ui: &mut egui::Ui,
    up: &mut ImageUploaderSettings,
    modals: &mut ModalStates,
    actions: &mut Vec<ModalAction>,
    palette: &ThemePalette,
) {
    let hosts: Vec<_> = choices(up).collect();
    let previous = (up.active_provider.clone(), up.video_provider.clone());
    for video in [false, true] {
        let label = if video {
            "Video uploader"
        } else {
            "Image uploader"
        };
        let selected = if video {
            up.video_provider.as_deref()
        } else {
            Some(up.active_provider.as_str())
        };
        let title = selected.map_or_else(
            || "Same as images".to_owned(),
            |key| {
                hosts
                    .iter()
                    .find(|(id, _)| id == key)
                    .map(|(_, name)| name.clone())
                    .unwrap_or_else(|| provider_label(key).to_owned())
            },
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(label);
            egui::ComboBox::from_id_salt(label)
                .width(185.)
                .selected_text(title)
                .show_ui(ui, |ui| {
                    if video {
                        ui.selectable_value(&mut up.video_provider, None, "Same as images");
                    }
                    for (key, name) in &hosts {
                        if video {
                            ui.selectable_value(&mut up.video_provider, Some(key.clone()), name);
                        } else {
                            ui.selectable_value(&mut up.active_provider, key.clone(), name);
                        }
                    }
                });
            let key = if video {
                up.video_provider.as_deref()
            } else {
                Some(up.active_provider.as_str())
            };
            if let Some(key) = key {
                let test_label = if video { "Test host" } else { "Test Active" };
                if ui
                    .add_enabled(
                        !modals.uploader_test_busy && validate_for(up, key).is_ok(),
                        egui::Button::new(test_label),
                    )
                    .on_hover_text(if up.use_webp_for(key) {
                        "Upload a generated WebP to check this host’s support. This does not test video formats."
                    } else {
                        "Upload a generated PNG to this host. This does not test video formats."
                    })
                    .clicked()
                {
                    actions.push(ModalAction::TestImageUploader(
                        video.then(|| key.to_string()),
                    ));
                }
            }
        });
    }
    if previous.0 != up.active_provider || previous.1 != up.video_provider {
        modals.uploader_test_result = None;
    }
    ui.small("Right-click the chat upload button to choose a host once or see upload history.");
    for key in [
        Some(up.active_provider.clone()),
        up.video_provider
            .clone()
            .filter(|k| k != &up.active_provider),
    ]
    .into_iter()
    .flatten()
    {
        ui.separator();
        ui.strong(provider_label(&key));
        ui.push_id(&key, |ui| {
            provider_options(ui, up, &key);
            if let Err(message) = validate_for(up, &key) {
                ui.label(RichText::new(message).small().color(palette.danger));
            }
            if up.optimize_images && up.prefer_webp {
                let mut webp = up.use_webp_for(&key);
                if ui.checkbox(&mut webp, "Allow WebP conversion for this host").changed() {
                    if webp {
                        up.webp_disabled_hosts.remove(&key);
                    } else {
                        up.webp_disabled_hosts.insert(key.clone());
                    }
                    modals.uploader_test_result = None;
                }
            }
            let mut video = up.supports_video_for(&key);
            if ui.checkbox(&mut video, "Supports video (MP4 and WebM)").changed() {
                up.video_support.insert(key.clone(), video);
            }
            if !video && up.video_provider.as_ref() == Some(&key) {
                ui.label(RichText::new("Video is disabled on this host. Enable it or choose a different video uploader.").small().color(palette.danger));
            }
        });
    }
    ui.small("Keys and passwords are stored in local settings and backups. Keep them private.");
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(label);
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
}

fn limit(ui: &mut egui::Ui, label: &str, value: &mut u32, max: u32) {
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::DragValue::new(value).range(0..=max));
        ui.label(label);
    });
}

fn secret(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(
            egui::TextEdit::singleline(value)
                .password(true)
                .hint_text(hint)
                .desired_width(260.0),
        );
    });
}

fn expiration<T: Copy + PartialEq + std::fmt::Display>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
) {
    let selected = options
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, name)| name.to_string())
        .unwrap_or_else(|| format!("{value}"));
    egui::ComboBox::from_label("Expiration")
        .selected_text(selected)
        .show_ui(ui, |ui| {
            for &(v, label) in options {
                ui.selectable_value(value, v, label);
            }
        });
}

fn provider_options(ui: &mut egui::Ui, up: &mut ImageUploaderSettings, key: &str) {
    match key {
        "catbox" => secret(
            ui,
            "Catbox userhash",
            &mut up.catbox_userhash,
            "Leave blank for anonymous uploads",
        ),
        "litterbox" => {
            ui.small("Temporary, anonymous uploads to litterbox.catbox.moe.");
            expiration(
                ui,
                &mut up.litterbox_hours,
                &[
                    (1, "1 hour"),
                    (12, "12 hours"),
                    (24, "24 hours"),
                    (72, "72 hours"),
                ],
            );
        }
        "imgchest" => secret(
            ui,
            "ImgChest API key",
            &mut up.imgchest_api_key,
            "Bearer token from imgchest.com",
        ),
        "imgbb" => {
            secret(
                ui,
                "ImgBB API key",
                &mut up.imgbb_api_key,
                "Key from api.imgbb.com",
            );
            expiration(
                ui,
                &mut up.imgbb_expiration_seconds,
                &[
                    (0, "No expiration"),
                    (600, "10 minutes"),
                    (3600, "1 hour"),
                    (86400, "1 day"),
                    (604800, "7 days"),
                    (2592000, "30 days"),
                    (15552000, "180 days"),
                ],
            );
            ui.checkbox(
                &mut up.imgbb_viewer_link,
                "Link to the viewer page instead of the direct file",
            );
        }
        "chevereto" => {
            ui.label("Chevereto upload URL");
            ui.add(
                egui::TextEdit::singleline(&mut up.chevereto_upload_url)
                    .hint_text("https://example.org/api/1/upload")
                    .desired_width(f32::INFINITY),
            );
            secret(
                ui,
                "Chevereto API key",
                &mut up.chevereto_api_key,
                "Key from your server",
            );
            ui.checkbox(
                &mut up.chevereto_viewer_link,
                "Link to the viewer page instead of the direct file",
            );
        }
        "freeimage" => {
            secret(
                ui,
                "Freeimage.host API key",
                &mut up.freeimage_api_key,
                "Key from freeimage.host",
            );
            ui.checkbox(
                &mut up.freeimage_viewer_link,
                "Link to the viewer page instead of the direct file",
            );
        }
        "pixeldrain" => {
            secret(
                ui,
                "Pixeldrain API key",
                &mut up.pixeldrain_api_key,
                "Key from pixeldrain.com",
            );
            ui.small("Shares a Pixeldrain viewer link.");
        }
        "tmpfiles" => {
            ui.small("Temporary uploads to tmpfiles.org, up to 100 MB.");
            expiration(
                ui,
                &mut up.tmpfiles_seconds,
                &[
                    (60, "1 minute"),
                    (600, "10 minutes"),
                    (3600, "1 hour"),
                    (43200, "12 hours"),
                    (86400, "1 day"),
                    (172800, "2 days"),
                ],
            );
        }
        "zipline" => {
            field(
                ui,
                "Zipline server",
                &mut up.zipline_url,
                "https://files.example.org",
            );
            secret(ui, "Token", &mut up.zipline_token, "Zipline token");
            secret(ui, "Viewer password", &mut up.zipline_password, "Optional");
            limit(
                ui,
                "Hours until deletion (0 uses server default)",
                &mut up.zipline_hours,
                87600,
            );
            limit(
                ui,
                "View limit (0 uses server default)",
                &mut up.zipline_max_views,
                1000000,
            );
            ui.small("Link previews may count toward the view limit.");
        }
        "bunny" => {
            field(ui, "Storage zone", &mut up.bunny_zone, "Zone name");
            let regions = [
                ("", "Frankfurt"),
                ("uk", "London"),
                ("ny", "New York"),
                ("la", "Los Angeles"),
                ("sg", "Singapore"),
                ("se", "Stockholm"),
                ("br", "São Paulo"),
                ("jh", "Johannesburg"),
                ("syd", "Sydney"),
            ];
            egui::ComboBox::from_label("Primary region")
                .selected_text(
                    regions
                        .iter()
                        .find(|(id, _)| *id == up.bunny_region)
                        .map_or("Choose region", |(_, label)| *label),
                )
                .show_ui(ui, |ui| {
                    for (key, label) in regions {
                        ui.selectable_value(&mut up.bunny_region, key.into(), label);
                    }
                });
            secret(
                ui,
                "Storage access key",
                &mut up.bunny_access_key,
                "Storage zone password",
            );
            field(
                ui,
                "Public CDN base URL",
                &mut up.bunny_cdn_url,
                "https://example.b-cdn.net",
            );
        }
        "nextcloud" => {
            field(
                ui,
                "Nextcloud server",
                &mut up.nextcloud_url,
                "https://cloud.example.org",
            );
            field(ui, "User ID", &mut up.nextcloud_user, "Nextcloud user ID");
            secret(
                ui,
                "App password",
                &mut up.nextcloud_app_password,
                "Nextcloud app password",
            );
            field(
                ui,
                "Existing folder",
                &mut up.nextcloud_folder,
                "Leave empty for the root folder",
            );
            ui.small("Creates a read-only public share. Anyone with the link can access it unless you set a password.");
            secret(
                ui,
                "Share password",
                &mut up.nextcloud_share_password,
                "Optional",
            );
            limit(
                ui,
                "Days until link expires (0 uses server default)",
                &mut up.nextcloud_expire_days,
                3650,
            );
        }
        _ => {}
    }
}
