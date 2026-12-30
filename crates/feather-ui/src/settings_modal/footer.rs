use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Vec2};

pub(super) fn render(
    ui: &mut egui::Ui,
    modals: &ModalStates,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) -> bool {
    let compact = crate::theme::is_compact(ui.ctx());
    ui.horizontal(|ui| {
        let done = ui.add(
            egui::Button::new(RichText::new("✓ Done").strong().color(Color32::WHITE))
                .fill(palette.accent)
                .min_size(if compact {
                    Vec2::new(76., 22.)
                } else {
                    Vec2::new(96., 28.)
                }),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let checker = &modals.update_checker;
            let label = if checker.checking {
                "Checking GitHub..."
            } else {
                "Check for Updates Now"
            };
            if ui
                .add_enabled(!checker.checking, egui::Button::new(label))
                .clicked()
            {
                actions.push(ModalAction::CheckForUpdates);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let (message, color) = match &checker.manual_status {
                    Some((msg, true)) => (msg.as_str(), palette.danger),
                    Some((msg, false)) => (msg.as_str(), palette.success),
                    None => ("Changes are saved automatically.", palette.text_muted),
                };
                ui.add(egui::Label::new(RichText::new(message).small().color(color)).truncate());
            });
        });
        done.clicked()
    })
    .inner
}
