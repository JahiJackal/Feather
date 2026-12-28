use crate::theme::ThemePalette;
use egui::{Color32, Painter, Rect, Stroke};
use fchat_core::UnreadState;

pub(crate) struct RowStyle {
    pub fill: Color32,
    pub text: Color32,
    pub stroke: Stroke,
}

impl RowStyle {
    pub fn conversation(
        p: &ThemePalette,
        selected: bool,
        unread: UnreadState,
        hovered: bool,
    ) -> Self {
        if selected {
            return Self {
                fill: p.accent,
                text: Color32::WHITE,
                stroke: Stroke::new(1.0_f32, p.accent_hover),
            };
        }
        if unread != UnreadState::None {
            return Self::notification(p, hovered, unread == UnreadState::Mention);
        }
        Self {
            fill: if hovered { p.border } else { p.panel_bg },
            text: p.text_primary,
            stroke: Stroke::new(1.0_f32, p.border),
        }
    }

    /// Ordinary unread activity uses an accent tint; mentions use a distinct warm highlight tint
    /// and a stronger outline so pings stand out immediately in the channel list.
    pub fn notification(p: &ThemePalette, hovered: bool, mention: bool) -> Self {
        let (base, tint) = if mention {
            if p.dark {
                (p.warning, if hovered { 0.34 } else { 0.28 })
            } else {
                (p.warning, if hovered { 0.42 } else { 0.36 })
            }
        } else if p.dark {
            // Dark accents can be close to the panel itself, especially in Navy.
            // Use the brighter variant there and reserve the solid accent for selection.
            (p.accent_hover, if hovered { 0.44 } else { 0.38 })
        } else {
            (p.accent, if hovered { 0.32 } else { 0.27 })
        };
        Self {
            fill: p.panel_bg.lerp_to_gamma(base, tint),
            text: if p.dark {
                Color32::WHITE
            } else {
                p.text_primary
            },
            stroke: Stroke::new(
                if mention { 2.5_f32 } else { 1.5_f32 },
                notification_badge(p, mention).0,
            ),
        }
    }

    pub fn paint(&self, painter: &Painter, rect: Rect, radius: u8, drag: Option<Color32>) {
        let stroke = drag.map_or(self.stroke, |color| Stroke::new(1.5_f32, color));
        painter.rect(rect, radius, self.fill, stroke, egui::StrokeKind::Inside);
    }
}

/// Increase contrast against the tinted panel for outlines and small count badges.
pub(crate) fn notification_badge(p: &ThemePalette, mention: bool) -> (Color32, Color32) {
    if mention {
        if p.dark {
            (
                p.warning.lerp_to_gamma(Color32::WHITE, 0.28),
                Color32::BLACK,
            )
        } else {
            (
                p.warning.lerp_to_gamma(Color32::BLACK, 0.38),
                Color32::WHITE,
            )
        }
    } else if p.dark {
        (
            p.accent_hover.lerp_to_gamma(Color32::WHITE, 0.50),
            Color32::BLACK,
        )
    } else {
        (p.accent.lerp_to_gamma(p.text_primary, 0.20), Color32::WHITE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_storage::ThemeKind;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |color| {
            let c = egui::Rgba::from(color);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
        };
        let ratio = luminance(a) / luminance(b);
        ratio.max(1.0 / ratio)
    }

    #[test]
    fn mentions_and_unread_rows_use_distinct_readable_theme_colors() {
        for theme in ThemeKind::ALL {
            let p = ThemePalette::for_theme(theme);
            let (unread_badge, unread_count_fg) = notification_badge(&p, false);
            let (mention_badge, mention_count_fg) = notification_badge(&p, true);
            assert!(
                contrast(unread_badge, unread_count_fg) >= 4.5,
                "{theme:?} unread badge"
            );
            assert!(
                contrast(mention_badge, mention_count_fg) >= 4.5,
                "{theme:?} mention badge"
            );
            assert_ne!(unread_badge, mention_badge, "{theme:?} badge distinction");

            for hovered in [false, true] {
                let style = |state| RowStyle::conversation(&p, false, state, hovered);
                let idle = style(UnreadState::None);
                let unread = style(UnreadState::Unread);
                let mention = style(UnreadState::Mention);

                assert_ne!(unread.fill, mention.fill, "{theme:?} fill distinction");
                assert_ne!(
                    unread.stroke.color, mention.stroke.color,
                    "{theme:?} border distinction"
                );
                assert!(mention.stroke.width > unread.stroke.width);

                for (label, row, badge) in [
                    ("unread", &unread, unread_badge),
                    ("mention", &mention, mention_badge),
                ] {
                    assert_ne!(row.fill, idle.fill, "{theme:?} {label} vs idle");
                    assert!(
                        contrast(row.fill, p.panel_bg) >= 1.33,
                        "{theme:?} {label} panel"
                    );
                    assert!(
                        contrast(row.fill, row.text) >= 4.5,
                        "{theme:?} {label} label"
                    );
                    assert!(contrast(row.fill, badge) >= 3.0, "{theme:?} {label} border");
                }
                assert!(
                    contrast(unread.fill, p.accent) >= 1.15,
                    "{theme:?} unread vs selection"
                );
                assert_ne!(mention.fill, p.accent, "{theme:?} mention vs selection");

                let selected = RowStyle::conversation(&p, true, UnreadState::Mention, hovered);
                assert_eq!(selected.fill, p.accent);
            }
        }
    }
}
