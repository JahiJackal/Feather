use super::*;
use crate::profile::cache::ProfileCache;
use crate::visualiser::saved_chars::{
    body_shape_to_str, estimate_foot_length_cm, saved_character_from_entries,
};
use fchat_protocol::{Gender, MappingList};
use fchat_storage::SavedVisualiserCharacter;
use std::sync::Arc;

#[derive(Clone, Default)]
pub(super) struct Person {
    source: Option<(Option<u64>, bool, Gender)>,
    pub data: Arc<SavedVisualiserCharacter>,
    pub view: CharacterViewKind,
    pub missing_foot: bool,
    pub missing_penis: bool,
}

impl Person {
    pub fn refresh(
        &mut self,
        name: &str,
        gender: Gender,
        profiles: &ProfileCache,
        mappings: Option<&MappingList>,
    ) -> Option<f64> {
        let key = name.to_lowercase();
        let source = (profiles.revision(&key), mappings.is_some(), gender);
        if self.source == Some(source) {
            return None;
        }
        self.source = Some(source);
        let profile = profiles.get(&key);
        let entries = profile.map(|p| {
            crate::profile::measurements::extract_profile_compare_entries(p, mappings, gender)
        });
        let height = entries.as_ref().and_then(|e| e.height.as_ref());
        let penis = entries.as_ref().and_then(|e| e.penis.as_ref());
        let mut ch = saved_character_from_entries(name.to_owned(), height, penis, None);
        if height.is_none() {
            let shape = crate::visualize_modal::infer_profile_shape(Some("Height"), gender, 170.)
                .unwrap_or(TargetShape::Male);
            ch.body_shape = body_shape_to_str(shape);
        }
        // Image records and colours are valid even without a corresponding measurement.
        if let Some(profile) = profile {
            let fpm = fchat_protocol::parse_fpm_metadata(&profile.description);
            ch.height_image_url = fpm.feather_height_img;
            ch.penis_image_url = fpm.feather_penis_img;
            ch.penis_side_image_url = fpm.feather_penis_side_img;
            ch.foot_length_cm = fpm
                .feather_foot_len
                .as_deref()
                .and_then(fchat_protocol::parse_fpm_length_cm);
            ch.skin_tone = fpm.feather_skin_color.or(ch.skin_tone);
            ch.nail_color = fpm.feather_nail_color.or(ch.nail_color);
        }
        self.missing_foot = ch.foot_length_cm.is_none();
        self.missing_penis = ch.penis_length_cm.is_none();
        ch.penis_length_cm.get_or_insert(15.);
        let proposed = ch.height_cm;
        ch.height_cm.get_or_insert(170.);
        self.data = Arc::new(ch);
        proposed
    }

    pub fn base(&self) -> f64 {
        match self.view {
            CharacterViewKind::Person => self.data.height_cm.unwrap_or(170.),
            v if v.is_foot() => self
                .data
                .foot_length_cm
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or_else(|| estimate_foot_length_cm(&self.data)),
            _ => self.data.penis_length_cm.unwrap_or(170.),
        }
    }

    pub fn fallback_editor(&mut self, ui: &mut Ui) {
        if self.view.is_foot() && self.missing_foot {
            let mut cm = self
                .data
                .foot_length_cm
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or_else(|| estimate_foot_length_cm(&self.data));
            ui.separator();
            ui.label("Local length at original size");
            if ui
                .add(
                    egui::DragValue::new(&mut cm)
                        .speed(0.1)
                        .suffix(" cm")
                        .range(fchat_protocol::MIN_LENGTH_CM..=fchat_protocol::MAX_LENGTH_CM),
                )
                .changed()
            {
                Arc::make_mut(&mut self.data).foot_length_cm = Some(cm);
            }
            return;
        }
        if self.view.is_penis() && self.missing_penis {
            if let Some(cm) = &mut Arc::make_mut(&mut self.data).penis_length_cm {
                ui.separator();
                ui.label("Local length at original size");
                ui.add(
                    egui::DragValue::new(cm)
                        .speed(0.1)
                        .suffix(" cm")
                        .range(fchat_protocol::MIN_LENGTH_CM..=fchat_protocol::MAX_LENGTH_CM),
                );
            }
        }
    }
}
