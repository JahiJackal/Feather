//! Constrain egui's entire viewport, including scrolling children and popups.
//! Touch positions remain in the original window coordinate system.
use egui::{vec2, Rect};

pub fn safe_rect(screen: Rect, packed: u64, scale: f32) -> Rect {
    let edge = |shift: u32| (((packed >> shift) & 0xffff) as f32 / scale).ceil();
    let (left, top, right, bottom) = if packed == 0 {
        // Only during startup, before Android delivers its first insets.
        (0.0, 32.0, 0.0, 24.0)
    } else {
        (edge(48), edge(32), edge(16), edge(0))
    };
    // Insets may still describe the previous orientation during rotation.
    let max = screen.size() * 0.4;
    Rect::from_min_max(
        screen.min + vec2(left, top).min(max),
        screen.max
            - vec2(
                right.min(max.x),
                bottom.min((screen.height() - top - 120.0).max(0.0)),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn respects_cutouts_on_all_edges_and_rounds_inward() {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 360.0));
        let safe = safe_rect(screen, (150 << 48) | (79 << 32) | (18 << 16) | 144, 3.0);
        assert_eq!(safe.min, egui::pos2(50.0, 27.0));
        assert_eq!(safe.max, egui::pos2(794.0, 312.0));
    }

    #[test]
    fn a_large_keyboard_can_cover_more_than_forty_percent() {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(360., 780.));
        let safe = safe_rect(screen, (90 << 32) | 1272, 3.);
        assert_eq!(safe.bottom(), 356.);
    }
}
