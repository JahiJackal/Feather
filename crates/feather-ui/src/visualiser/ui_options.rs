//! Visualiser stage UI options (background theme, card display, grid element toggles)
//! and two-frame difference-matting alpha reconstruction for transparent PNG exports.

use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use egui::{Color32, ColorImage, RichText, Stroke, Ui};

/// Canvas background mode for the Visualiser stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageBackground {
    /// Classic crisp white canvas with black silhouettes.
    #[default]
    White,
    /// Dark canvas with white silhouettes.
    Black,
    /// Shows as black on screen, and exports with true alpha transparency via Save Image.
    Transparent,
}

impl StageBackground {
    pub const ALL: &'static [Self] = &[Self::White, Self::Black, Self::Transparent];

    pub fn label(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Black => "Black",
            Self::Transparent => "Transparent",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::White => "White canvas with dark silhouettes",
            Self::Black => "Black canvas with white silhouettes",
            Self::Transparent => "Shown on black; Save Image exports a transparent PNG",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Black | Self::Transparent)
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::White => 0,
            Self::Black => 1,
            Self::Transparent => 2,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Black,
            2 => Self::Transparent,
            _ => Self::White,
        }
    }
}

/// Configurable visualiser stage appearance and grid visibility options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageUiOptions {
    pub background: StageBackground,
    /// True after the user explicitly chooses a background in UI Options.
    pub background_customized: bool,
    /// True while displaying an imported shared snapshot so its saved background is preserved.
    pub snapshot_background_locked: bool,
    /// Show floating character/measurement cards.
    pub show_cards: bool,
    /// When true, character cards show only the character's profile picture.
    pub avatar_only_cards: bool,
    /// Show interior scale grid lines.
    pub show_grid_lines: bool,
    /// Show ruler spine and Metric/Imperial tick labels.
    pub show_ruler: bool,
    /// Show the solid ground / origin baseline.
    pub show_ground_line: bool,
    /// Show the dashed blue target height/length guide line (top line).
    pub show_target_line: bool,
}

impl StageUiOptions {
    /// Default to `Black` on dark themes and `White` on light themes unless the user explicitly
    /// picked a background or a shared snapshot locked its own background.
    pub fn sync_default_background(&mut self, dark_theme: bool) {
        if !self.background_customized && !self.snapshot_background_locked {
            self.background = if dark_theme {
                StageBackground::Black
            } else {
                StageBackground::White
            };
        }
    }
}

impl Default for StageUiOptions {
    fn default() -> Self {
        Self {
            background: StageBackground::White,
            background_customized: false,
            snapshot_background_locked: false,
            show_cards: true,
            avatar_only_cards: false,
            show_grid_lines: true,
            show_ruler: true,
            show_ground_line: true,
            show_target_line: true,
        }
    }
}

/// Resolved color palette for painting a Visualiser stage.
#[derive(Debug, Clone, Copy)]
pub struct StageColors {
    pub dark: bool,
    pub bg: Color32,
    pub border: Option<Color32>,
    pub grid: Color32,
    pub axis: Color32,
    pub ink: Color32,
    pub sub_ink: Color32,
    pub svg_tint: Color32,
    pub target_accent: Color32,
    pub connector: Color32,
    pub ghost_tint: Color32,
    pub corner_radius: f32,
}

impl StageColors {
    pub fn resolve(background: StageBackground, matte_override: Option<Color32>) -> Self {
        let dark = background.is_dark();
        let (bg, border, corner_radius) = if let Some(matte) = matte_override {
            (matte, None, 0.0)
        } else if dark {
            (
                Color32::from_rgb(14, 16, 20),
                Some(Color32::from_rgb(46, 52, 64)),
                8.0,
            )
        } else {
            (
                Color32::from_rgb(252, 252, 253),
                Some(Color32::from_rgb(200, 205, 214)),
                8.0,
            )
        };

        if dark {
            Self {
                dark: true,
                bg,
                border,
                grid: Color32::from_rgba_unmultiplied(150, 162, 184, 52),
                axis: Color32::from_rgba_unmultiplied(156, 168, 190, 145),
                ink: Color32::from_rgb(240, 243, 248),
                sub_ink: Color32::from_rgb(172, 182, 198),
                svg_tint: Color32::from_rgb(242, 245, 250),
                target_accent: Color32::from_rgb(82, 162, 255),
                connector: Color32::from_rgba_unmultiplied(180, 192, 212, 140),
                ghost_tint: Color32::from_rgba_unmultiplied(170, 182, 204, 64),
                corner_radius,
            }
        } else {
            Self {
                dark: false,
                bg,
                border,
                grid: Color32::from_rgb(224, 228, 235),
                axis: Color32::from_rgb(130, 138, 150),
                ink: Color32::from_rgb(18, 20, 26),
                sub_ink: Color32::from_rgb(82, 90, 104),
                svg_tint: Color32::from_rgb(18, 20, 26),
                target_accent: Color32::from_rgb(38, 118, 232),
                connector: Color32::from_rgba_unmultiplied(150, 160, 176, 130),
                ghost_tint: Color32::from_rgba_unmultiplied(140, 150, 166, 60),
                corner_radius,
            }
        }
    }
}

