//! Compact RGB color picker row and parsed FPM detection report for Settings → Profile Metadata.

use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Sense, Stroke, Vec2};
use fchat_protocol::{format_fpm_rgb, FpmMetadata};

pub(super) const NAIL_SWATCHES: [[u8; 3]; 7] = [
    [28, 28, 34],    // Glossy Black
    [214, 48, 76],   // Crimson Red
    [238, 132, 168], // Soft Pink
    [138, 76, 188],  // Violet Purple
    [48, 128, 214],  // Cobalt Blue
    [244, 244, 248], // Pearl White
    [232, 194, 182], // Natural Blush
];

/// Render an optional RGB color selector row (`Include` checkbox + sRGB picker + quick swatches + `#rrggbb`).
pub(super) fn render_rgb_field_row(
    ui: &mut egui::Ui,
    include: &mut bool,
    rgb: &mut [u8; 3],
    swatches: &[[u8; 3]],
    palette: &ThemePalette,
) {
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(include, "Include");
        ui.add_enabled_ui(*include, |ui| {
            ui.color_edit_button_srgb(rgb);
            for &[r, g, b] in swatches {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                if resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format_fpm_rgb([r, g, b]))
                    .clicked()
                {
                    *rgb = [r, g, b];
                }
                ui.painter()
                    .circle_filled(rect.center(), 7.0, Color32::from_rgb(r, g, b));
                if *rgb == [r, g, b] {
                    ui.painter().circle_stroke(
                        rect.center(),
                        8.5,
                        Stroke::new(1.5_f32, palette.accent_hover),
                    );
                }
            }
            ui.label(
                RichText::new(format_fpm_rgb(*rgb))
                    .small()
                    .monospace()
                    .color(palette.text_muted),
            );
        });
    });
}

pub(super) fn render_fpm_detection_report(
    ui: &mut egui::Ui,
    meta: &FpmMetadata,
    palette: &ThemePalette,
) {
    if meta.records_found == 0 {
        ui.label(
            RichText::new("No [i=fpm1://...][/i] record detected.")
                .small()
                .color(palette.text_muted),
        );
        return;
    }

    egui::Grid::new(ui.id().with("fpm_resolved_grid"))
        .num_columns(2)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            resolved_row(ui, "avatar", meta.avatar.as_deref(), palette);
            resolved_row(
                ui,
                "namecolor",
                meta.namecolor.map(|c| c.as_str()),
                palette,
            );
            resolved_row(ui, "timezone", meta.timezone.as_deref(), palette);
            resolved_row(
                ui,
                "featherheightimg",
                meta.feather_height_img.as_deref(),
                palette,
            );
            resolved_row(
                ui,
                "featherpenisimg",
                meta.feather_penis_img.as_deref(),
                palette,
            );
            resolved_row(
                ui,
                "featherpenissideimg",
                meta.feather_penis_side_img.as_deref(),
                palette,
            );
            resolved_row(
                ui,
                "feathercumvol",
                meta.feather_cum_vol.as_deref(),
                palette,
            );
            resolved_row(
                ui,
                "featherfootlen",
                meta.feather_foot_len.as_deref(),
                palette,
            );
            resolved_rgb_row(ui, "featherskincolor", meta.feather_skin_color, palette);
            resolved_rgb_row(ui, "feathernailcolor", meta.feather_nail_color, palette);
            let sizes_summary = (!meta.feather_sizes.is_empty()).then(|| {
                meta.feather_sizes
                    .iter()
                    .map(|s| format!("{}: {}", s.name, s.height))
                    .collect::<Vec<_>>()
                    .join(" | ")
            });
            resolved_row(ui, "feathersizes", sizes_summary.as_deref(), palette);
        });

    if !meta.diagnostics.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Candidate Pair Trace:")
                .small()
                .family(bold_font_family())
                .color(palette.text_muted),
        );
        for d in &meta.diagnostics {
            let (icon, col) = if d.accepted {
                ("✓", palette.success)
            } else {
                ("✗", palette.danger)
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(icon).small().color(col));
                ui.label(
                    RichText::new(format!("{}={}", d.key, d.raw_value))
                        .small()
                        .monospace()
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(format!("— {}", d.reason))
                        .small()
                        .color(if d.accepted {
                            palette.text_muted
                        } else {
                            palette.warning
                        }),
                );
            });
        }
    }
}

fn resolved_row(ui: &mut egui::Ui, key: &str, val: Option<&str>, palette: &ThemePalette) {
    ui.label(
        RichText::new(key)
            .small()
            .monospace()
            .color(palette.text_muted),
    );
    if let Some(v) = val {
        ui.label(
            RichText::new(format!("✓ {v}"))
                .small()
                .color(palette.success),
        );
    } else {
        ui.label(RichText::new("—").small().color(palette.text_muted));
    }
    ui.end_row();
}

fn resolved_rgb_row(ui: &mut egui::Ui, key: &str, rgb: Option<[u8; 3]>, palette: &ThemePalette) {
    ui.label(
        RichText::new(key)
            .small()
            .monospace()
            .color(palette.text_muted),
    );
    if let Some([r, g, b]) = rgb {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 5.5, Color32::from_rgb(r, g, b));
            ui.painter().circle_stroke(
                rect.center(),
                5.5,
                Stroke::new(1.0_f32, palette.border),
            );
            ui.label(
                RichText::new(format!("✓ {}", format_fpm_rgb([r, g, b])))
                    .small()
                    .monospace()
                    .color(palette.success),
            );
        });
    } else {
        ui.label(RichText::new("—").small().color(palette.text_muted));
    }
    ui.end_row();
}
