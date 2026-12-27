use super::references::{RefCategory, REF_OBJECTS};
use super::stage::VisualizeMode;

use super::{TargetShape, VisualizeState};

impl VisualizeState {
    pub fn apply_smart_defaults(&mut self) {
        let preferred = if self.is_penis_subject() {
            Some(TargetShape::Phallic)
        } else {
            Some(self.target_shape)
        };
        self.apply_defaults_for_shape(preferred);
    }

    pub(crate) fn apply_defaults_for_shape(&mut self, preferred_shape: Option<TargetShape>) {
        self.clear_references();
        self.pick_defaults(preferred_shape);
    }
    pub fn clear_references(&mut self) {
        self.selected = None;
        self.selected_refs.clear();
        self.selected_saved_chars.clear();
        self.saved_char_views.clear();
        self.saved_char_models.clear();
        self.custom_inputs.clear();
    }
    fn pick_defaults(&mut self, preferred_shape: Option<TargetShape>) {
        if self.mode == VisualizeMode::Weight {
            self.apply_smart_weight_defaults();
        } else if preferred_shape == Some(TargetShape::Phallic) {
            self.target_shape = TargetShape::Phallic;
            self.selected_refs.insert("soda_bottle_2l");
        } else if preferred_shape == Some(TargetShape::Foot) {
            self.target_shape = TargetShape::Foot;
            self.selected_refs.insert("soda_bottle_2l");
        } else {
            self.apply_smart_length_defaults();
            if let Some(shape) = preferred_shape {
                self.target_shape = shape;
            }
        }
    }

    fn apply_smart_length_defaults(&mut self) {
        let cm = self.target_cm;
        if cm < 5.0 || cm >= 100_000.0 {
            let category = if cm < 5.0 {
                self.target_shape = TargetShape::Cylinder;
                RefCategory::Micro
            } else {
                self.target_shape = TargetShape::Male;
                RefCategory::Macro
            };
            // Match by ratio so a default reference cannot dwarf a microscopic target.
            let distance = |height: f64| (height / cm).max(cm / height);
            if let Some(nearest) = REF_OBJECTS
                .iter()
                .filter(|spec| spec.category == category)
                .min_by(|a, b| distance(a.height_cm).total_cmp(&distance(b.height_cm)))
            {
                self.selected_refs.insert(nearest.kind);
            }
        } else if cm < 42.0 {
            self.target_shape = TargetShape::Cylinder;
            self.selected_refs.insert("soda_can");
            self.selected_refs.insert("soda_bottle_500");
            self.selected_refs.insert("soda_bottle_2l");
        } else if cm < 115.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("soda_bottle_2l");
            self.selected_refs.insert("baseball_bat");
            self.selected_refs.insert("avg_female");
        } else if cm < 450.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("avg_female");
            self.selected_refs.insert("avg_male");
            self.selected_refs.insert("doorway");
        } else if cm < 2_500.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("avg_male");
            self.selected_refs.insert("giraffe");
            self.selected_refs.insert("two_story_house");
        } else {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("statue_of_liberty");
            self.selected_refs.insert("eiffel_tower");
            self.selected_refs.insert("empire_state");
        }
    }

    fn apply_smart_weight_defaults(&mut self) {
        let kg = self.target_kg;
        if kg < 1.0 {
            self.selected_refs.insert("smartphone");
            self.selected_refs.insert("soda_can");
            self.selected_refs.insert("ruler_1ft");
            self.selected_refs.insert("soda_bottle_500");
        } else if kg < 20.0 {
            self.selected_refs.insert("soda_bottle_2l");
            self.selected_refs.insert("house_cat");
            self.selected_refs.insert("baseball_bat");
            self.selected_refs.insert("avg_female");
        } else if kg < 200.0 {
            self.selected_refs.insert("avg_female");
            self.selected_refs.insert("avg_male");
            self.selected_refs.insert("doorway");
        } else if kg < 2_000.0 {
            self.selected_refs.insert("avg_male");
            self.selected_refs.insert("giraffe");
            self.selected_refs.insert("car_sedan");
            self.selected_refs.insert("elephant");
        } else {
            self.selected_refs.insert("school_bus");
            self.selected_refs.insert("two_story_house");
            self.selected_refs.insert("statue_of_liberty");
            self.selected_refs.insert("eiffel_tower");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::measurements::ProfileCompareMode;
    use crate::profile::measurements::{ProfileCompareContext, ProfileCompareEntry};

    fn entry(cm: f64, shape: TargetShape) -> ProfileCompareEntry {
        ProfileCompareEntry {
            skin_tone: None,
            nail_color: None,
            foot_length_cm: None,
            foot_label: None,
            sizes: Vec::new(),
            label: format!("{cm} cm"),
            cm,
            width_cm: None,
            shape,
            image_url: None,
            side_image_url: None,
        }
    }

    #[test]
    fn penis_comparison_only_selects_the_bottle_at_any_length() {
        let mut vis = VisualizeState::default();
        for cm in [15., 60., 140., 500., 3000.] {
            vis.open_profile_compare(ProfileCompareContext {
                character_name: "Example".into(),
                own_character_name: Some("MyChar".into()),
                active_mode: ProfileCompareMode::Height,
                target_height: Some(entry(180., TargetShape::Female)),
                target_penis: Some(entry(cm, TargetShape::Phallic)),
                target_volume: None,
                own_height: None,
                own_penis: Some(entry(16., TargetShape::Phallic)),
                own_volume: None,
            });
            let height_refs = vis.selected_refs.clone();
            assert!(height_refs.contains("doorway"));
            vis.apply_profile_compare_mode(ProfileCompareMode::Penis);
            let bottle = std::collections::HashSet::from(["soda_bottle_2l"]);
            assert_eq!(vis.selected_refs, bottle);
            assert_eq!(vis.custom_inputs[0].label, "MyChar");
            vis.selected_refs.insert("baseball_bat");
            vis.apply_smart_defaults();
            assert_eq!(vis.selected_refs, bottle);
            assert_eq!(vis.target_shape, TargetShape::Phallic);
            vis.apply_profile_compare_mode(ProfileCompareMode::Height);
            assert_eq!(vis.selected_refs, height_refs);
            assert_eq!(vis.target_shape, TargetShape::Female);
        }
    }
}