/// Render the collapsible **UI Options** section at the bottom of the Visualiser sidebar.
pub fn render_ui_options_section(
    ui: &mut Ui,
    vis: &mut super::VisualizeState,
    palette: &ThemePalette,
    general: &fchat_storage::GeneralSettings,
) {
    egui::CollapsingHeader::new(
        RichText::new("UI Options")
            .small()
            .family(bold_font_family())
            .color(palette.accent_hover),
    )
    .id_salt("vis_cat_ui_options")
    .default_open(false)
    .show(ui, |ui| {
        if vis.mode != super::stage::VisualizeMode::Volume {
            ui.collapsing("3D model colors", |ui| {
                super::model_settings::scene_picker(ui, vis, general, palette);
            });
            ui.add_space(6.);
        }
        let opts = &mut vis.ui_options;
        ui.label(
            RichText::new("Background")
                .small()
                .color(palette.text_muted),
        );
        ui.add_space(2.0);
        egui::Frame::new()
            .fill(palette.panel_bg)
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(3))
            .stroke(Stroke::new(1.0_f32, palette.border))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 6.0).max(160.0));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let n = StageBackground::ALL.len() as f32;
                    let seg_w = ((ui.available_width() - 3.0 * (n - 1.0)) / n).max(48.0);
                    for &bg in StageBackground::ALL {
                        let active = opts.background == bg;
                        let btn = egui::Button::new(
                            RichText::new(bg.label()).small().strong().color(if active {
                                Color32::WHITE
                            } else {
                                palette.text_muted
                            }),
                        )
                        .fill(if active {
                            palette.accent
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(4.0)
                        .min_size(egui::Vec2::new(seg_w, 22.0));
                        if ui.add(btn).on_hover_text(bg.tooltip()).clicked() {
                            opts.background = bg;
                            opts.background_customized = true;
                            opts.snapshot_background_locked = false;
                        }
                    }
                });
            });

        ui.add_space(6.0);
        ui.label(
            RichText::new("Cards & Labels")
                .small()
                .color(palette.text_muted),
        );
        ui.checkbox(&mut opts.show_cards, RichText::new("Show Cards").small())
            .on_hover_text("Toggle floating name & measurement cards");
        ui.add_enabled_ui(opts.show_cards, |ui| {
            ui.checkbox(
                &mut opts.avatar_only_cards,
                RichText::new("Profile Pic Only").small(),
            )
            .on_hover_text(
                "Show only the character's profile picture instead of the full measurement card",
            );
        });

        ui.add_space(6.0);
        ui.label(
            RichText::new("Grid Elements")
                .small()
                .color(palette.text_muted),
        );
        ui.checkbox(
            &mut opts.show_target_line,
            RichText::new("Target Top Line").small(),
        )
        .on_hover_text("Toggle the dashed blue guide line at the target measurement");
        ui.checkbox(
            &mut opts.show_grid_lines,
            RichText::new("Grid Lines").small(),
        )
        .on_hover_text("Toggle background scale grid lines");
        ui.checkbox(
            &mut opts.show_ruler,
            RichText::new("Ruler & Scale Labels").small(),
        )
        .on_hover_text("Toggle the Metric / Imperial scale ruler and tick labels");
        ui.checkbox(
            &mut opts.show_ground_line,
            RichText::new("Ground / Base Line").small(),
        )
        .on_hover_text("Toggle the solid 0-origin baseline");
    });
}

