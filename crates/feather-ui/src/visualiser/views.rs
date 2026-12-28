use super::{
    references::TargetShape,
    saved_chars::{character_supports_view, resolve_character_view, CharacterViewKind},
    sidebar::CustomStageInput,
    stage::VisualizeMode,
    RemoteImageState, VisualizeState,
};

use fchat_storage::SavedVisualiserCharacter;

pub const DEFAULT_KG: f64 = 70.0;
pub const MIN_KG: f64 = 0.001;
pub const MAX_KG: f64 = 1.0e12;
pub fn weight_editor(kg: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(kg)
        .speed(0.01)
        .range(MIN_KG..=MAX_KG)
        .max_decimals(3)
        .clamp_existing_to_range(false)
}
/// Profile extraction already converts girth to diameter. Keep the same
/// proportions for the model and the weight estimate when girth is absent.
pub(super) fn diameter_cm(length: f64, width: Option<f64>) -> f64 {
    width
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(length * 0.28)
}
/// Estimate the mass (kg) of a phallic shape (cylinder + hemispherical dome tip) from its
/// length (cm) and diameter (cm), using soft-tissue density slightly below water (`0.95 g/cm³`).
pub fn estimate_phallic_weight_kg(length_cm: f64, diameter_cm: Option<f64>) -> f64 {
    const TISSUE_DENSITY_G_PER_CM3: f64 = 0.95;
    let l = length_cm.clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
    let d = self::diameter_cm(l, diameter_cm);
    let r = d * 0.5;
    let vol_cm3 = if l >= r {
        std::f64::consts::PI * r * r * (l - r / 3.0)
    } else {
        (4.0 / 3.0) * std::f64::consts::PI * r * r * (l * 0.5)
    };
    (vol_cm3 * TISSUE_DENSITY_G_PER_CM3 / 1_000.0).clamp(MIN_KG, MAX_KG)
}

/// Use the actual length change after applying bounds, including when a scale
/// carries over to a view with a different base length.
pub(super) fn resized_dimensions(
    old_cm: f64,
    new_cm: f64,
    width_cm: Option<f64>,
    weight_kg: f64,
    phallic: bool,
) -> (Option<f64>, f64) {
    let ratio = new_cm / old_cm;
    let width = width_cm.map(|w| w * ratio);
    let weight = if phallic {
        estimate_phallic_weight_kg(new_cm, width)
    } else if weight_kg > 0.0 {
        (weight_kg * ratio.powi(3)).clamp(MIN_KG, MAX_KG)
    } else {
        0.0
    };
    (width, weight)
}

impl CustomStageInput {
    pub fn from_character(ch: SavedVisualiserCharacter, view: CharacterViewKind) -> Option<Self> {
        Self::resolve_input(ch, view).map(|(input, _)| input)
    }

