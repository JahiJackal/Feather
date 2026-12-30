//! Global UI density (`Basic` vs `Compact`) context state and egui style metrics.

use egui::{CornerRadius, FontId, Margin, Style, TextStyle, Vec2};
use fchat_storage::UiDensity;

const DENSITY_CTX_KEY: &str = "feather_ui_density";

pub fn install_density(ctx: &egui::Context, density: UiDensity) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(DENSITY_CTX_KEY), density));
}

pub fn current_density(ctx: &egui::Context) -> UiDensity {
    ctx.data(|d| {
        d.get_temp::<UiDensity>(egui::Id::new(DENSITY_CTX_KEY))
            .unwrap_or(UiDensity::Basic)
    })
}

pub fn is_compact(ctx: &egui::Context) -> bool {
    current_density(ctx).is_compact()
}

/// Scale a frame's inner margin down in Compact mode while preserving zero sides.
pub fn density_margin(ctx: &egui::Context, base: Margin) -> Margin {
    if !is_compact(ctx) {
        return base;
    }
    let scale = |v: i8| {
        if v <= 0 {
            v
        } else {
            ((v as f32) * 0.45).round().max(1.0) as i8
        }
    };
    Margin {
        left: scale(base.left),
        right: scale(base.right),
        top: scale(base.top),
        bottom: scale(base.bottom),
    }
}

pub(super) fn apply_density_to_style(style: &mut Style, font_size: f32, density: UiDensity) {
    let sz = font_size.clamp(11.0, 22.0);
    let compact = density.is_compact();

    let corner = CornerRadius::same(if compact { 4 } else { 7 });
    style.visuals.widgets.noninteractive.corner_radius = corner;
    style.visuals.widgets.inactive.corner_radius = corner;
    style.visuals.widgets.hovered.corner_radius = corner;
    style.visuals.widgets.active.corner_radius = corner;
    style.visuals.widgets.open.corner_radius = corner;
    style.visuals.window_corner_radius = CornerRadius::same(if compact { 6 } else { 9 });
    style.visuals.widgets.hovered.expansion = if compact { 0.5 } else { 1.5 };
    style.visuals.widgets.active.expansion = if compact { 0.0 } else { 0.5 };

    // Smooth hover/active animation & density-aware spacing/padding
    style.animation_time = 0.14;
    if compact {
        style.spacing.item_spacing = Vec2::new(4.0, 1.5);
        style.spacing.button_padding = Vec2::new(5.0, 1.5);
        style.spacing.window_margin = Margin::same(3);
        style.spacing.menu_margin = Margin::same(3);
        style.spacing.menu_spacing = 1.0;
        style.spacing.indent = 10.0;
        style.spacing.interact_size = Vec2::new(24.0, 15.0);
        style.spacing.icon_width = 12.0;
        style.spacing.icon_spacing = 2.5;
        style.spacing.scroll.bar_width = 5.0;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
    } else {
        let default_spacing = egui::style::Spacing::default();
        style.spacing.item_spacing = default_spacing.item_spacing;
        style.spacing.button_padding = Vec2::new(10.0, 4.5);
        style.spacing.window_margin = default_spacing.window_margin;
        style.spacing.menu_margin = default_spacing.menu_margin;
        style.spacing.menu_spacing = default_spacing.menu_spacing;
        style.spacing.indent = default_spacing.indent;
        style.spacing.interact_size = default_spacing.interact_size;
        style.spacing.icon_width = default_spacing.icon_width;
        style.spacing.icon_spacing = default_spacing.icon_spacing;
        style.spacing.scroll = default_spacing.scroll;
    }

    // Widen the sidebar resize grab area so panel dividers are easy to discover
    style.interaction.resize_grab_radius_side = 7.0;

    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(sz));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(sz * 0.95));
    style.text_styles.insert(
        TextStyle::Small,
        FontId::proportional((sz * 0.82).max(10.0)),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::proportional(sz * if compact { 1.12 } else { 1.25 }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemePalette;
    use fchat_storage::ThemeKind;

    #[test]
    fn compact_density_reduces_global_padding_and_restores_basic() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);

        palette.apply_to_egui_with_density(&ctx, 14.0, UiDensity::Basic);
        assert!(!is_compact(&ctx));
        let basic_style = (*ctx.style()).clone();
        let basic_margin = density_margin(&ctx, Margin::symmetric(10, 8));
        assert_eq!(basic_margin, Margin::symmetric(10, 8));

        palette.apply_to_egui_with_density(&ctx, 14.0, UiDensity::Compact);
        assert!(is_compact(&ctx));
        let compact_style = (*ctx.style()).clone();
        let compact_margin = density_margin(&ctx, Margin::symmetric(10, 8));

        assert!(compact_style.spacing.item_spacing.x < basic_style.spacing.item_spacing.x);
        assert!(compact_style.spacing.item_spacing.y < basic_style.spacing.item_spacing.y);
        assert!(compact_style.spacing.button_padding.x < basic_style.spacing.button_padding.x);
        assert!(compact_style.spacing.button_padding.y < basic_style.spacing.button_padding.y);
        assert!(compact_style.spacing.interact_size.y < basic_style.spacing.interact_size.y);
        assert!(compact_style.spacing.window_margin.left < basic_style.spacing.window_margin.left);
        assert!(
            compact_style.text_styles[&TextStyle::Heading].size
                < basic_style.text_styles[&TextStyle::Heading].size
        );
        assert!(compact_margin.left < basic_margin.left && compact_margin.left >= 1);
        assert!(compact_margin.top < basic_margin.top && compact_margin.top >= 1);
        assert_eq!(density_margin(&ctx, Margin::ZERO), Margin::ZERO);

        palette.apply_to_egui_with_density(&ctx, 14.0, UiDensity::Basic);
        assert!(!is_compact(&ctx));
        let restored_style = (*ctx.style()).clone();
        assert_eq!(restored_style.spacing.item_spacing, basic_style.spacing.item_spacing);
        assert_eq!(restored_style.spacing.button_padding, basic_style.spacing.button_padding);
        assert_eq!(restored_style.spacing.window_margin, basic_style.spacing.window_margin);
    }
}