/// Reconstruct exact per-pixel RGBA (with crisp anti-aliased alpha) from two captures of the
/// identical stage rendered over pure black (`#000000`) and pure white (`#FFFFFF`) mattes.
pub fn reconstruct_alpha_from_mattes(
    black_matte: &ColorImage,
    white_matte: &ColorImage,
) -> Option<ColorImage> {
    if black_matte.size != white_matte.size {
        return None;
    }
    let [w, h] = black_matte.size;
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        let b_row = y * black_matte.size[0];
        let w_row = y * white_matte.size[0];
        for x in 0..w {
            let cb = black_matte.pixels[b_row + x].to_srgba_unmultiplied();
            let cw = white_matte.pixels[w_row + x].to_srgba_unmultiplied();
            let dr = (cw[0] as f32 - cb[0] as f32).max(0.0);
            let dg = (cw[1] as f32 - cb[1] as f32).max(0.0);
            let db = (cw[2] as f32 - cb[2] as f32).max(0.0);
            let one_minus_a = ((dr + dg + db) / (3.0 * 255.0)).clamp(0.0, 1.0);
            let alpha = (1.0 - one_minus_a).clamp(0.0, 1.0);
            if alpha <= 0.5 / 255.0 {
                pixels.push(Color32::TRANSPARENT);
            } else {
                let r = (cb[0] as f32 / alpha).round().clamp(0.0, 255.0) as u8;
                let g = (cb[1] as f32 / alpha).round().clamp(0.0, 255.0) as u8;
                let b = (cb[2] as f32 / alpha).round().clamp(0.0, 255.0) as u8;
                let a = (alpha * 255.0).round().clamp(1.0, 255.0) as u8;
                pixels.push(Color32::from_rgba_unmultiplied(r, g, b, a));
            }
        }
    }
    Some(ColorImage {
        size: [w, h],
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difference_matting_recovers_transparent_opaque_and_translucent_pixels() {
        // 4 pixels:
        // 0: pure background -> transparent
        // 1: opaque white foreground -> (255, 255, 255, 255)
        // 2: opaque black foreground -> (0, 0, 0, 255)
        // 3: 50% translucent blue (40, 120, 240)
        let black = ColorImage {
            size: [4, 1],
            pixels: vec![
                Color32::from_rgb(0, 0, 0),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(0, 0, 0),
                Color32::from_rgb(20, 60, 120),
            ],
        };
        let white = ColorImage {
            size: [4, 1],
            pixels: vec![
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(0, 0, 0),
                Color32::from_rgb(148, 188, 248),
            ],
        };
        assert!(
            reconstruct_alpha_from_mattes(&black, &ColorImage::new([1, 1], Color32::WHITE))
                .is_none()
        );
        let out = reconstruct_alpha_from_mattes(&black, &white).unwrap();
        assert_eq!(out.pixels[0], Color32::TRANSPARENT);
        assert_eq!(out.pixels[1].to_srgba_unmultiplied(), [255, 255, 255, 255]);
        assert_eq!(out.pixels[2].to_srgba_unmultiplied(), [0, 0, 0, 255]);
        let p3 = out.pixels[3].to_srgba_unmultiplied();
        assert!((p3[0] as i32 - 40).abs() <= 2, "r={}", p3[0]);
        assert!((p3[1] as i32 - 120).abs() <= 2, "g={}", p3[1]);
        assert!((p3[2] as i32 - 240).abs() <= 2, "b={}", p3[2]);
        assert!((p3[3] as i32 - 127).abs() <= 2, "a={}", p3[3]);
    }

    #[test]
    fn default_background_tracks_theme_unless_customized_or_locked() {
        let mut opts = StageUiOptions::default();
        opts.sync_default_background(true);
        assert_eq!(opts.background, StageBackground::Black);
        opts.sync_default_background(false);
        assert_eq!(opts.background, StageBackground::White);

        // Shared snapshot lock keeps snapshot background even under dark theme
        opts.snapshot_background_locked = true;
        opts.sync_default_background(true);
        assert_eq!(opts.background, StageBackground::White);

        // Clearing snapshot lock resumes tracking theme
        opts.snapshot_background_locked = false;
        opts.sync_default_background(true);
        assert_eq!(opts.background, StageBackground::Black);

        // Explicit user customization sticks across theme changes
        opts.background = StageBackground::Transparent;
        opts.background_customized = true;
        opts.sync_default_background(false);
        assert_eq!(opts.background, StageBackground::Transparent);
    }
}
