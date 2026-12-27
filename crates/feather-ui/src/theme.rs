use egui::{Color32, Stroke, Visuals};
use fchat_protocol::{CharacterColor, Gender, Status};
use fchat_storage::ColorblindMode;

pub(crate) mod custom;
mod presets;

/// Symbol prepended to vanished users' names so they are immediately recognizable.
pub const VANISHED_SYMBOL: &str = "◌ ";

/// Format a character's display name, prepending `VANISHED_SYMBOL` when vanished.
pub fn format_character_display_name(name: &str, is_vanished: bool) -> String {
    format_character_display_name_with_prefix(name, is_vanished, None)
}

/// Format a character's plain-text display name with optional vanished symbol and custom prefix.
pub fn format_character_display_name_with_prefix(
    name: &str,
    is_vanished: bool,
    custom_prefix: Option<&str>,
) -> String {
    let prefix = custom_prefix.map(str::trim).filter(|p| !p.is_empty());
    match (is_vanished, prefix) {
        (true, Some(p)) => format!("{VANISHED_SYMBOL}{p} {name}"),
        (true, None) => format!("{VANISHED_SYMBOL}{name}"),
        (false, Some(p)) => format!("{p} {name}"),
        (false, None) => name.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub dark: bool,
    pub body_bg: Color32,
    pub sidebar_bg: Color32,
    pub panel_bg: Color32,
    pub input_bg: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub own_msg_bg: Color32,
    pub highlight_bg: Color32,
    pub warn_bg: Color32,
    pub ad_bg: Color32,
    pub timestamp_bg: Color32,
    pub timestamp_fg: Color32,
    pub bookmark: Color32,
}

impl ThemePalette {
    pub fn apply_to_egui(&self, ctx: &egui::Context, font_size: f32) {
        let mut visuals = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.window_fill = self.panel_bg;
        visuals.panel_fill = self.body_bg;
        visuals.faint_bg_color = self.sidebar_bg;
        visuals.extreme_bg_color = self.input_bg;
        visuals.override_text_color = Some(self.text_primary);
        visuals.selection.bg_fill = self.accent;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        let corner = egui::CornerRadius::same(7);
        let btn_rest_fill = if self.dark {
            Color32::from_rgb(
                self.panel_bg.r().saturating_add(10),
                self.panel_bg.g().saturating_add(11),
                self.panel_bg.b().saturating_add(14),
            )
        } else {
            self.panel_bg
        };
        let btn_hover_fill = if self.dark {
            Color32::from_rgb(
                self.border.r().saturating_add(12),
                self.border.g().saturating_add(14),
                self.border.b().saturating_add(20),
            )
        } else {
            self.border
        };

        visuals.widgets.noninteractive.bg_fill = self.panel_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.noninteractive.corner_radius = corner;

        visuals.widgets.inactive.bg_fill = btn_rest_fill;
        visuals.widgets.inactive.weak_bg_fill = btn_rest_fill;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.corner_radius = corner;
        visuals.widgets.inactive.expansion = 0.0;

        visuals.widgets.hovered.bg_fill = self.accent_hover;
        visuals.widgets.hovered.weak_bg_fill = btn_hover_fill;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, self.accent_hover);
        visuals.widgets.hovered.fg_stroke = Stroke::new(
            1.5_f32,
            if self.dark {
                Color32::WHITE
            } else {
                self.text_primary
            },
        );
        visuals.widgets.hovered.corner_radius = corner;
        visuals.widgets.hovered.expansion = 1.5;

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, self.accent_hover);
        visuals.widgets.active.fg_stroke = Stroke::new(
            1.8_f32,
            if self.dark {
                Color32::WHITE
            } else {
                self.text_primary
            },
        );
        visuals.widgets.active.corner_radius = corner;
        visuals.widgets.active.expansion = 0.5;

        visuals.widgets.open.corner_radius = corner;
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.window_corner_radius = egui::CornerRadius::same(9);
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 110 } else { 45 }),
        };
        // Show pointing-hand cursor on all clickable widgets (buttons, cards, names, tabs)
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        // Lock egui's theme preference to match Feather's active theme (so Windows/macOS Light
        // OS mode cannot flip egui onto its unstyled white `light_style` on Frame 0) and apply
        // the style to both Dark and Light slots so no fallback slot can ever leak default colors.
        ctx.set_theme(if self.dark {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        });
        let sz = font_size.clamp(11.0, 22.0);
        ctx.all_styles_mut(|style| {
            style.visuals = visuals.clone();
            // Smooth hover/active animation & plush button padding
            style.animation_time = 0.14;
            style.spacing.button_padding = egui::Vec2::new(10.0, 4.5);
            // Widen the sidebar resize grab area so panel dividers are easy to discover
            style.interaction.resize_grab_radius_side = 7.0;
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(sz));
            style.text_styles.insert(
                egui::TextStyle::Button,
                egui::FontId::proportional(sz * 0.95),
            );
            style.text_styles.insert(
                egui::TextStyle::Small,
                egui::FontId::proportional((sz * 0.82).max(10.0)),
            );
            style.text_styles.insert(
                egui::TextStyle::Heading,
                egui::FontId::proportional(sz * 1.25),
            );
        });
    }

    /// Visible hover highlight for hand-painted icon/action buttons.
    ///
    /// These buttons are painted manually (not via egui's widget visuals), so they need an
    /// explicit hover fill. On dark themes `panel_bg` is often near-black (e.g. True Pure Dark's
    /// `#0a0a0a`), which is invisible against the pure-black sidebar, so derive a clearly
    /// visible tint from `border` instead.
    pub fn button_hover_bg(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(
                self.border.r().saturating_add(18),
                self.border.g().saturating_add(20),
                self.border.b().saturating_add(26),
            )
        } else {
            self.panel_bg
        }
    }

    /// Distinct dusty-violet color for "vanished" users' names (does not collide with F-List gender colors).
    pub fn vanished_name_color(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(0x9a, 0x86, 0xb8)
        } else {
            Color32::from_rgb(0x6e, 0x58, 0x94)
        }
    }

    /// Resolve a character's display name color, honoring a Horizon custom color override when enabled,
    /// and otherwise falling back to the gender color.
    pub fn character_name_color(
        &self,
        gender: Gender,
        custom_color: Option<CharacterColor>,
        cb: ColorblindMode,
        show_custom_colors: bool,
    ) -> Color32 {
        if show_custom_colors {
            if let Some(cc) = custom_color {
                if let Some((r, g, b)) = cc.rgb(self.dark) {
                    return Color32::from_rgb(r, g, b);
                }
            }
        }
        self.gender_color(gender, cb)
    }

    pub fn gender_color(&self, gender: Gender, cb: ColorblindMode) -> Color32 {
        match cb {
            ColorblindMode::Protanopia | ColorblindMode::Deuteranopia => match gender {
                Gender::Male => Color32::from_rgb(0x2e, 0x86, 0xd1),
                Gender::Female => Color32::from_rgb(0xdb, 0x70, 0x93),
                Gender::Herm => Color32::from_rgb(0xd5, 0x5e, 0x00),
                Gender::MaleHerm => Color32::from_rgb(0x64, 0x95, 0xed),
                Gender::Shemale => Color32::from_rgb(0xf0, 0xe4, 0x42),
                Gender::CuntBoy => Color32::from_rgb(0x0a, 0xc4, 0x8a),
                Gender::Transgender => Color32::from_rgb(0xe6, 0x9f, 0x00),
                Gender::None => self.text_muted,
            },
            ColorblindMode::Tritanopia => match gender {
                Gender::Male => Color32::from_rgb(0x67, 0xa9, 0xcf),
                Gender::Female => Color32::from_rgb(0xf4, 0xa5, 0x82),
                Gender::Herm => Color32::from_rgb(0xc2, 0xa5, 0xcf),
                Gender::MaleHerm => Color32::from_rgb(0x21, 0x66, 0xac),
                Gender::Shemale => Color32::from_rgb(0xef, 0x8a, 0x62),
                Gender::CuntBoy => Color32::from_rgb(0x5a, 0xae, 0x61),
                Gender::Transgender => Color32::from_rgb(0xdf, 0xc2, 0x7d),
                Gender::None => self.text_muted,
            },
            ColorblindMode::None => {
                if gender == Gender::None {
                    return self.text_muted;
                }
                let (r, g, b) = gender.default_rgb();
                if self.dark {
                    Color32::from_rgb(r, g, b)
                } else {
                    // Darken slightly on light backgrounds for crisp contrast
                    Color32::from_rgb(
                        (r as u16 * 3 / 4) as u8,
                        (g as u16 * 3 / 4) as u8,
                        (b as u16 * 3 / 4) as u8,
                    )
                }
            }
        }
    }

    pub fn status_color(&self, status: Status) -> Color32 {
        match status {
            Status::Online | Status::Looking | Status::Crown => self.success,
            Status::Idle | Status::Away | Status::Busy => self.warning,
            Status::Dnd => self.danger,
            Status::Offline => self.text_muted,
        }
    }
}

