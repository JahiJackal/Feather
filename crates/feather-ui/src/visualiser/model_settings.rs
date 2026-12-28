//! Global defaults and per-figure colors for the current comparison.
use super::model::Model;
use super::{comparison::Comparison, model::Tones, ItemRef, TargetShape, VisualizeState};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use fchat_storage::GeneralSettings;

pub(crate) fn render(ui: &mut Ui, general: &mut GeneralSettings, palette: &ThemePalette) {
    ui.label(RichText::new("3D penis model").strong());
    ui.small("The visualiser uses a linked image when available. Select the figure and check 3D to use the model instead. Shared BBCode includes the colors of visible 3D models.");
    ui.small("The first recognized skin color in a profile sets its model tone. These swatches are the fallback. Custom tip and base colors are defaults. In the visualiser, use UI Options → 3D model colors to edit individual models.");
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
    skin_picker(ui, &mut general.visualiser_skin_tone, palette);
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
        if ui.small_button("Match skin tone").clicked() {
            general.visualiser_tip_tone = None;
            general.visualiser_base_tone = None;
        }
    });
}

fn skin_picker(ui: &mut Ui, tone: &mut [u8; 3], palette: &ThemePalette) {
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
}

// Separate palettes keep nails and soles out of the other model's tip and base.
#[derive(Clone, Copy, Default)]
pub(super) struct SceneColors {
    phallic: Option<Tones>,
    foot: Option<Tones>,
}

impl SceneColors {
    pub(super) fn get(&self, shape: TargetShape) -> Option<Tones> {
        match shape {
            TargetShape::Phallic => self.phallic,
            TargetShape::Foot => self.foot,
            _ => None,
        }
    }
}

impl VisualizeState {
    pub(super) fn model_colors(&self, id: &ItemRef) -> Option<&SceneColors> {
        match id {
            ItemRef::Target => Some(&self.target_colors),
            ItemRef::Input(i) => Some(&self.custom_inputs.get(*i)?.colors),
            ItemRef::SavedChar(name) => self.saved_colors.get(name),
            ItemRef::Builtin(_) => None,
        }
    }

    pub(super) fn set_model_colors(
        &mut self,
        id: &ItemRef,
        shape: TargetShape,
        tones: Option<Tones>,
    ) {
        let colors = match id {
            ItemRef::Target => &mut self.target_colors,
            ItemRef::Input(i) => &mut self.custom_inputs[*i].colors,
            ItemRef::SavedChar(name) => self.saved_colors.entry(name.clone()).or_default(),
            ItemRef::Builtin(_) => return,
        };
        match shape {
            TargetShape::Phallic => colors.phallic = tones,
            TargetShape::Foot => colors.foot = tones,
            _ => {}
        }
    }
}

fn matched(shape: TargetShape, skin: [u8; 3]) -> Tones {
    if shape == TargetShape::Foot {
        super::model::foot_tones_from_skin(skin, None)
    } else {
        super::model::matched_tones(skin)
    }
}

pub(super) fn scene_picker(
    ui: &mut Ui,
    vis: &mut VisualizeState,
    general: &GeneralSettings,
    palette: &ThemePalette,
) {
    let scene = Comparison::for_dialog(vis, general);
    let mut count = 0;
    for f in scene.figures {
        let Some(original) = f.model_tones else {
            continue;
        };
        count += 1;
        ui.push_id(("model_colors", count), |ui| {
            if count > 1 {
                ui.separator();
            }
            ui.label(RichText::new(format!("{count}. {}", f.title)).strong());
            let mut tones = original;
            skin_picker(ui, &mut tones[0], palette);
            if tones[0] != original[0] {
                // Keep custom accents, including explicit profile nail colors.
                let previous = matched(f.shape, original[0]);
                let next = matched(f.shape, tones[0]);
                for i in 1..=2 {
                    if original[i] == previous[i] {
                        tones[i] = next[i];
                    }
                }
            }
            let labels = if f.shape == TargetShape::Foot {
                ["Nails", "Sole"]
            } else {
                ["Tip", "Base"]
            };
            let edited = vis
                .model_colors(&f.id)
                .and_then(|c| c.get(f.shape))
                .is_some();
            ui.horizontal_wrapped(|ui| {
                for (label, color) in labels.into_iter().zip(&mut tones[1..]) {
                    ui.label(label);
                    ui.color_edit_button_srgb(color);
                }
                if ui.small_button("Match skin tone").clicked() {
                    tones = matched(f.shape, tones[0]);
                }
                if ui
                    .add_enabled(edited, egui::Button::new("Reset").small())
                    .clicked()
                {
                    vis.set_model_colors(&f.id, f.shape, None);
                } else if tones != original {
                    vis.set_model_colors(&f.id, f.shape, Some(tones));
                }
            });
        });
    }
    if count == 0 {
        ui.small("Show a 3D model to edit its colors.");
    } else {
        ui.small("Edits apply to this scene and are included when sharing it.");
    }
}
