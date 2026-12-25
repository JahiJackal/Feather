use super::stage::VisualizeMode;
use crate::profile::measurements::ProfileCompareMode;
use crate::visualize_modal::{RefObjectKind, TargetShape, VisualizeState};

impl VisualizeState {
    pub fn apply_smart_defaults(&mut self) {
        let penis_mode = self
            .profile_compare
            .as_ref()
            .is_some_and(|pc| pc.active_mode == ProfileCompareMode::Penis)
            || self.target_shape == TargetShape::Phallic;
        self.apply_defaults_for_shape(penis_mode.then_some(TargetShape::Phallic));
    }

    pub(crate) fn apply_defaults_for_shape(&mut self, preferred_shape: Option<TargetShape>) {
        self.selected_refs.clear();
        self.selected_custom_refs.clear();
        self.custom_inputs.clear();
        self.custom_target_preset_id = None;
        if self.mode == VisualizeMode::Weight {
            self.apply_smart_weight_defaults();
        } else if preferred_shape == Some(TargetShape::Phallic) {
            self.target_shape = TargetShape::Phallic;
            self.selected_refs.insert(RefObjectKind::SodaBottle2L);
        } else {
            self.apply_smart_length_defaults();
            if let Some(shape) = preferred_shape {
                self.target_shape = shape;
            }
        }
    }

    fn apply_smart_length_defaults(&mut self) {
        let cm = self.target_cm;
        if cm < 42.0 {
            self.target_shape = TargetShape::Cylinder;
            self.selected_refs.insert(RefObjectKind::SodaCan);
            self.selected_refs.insert(RefObjectKind::SodaBottle500);
            self.selected_refs.insert(RefObjectKind::SodaBottle2L);
        } else if cm < 115.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert(RefObjectKind::SodaBottle2L);
            self.selected_refs.insert(RefObjectKind::BaseballBat);
            self.selected_refs.insert(RefObjectKind::AvgFemale);
        } else if cm < 450.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert(RefObjectKind::AvgFemale);
            self.selected_refs.insert(RefObjectKind::AvgMale);
            self.selected_refs.insert(RefObjectKind::Doorway);
        } else if cm < 2_500.0 {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert(RefObjectKind::AvgMale);
            self.selected_refs.insert(RefObjectKind::Giraffe);
            self.selected_refs.insert(RefObjectKind::TwoStoryHouse);
        } else {
            self.target_shape = TargetShape::Male;
            self.selected_refs.insert(RefObjectKind::StatueOfLiberty);
            self.selected_refs.insert(RefObjectKind::EiffelTower);
            self.selected_refs.insert(RefObjectKind::EmpireState);
        }
    }

    fn apply_smart_weight_defaults(&mut self) {
        let kg = self.target_kg;
        if kg < 1.0 {
            self.selected_refs.insert(RefObjectKind::Smartphone);
            self.selected_refs.insert(RefObjectKind::SodaCan);
            self.selected_refs.insert(RefObjectKind::Ruler1Ft);
            self.selected_refs.insert(RefObjectKind::SodaBottle500);
        } else if kg < 20.0 {
            self.selected_refs.insert(RefObjectKind::SodaBottle2L);
            self.selected_refs.insert(RefObjectKind::HouseCat);
            self.selected_refs.insert(RefObjectKind::BaseballBat);
            self.selected_refs.insert(RefObjectKind::AvgFemale);
        } else if kg < 200.0 {
            self.selected_refs.insert(RefObjectKind::AvgFemale);
            self.selected_refs.insert(RefObjectKind::AvgMale);
            self.selected_refs.insert(RefObjectKind::Doorway);
        } else if kg < 2_000.0 {
            self.selected_refs.insert(RefObjectKind::AvgMale);
            self.selected_refs.insert(RefObjectKind::Giraffe);
            self.selected_refs.insert(RefObjectKind::CarSedan);
            self.selected_refs.insert(RefObjectKind::Elephant);
        } else {
            self.selected_refs.insert(RefObjectKind::SchoolBus);
            self.selected_refs.insert(RefObjectKind::TwoStoryHouse);
            self.selected_refs.insert(RefObjectKind::StatueOfLiberty);
            self.selected_refs.insert(RefObjectKind::EiffelTower);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::measurements::{ProfileCompareContext, ProfileCompareEntry};

    fn entry(cm: f64, shape: TargetShape) -> ProfileCompareEntry {
        ProfileCompareEntry {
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
                active_mode: ProfileCompareMode::Height,
                target_height: Some(entry(180., TargetShape::Female)),
                target_penis: Some(entry(cm, TargetShape::Phallic)),
                target_volume: None,
                own_height: None,
                own_penis: Some(entry(16., TargetShape::Phallic)),
                own_volume: None,
            });
            let height_refs = vis.selected_refs.clone();
            assert!(height_refs.contains(&RefObjectKind::Doorway));
            vis.apply_profile_compare_mode(ProfileCompareMode::Penis);
            let bottle = std::collections::HashSet::from([RefObjectKind::SodaBottle2L]);
            assert_eq!(vis.selected_refs, bottle);
            assert_eq!(vis.custom_inputs[0].label, "You");
            vis.selected_refs.insert(RefObjectKind::BaseballBat);
            vis.apply_smart_defaults();
            assert_eq!(vis.selected_refs, bottle);
            assert_eq!(vis.target_shape, TargetShape::Phallic);
            vis.apply_profile_compare_mode(ProfileCompareMode::Height);
            assert_eq!(vis.selected_refs, height_refs);
            assert_eq!(vis.target_shape, TargetShape::Female);
        }
    }
}