    fn resolve_input(
        ch: SavedVisualiserCharacter,
        view: CharacterViewKind,
    ) -> Option<(Self, String)> {
        if !character_supports_view(&ch, view) {
            return None;
        }
        let (_, r) = resolve_character_view(&ch, view)?;
        Some((
            Self {
                label: ch.name.clone(),
                height_cm: r.height_cm,
                base_height_cm: r.height_cm,
                scale: 1.0,
                width_cm: r.width_cm,
                weight_kg: r.weight_kg,
                shape: r.shape,
                view_kind: view,
                image_url: r.image_url,
                front_image_url: if view.is_penis() {
                    ch.penis_image_url.clone()
                } else if view.is_foot() {
                    None
                } else {
                    ch.height_image_url.clone()
                },
                side_image_url: if view.is_penis() {
                    ch.penis_side_image_url.clone()
                } else {
                    None
                },
                character_data: Some(ch),
                character: true,
                colors: Default::default(),
                shared_tones: None,
                force_model: false,
                remote_state: RemoteImageState::None,
            },
            r.label,
        ))
    }
    /// Apply a uniform linear scale multiplier to this custom stage input.
    pub fn apply_scale(&mut self, new_scale: f64) {
        let base = if self.base_height_cm > 0.0 {
            self.base_height_cm
        } else {
            self.height_cm
        };
        let length = super::measurements::scaled_length(base, new_scale);
        (self.width_cm, self.weight_kg) = resized_dimensions(
            self.height_cm,
            length,
            self.width_cm,
            self.weight_kg,
            self.shape == TargetShape::Phallic,
        );
        self.scale = length / base;
        self.height_cm = length;
    }
}
impl VisualizeState {
    /// Apply a uniform linear scale multiplier to the target figure.
    pub fn apply_target_scale(&mut self, new_scale: f64) {
        let base = if self.target_base_cm > 0.0 {
            self.target_base_cm
        } else {
            self.target_cm
        };
        let length = super::measurements::scaled_length(base, new_scale);
        (self.target_width_cm, self.target_kg) = resized_dimensions(
            self.target_cm,
            length,
            self.target_width_cm,
            self.target_kg,
            self.is_penis_subject(),
        );
        self.target_scale = length / base;
        self.target_cm = length;
    }
    pub fn is_penis_subject(&self) -> bool {
        self.target_view.is_penis()
    }
    pub fn is_foot_subject(&self) -> bool {
        self.target_view.is_foot() || self.target_shape == TargetShape::Foot
    }
    pub fn supports_horizontal_layouts(&self) -> bool {
        self.mode == VisualizeMode::Length && (self.is_penis_subject() || self.is_foot_subject())
    }

    /// Recompute `target_kg` and phallic custom-input weights from length & diameter when in
    /// Penis mode.
    pub fn sync_penis_weights(&mut self) {
        if self.is_penis_subject() {
            self.target_kg = estimate_phallic_weight_kg(self.target_cm, self.target_width_cm);
        }
        for inp in &mut self.custom_inputs {
            if inp.shape == TargetShape::Phallic {
                inp.weight_kg = estimate_phallic_weight_kg(inp.height_cm, inp.width_cm);
            }
        }
    }

    pub fn select_shape(&mut self, shape: TargetShape) {
        let previous = self.target_view;
        if self.target_shape != shape {
            self.target_shared_tones = None;
        }
        self.target_shape = shape;
        self.target_view = if shape == TargetShape::Foot
            && matches!(
                previous,
                CharacterViewKind::FootTop | CharacterViewKind::FootSideDown
            ) {
            previous
        } else {
            CharacterViewKind::for_shape(shape, previous.is_side_view())
        };
        self.use_remote_image = false;
        if previous.is_penis() && !self.target_view.is_penis() {
            self.target_kg = DEFAULT_KG;
        }
        self.sync_profile_mode();
    }

    pub(super) fn remove_saved_character(&mut self, name: &str) {
        self.selected_saved_chars.remove(name);
        self.saved_char_views.remove(name);
        self.saved_char_models.remove(name);
        self.saved_colors.remove(name);
        self.saved_char_scales.remove(name);
    }

    pub fn set_penis_side_view(&mut self, side: bool) {
        if self.target_view.is_penis() {
            self.set_target_sub_view(CharacterViewKind::for_shape(TargetShape::Phallic, side));
        } else if self.target_view.is_foot() {
            let next = if side {
                if self.target_view == CharacterViewKind::FootSideDown {
                    CharacterViewKind::FootSideDown
                } else {
                    CharacterViewKind::FootSide
                }
            } else if self.target_view == CharacterViewKind::FootTop {
                CharacterViewKind::FootTop
            } else {
                CharacterViewKind::Foot
            };
            self.set_target_sub_view(next);
        }
        for idx in 0..self.custom_inputs.len() {
            let shape = self.custom_inputs[idx].shape;
            let cur = self.custom_inputs[idx].view_kind;
            if shape == TargetShape::Phallic {
                self.custom_inputs[idx].force_model = false;
                self.set_input_sub_view(
                    idx,
                    CharacterViewKind::for_shape(TargetShape::Phallic, side),
                );
            } else if shape == TargetShape::Foot {
                let next = if side {
                    if cur == CharacterViewKind::FootSideDown {
                        CharacterViewKind::FootSideDown
                    } else {
                        CharacterViewKind::FootSide
                    }
                } else if cur == CharacterViewKind::FootTop {
                    CharacterViewKind::FootTop
                } else {
                    CharacterViewKind::Foot
                };
                self.set_input_sub_view(idx, next);
            }
        }
        self.saved_char_models.clear();
        for view in self.saved_char_views.values_mut() {
            if view.is_penis() {
                *view = CharacterViewKind::for_shape(TargetShape::Phallic, side);
            } else if view.is_foot() {
                *view = if side {
                    if *view == CharacterViewKind::FootSideDown {
                        CharacterViewKind::FootSideDown
                    } else {
                        CharacterViewKind::FootSide
                    }
                } else if *view == CharacterViewKind::FootTop {
                    CharacterViewKind::FootTop
                } else {
                    CharacterViewKind::Foot
                };
            }
        }
    }

