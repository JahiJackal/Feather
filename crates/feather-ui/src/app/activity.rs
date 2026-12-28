//! In-window activity indicator. Paint directly so chat controls underneath
//! keep their hover, click and focus behavior, even with a dialog open.
use crate::theme::ThemePalette;
use egui::{vec2, Align2, Color32, FontId, Id, LayerId, Order, Shape, Stroke, StrokeKind};
use std::time::Duration;

pub(super) fn paint(ctx: &egui::Context, palette: &ThemePalette, backup: bool, sync: Option<&str>) {
    let combined;
    let label = match (backup, sync) {
        (false, None) => return,
        (true, None) => "Backing up",
        (false, Some(sync)) => sync,
        (true, Some(sync)) => {
            combined = format!("Backing up  ·  {sync}");
            &combined
        }
    };

    let mut painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("data_activity")));
    let text = painter.layout_no_wrap(
        label.into(),
        FontId::proportional(13.),
        palette.text_primary,
    );
    let screen = ctx.screen_rect().shrink(12.);
    let size = text.size() + vec2(44., 12.);
    let rect = Align2::RIGHT_BOTTOM.anchor_size(screen.right_bottom(), size);
    let radius = rect.height() / 2.;
    let (time, hovered) = ctx.input(|i| {
        (
            i.time,
            i.pointer.hover_pos().is_some_and(|p| rect.contains(p)),
        )
    });
    if hovered {
        painter.set_opacity(0.18);
    }
    painter.rect_filled(
        rect.translate(vec2(0., 2.)),
        radius,
        Color32::from_black_alpha(40),
    );
    painter.rect(
        rect,
        radius,
        palette.panel_bg,
        Stroke::new(1.0_f32, palette.border),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(31., 6.), text, palette.text_primary);

    let center = rect.left_center() + vec2(16., 0.);
    painter.circle_stroke(
        center,
        6.,
        Stroke::new(2.0_f32, palette.accent.gamma_multiply(0.22)),
    );
    let phase = (time * 5. % std::f64::consts::TAU) as f32;
    let arc = (0..=16)
        .map(|i| center + egui::Vec2::angled(phase + i as f32 * 0.24) * 6.)
        .collect();
    painter.add(Shape::line(arc, Stroke::new(2.0_f32, palette.accent)));
    ctx.request_repaint_after(Duration::from_millis(50));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_bottom_right_pill_tracks_overlapping_jobs_and_disappears() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(640., 400.));
        for (backup, sync, expected) in [
            (true, None, Some("Backing up")),
            (
                true,
                Some("Syncing 43%"),
                Some("Backing up  ·  Syncing 43%"),
            ),
            (false, Some("Syncing"), Some("Syncing")),
            (false, None, None),
        ] {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| paint(ctx, &palette, backup, sync),
            );
            let labels: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let Shape::Text(t) = &shape.shape {
                        let end = t.pos + t.galley.size();
                        assert!((screen.right() - end.x - 25.).abs() < 1.);
                        assert!((screen.bottom() - end.y - 18.).abs() < 1.);
                        Some(t.galley.text())
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(labels, expected.into_iter().collect::<Vec<_>>());
            if expected.is_none() {
                assert!(out.shapes.is_empty());
            }
        }
    }
}
