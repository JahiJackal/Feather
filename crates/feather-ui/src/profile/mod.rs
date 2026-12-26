pub(crate) mod cache;
pub(crate) mod viewer;
pub mod gallery_tabs;
pub mod kink_compare;
pub mod measurements;
mod skin_tone;

pub(crate) fn viewer_rect(screen: egui::Rect) -> egui::Rect {
    let width = (screen.width() * 0.95)
        .min(screen.width() - 32.0)
        .max(320.0);
    let height = (screen.height() * 0.92)
        .min(screen.height() - 32.0)
        .max(260.0);
    egui::Rect::from_center_size(screen.center(), egui::vec2(width, height))
}

// Capture the viewport before BBCode or the toolbar can expand egui's layout.
pub(crate) fn overview_width(ui: &egui::Ui, main_width: f32) -> f32 {
    let scroll = ui.spacing().scroll;
    let gutter = scroll.bar_width + scroll.bar_outer_margin + scroll.bar_inner_margin;
    ui.available_width().min(main_width - gutter).max(1.0)
}

pub(crate) fn kink_columns(ui: &mut egui::Ui, width: f32, render: impl FnOnce(&mut [egui::Ui])) {
    let mut rect = ui.available_rect_before_wrap();
    rect.set_width(width);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.columns(4, render);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewer_widens_horizontally_and_keeps_side_margins() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 800.));
        let viewer = viewer_rect(screen);
        assert_eq!(viewer.size(), egui::vec2(1140., 736.));
        assert_eq!(viewer.center(), screen.center());
        let narrow = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500., 800.));
        assert_eq!(viewer_rect(narrow).left(), 16.);
    }

    #[test]
    fn last_column_stays_inside_viewport_after_wide_content() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let left = ui.cursor().left();
                ui.set_width(800.);
                let width = overview_width(ui, 800.);
                assert!(width <= 800. - ui.spacing().scroll.bar_width);
                ui.allocate_space(egui::vec2(900., 20.));
                assert!(ui.available_width() >= 900.);
                kink_columns(ui, width, |cols| {
                    assert!((cols[3].max_rect().right() - (left + width)).abs() < 0.1);
                });
            });
        });
    }
}
