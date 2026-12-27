//! Local defaults for new visualiser comparisons.
use super::model::Model;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use fchat_storage::GeneralSettings;

pub(crate) fn render(ui: &mut Ui, general: &mut GeneralSettings, palette: &ThemePalette) {
    ui.label(RichText::new("3D penis model").strong());
    ui.small("The visualiser uses a linked image when available. Select the figure and check 3D to use the model instead. Shared BBCode includes the colors of visible 3D models.");
    ui.small("The first recognized skin color in a profile sets its model tone. These swatches are the fallback. Custom tip and base colors apply to all models.");
    ui.add_space(6.);
    tone_picker(ui, general, palette);
    ui.add_space(6.);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 86.), Sense::hover());
    ui.painter().rect_filled(rect, 6., palette.sidebar_bg);
    let model = Model::new(
        ui.ctx(),
        18.,
        Some(4.5),
        false,
        super::model::tones(general),
    );
    let length = (rect.width() - 24.).clamp(1., 74. / model.aspect());
    let bounds =
        egui::Rect::from_center_size(rect.center(), Vec2::new(length, length * model.aspect()));
    super::artwork::Artwork::Model(model).paint(
        ui.painter(),
        bounds,
        Some(false),
        false,
        Color32::WHITE,
    );
    ui.label(RichText::new("Missing girth uses an estimated diameter of 28% of length. Select the target or an added input to edit its girth.").small().color(palette.text_muted));
    ui.add_space(8.);
    ui.separator();
    ui.add_space(8.);
}

pub(super) fn tone_picker(ui: &mut Ui, general: &mut GeneralSettings, palette: &ThemePalette) {
    let tone = &mut general.visualiser_skin_tone;
    ui.horizontal_wrapped(|ui| {
        ui.label("Skin tone");
        for [r, g, b] in super::model::SKIN_TONES {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.), Sense::click());
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                *tone = [r, g, b];
            }
            ui.painter()
                .circle_filled(rect.center(), 9., Color32::from_rgb(r, g, b));
            if *tone == [r, g, b] {
                ui.painter().circle_stroke(
                    rect.center(),
                    11.,
                    Stroke::new(2.0_f32, palette.accent_hover),
                );
            }
        }
        ui.label("Custom");
        ui.color_edit_button_srgb(tone);
    });

    let [_, tip, base] = super::model::tones(general);
    ui.horizontal_wrapped(|ui| {
        for (name, mut color, setting) in [
            ("Tip", tip, &mut general.visualiser_tip_tone),
            ("Base", base, &mut general.visualiser_base_tone),
        ] {
            ui.label(name);
            if ui.color_edit_button_srgb(&mut color).changed() {
                *setting = Some(color);
            }
        }
        if ui
            .small_button("Match skin tone")
            .on_hover_text("Automatically adjust tip and base colors with the skin tone")
            .clicked()
        {
            general.visualiser_tip_tone = None;
            general.visualiser_base_tone = None;
        }
    });
}