pub fn status_glyph(status: Status) -> &'static str {
    match status {
        Status::Online => "●",
        Status::Looking => "◉",
        Status::Crown => "♛",
        Status::Idle => "◷",
        Status::Away => "○",
        Status::Busy => "⚙",
        Status::Dnd => "⊘",
        Status::Offline => "×",
    }
}

pub fn gender_marker(gender: Gender) -> &'static str {
    match gender {
        Gender::Male => "♂",
        Gender::Female => "♀",
        Gender::Herm => "⚥",
        Gender::MaleHerm => "♂⚥",
        Gender::Shemale => "☿",
        Gender::CuntBoy => "⚦",
        Gender::Transgender => "⚧",
        Gender::None => "⚪",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_default_theme_is_not_overridden_by_light_system_theme_on_first_frame() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        palette.apply_to_egui(&ctx, 14.0);

        // Simulate Windows 11 Light OS theme arriving on Frame 0
        let mut input = egui::RawInput::default();
        input.system_theme = Some(egui::Theme::Light);
        let _ = ctx.run(input, |ctx| {
            assert_eq!(ctx.theme(), egui::Theme::Dark);
            assert_eq!(ctx.style().visuals.panel_fill, palette.body_bg);
            assert_eq!(ctx.style().visuals.window_fill, palette.panel_bg);
        });
    }
}
