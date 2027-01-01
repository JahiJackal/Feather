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
        self.saved_colors.clear();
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
            self.selected_refs.insert("soda_bottle_2l");
        } else if cm < 115.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("baseball_bat");
        } else if cm < 450.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("avg_male");
        } else if cm < 2_500.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("two_story_house");
        } else {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert("statue_of_liberty");
        }
    }

    fn apply_smart_weight_defaults(&mut self) {
        let kg = self.target_kg;
        if kg < 1.0 {
            self.selected_refs.insert("soda_can");
        } else if kg < 20.0 {
            self.selected_refs.insert("house_cat");
        } else if kg < 200.0 {
            self.selected_refs.insert("avg_male");
        } else if kg < 2_000.0 {
            self.selected_refs.insert("car_sedan");
        } else {
            self.selected_refs.insert("school_bus");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::measurements::ProfileCompareMode;
    use crate::profile::measurements::{ProfileCompareContext, ProfileCompareEntry};
    use std::collections::HashSet;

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
    fn length_defaults_select_single_reference_across_scales() {
        let cases = [
            (0.05, "sand"),
            (20.0, "soda_bottle_2l"),
            (80.0, "baseball_bat"),
            (180.0, "avg_male"),
            (800.0, "two_story_house"),
            (10_000.0, "statue_of_liberty"),
            (1_000_000.0, "everest"),
            (15_000_000_000., "jupiter"),
            (139_140_000_000., "sun"),
            (100_000. * fchat_protocol::LIGHT_YEAR_CM, "milky_way"),
            (fchat_protocol::MAX_LENGTH_CM, "observable_universe"),
        ];
        for (cm, expected) in cases {
            let mut vis = VisualizeState::default();
            vis.open_for(format!("{cm} cm"), cm, None, None, None, None);
            assert_eq!(
                vis.selected_refs,
                HashSet::from([expected]),
                "unexpected length default for {cm} cm"
            );
        }
    }

    #[test]
    fn weight_defaults_select_single_reference_across_scales() {
        let cases = [
            (0.4, "soda_can"),
            (5.0, "house_cat"),
            (80.0, "avg_male"),
            (1_200.0, "car_sedan"),
            (10_000.0, "school_bus"),
        ];
        for (kg, expected) in cases {
            let mut vis = VisualizeState::default();
            vis.mode = VisualizeMode::Weight;
            vis.target_kg = kg;
            vis.apply_smart_defaults();
            assert_eq!(
                vis.selected_refs,
                HashSet::from([expected]),
                "unexpected weight default for {kg} kg"
            );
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
            assert_eq!(height_refs, HashSet::from(["avg_male"]));
            vis.apply_profile_compare_mode(ProfileCompareMode::Penis);
            let bottle = HashSet::from(["soda_bottle_2l"]);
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