    /// Switch the active sub-view (`Top view` / `Side view` or `Sole` / `Side up` / `Side down`)
    /// on the target figure even when no full character profile snapshot is attached.
    pub fn set_target_sub_view(&mut self, view: CharacterViewKind) {
        self.target_view = view;
        if view.is_penis() {
            let next_url = if view.is_horizontal_source() {
                self.side_image_url.clone()
            } else {
                self.front_image_url.clone()
            };
            self.use_remote_image = next_url.is_some();
            if self.remote_image_url != next_url {
                self.remote_image_url = next_url;
                self.remote_image_state = RemoteImageState::None;
            }
        }
    }

    /// Switch the active sub-view on a custom input without needing `character_data`.
    pub fn set_input_sub_view(&mut self, idx: usize, view: CharacterViewKind) {
        let Some(inp) = self.custom_inputs.get_mut(idx) else {
            return;
        };
        inp.view_kind = view;
        if view.is_penis() {
            let next_url = if view.is_horizontal_source() {
                inp.side_image_url.clone()
            } else {
                inp.front_image_url.clone()
            };
            if inp.image_url != next_url {
                inp.image_url = next_url;
                inp.remote_state = RemoteImageState::None;
            }
        }
    }

    pub fn set_target_view(&mut self, view: CharacterViewKind, ch: SavedVisualiserCharacter) {
        let Some((input, label)) = CustomStageInput::resolve_input(ch, view) else {
            return;
        };
        let prop = if view.is_penis() {
            "Penis"
        } else if view.is_foot() {
            "Foot"
        } else {
            "Height"
        };
        let prev_scale = self.target_scale;
        self.label = label;
        self.subject = Some(format!("{}'s {prop}", input.label));
        self.target_view = view;
        self.sync_profile_mode();
        self.target_shape = input.shape;
        self.target_base_cm = input.height_cm;
        self.target_scale = 1.0;
        self.target_cm = input.height_cm;
        self.target_width_cm = input.width_cm;
        self.target_kg = if input.weight_kg > 0.0 {
            input.weight_kg
        } else {
            DEFAULT_KG
        };
        if (prev_scale - 1.0).abs() > 1e-6 {
            self.apply_target_scale(prev_scale);
        }
        self.front_image_url = input.front_image_url;
        self.side_image_url = input.side_image_url;
        self.remote_image_url = input.image_url;
        self.use_remote_image = self.remote_image_url.is_some();
        self.remote_image_state = RemoteImageState::None;
        self.target_shared_tones = None;
        self.target_character_data = input.character_data;
    }
    pub fn set_input_view(&mut self, idx: usize, view: CharacterViewKind) {
        let Some(input) = self.custom_inputs.get_mut(idx) else {
            return;
        };
        let prev_scale = input.scale;
        if let Some(mut next) = input
            .character_data
            .clone()
            .and_then(|ch| CustomStageInput::from_character(ch, view))
        {
            next.label = input.label.clone();
            next.colors = input.colors;
            if (prev_scale - 1.0).abs() > 1e-6 {
                next.apply_scale(prev_scale);
            }
            *input = next;
        }
    }
}
