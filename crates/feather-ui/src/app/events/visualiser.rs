use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::modals::ActiveModal;
use fchat_protocol::Gender;

impl FeatherApp {
    pub(super) fn visualize_measurement(
        &mut self,
        label: String,
        cm: f64,
        width_cm: Option<f64>,
        subject: Option<String>,
        preferred_shape: Option<crate::visualize_modal::TargetShape>,
        image_url: Option<String>,
    ) {
        if self.modals.active != ActiveModal::None
            && self.modals.active != ActiveModal::VisualizeMeasurement
        {
            self.modals.return_to_modal = Some(self.modals.active);
        }
        self.modals.visualize.open_for(
            label,
            cm,
            width_cm,
            subject.clone(),
            preferred_shape,
            image_url,
        );
        // Automatically add "You" to the Visualiser when comparing another character's
        // Height or Penis and the user's active character has matching profile data.
        if let Some(TabMode::Connected(sess)) = self.tabs.get(self.active_tab_idx).map(|t| &t.mode)
        {
            let own_name = sess.own_character.clone();
            let is_self_subject = subject
                .as_deref()
                .map(|s| {
                    s.to_ascii_lowercase()
                        .starts_with(&format!("{}'s ", own_name.to_ascii_lowercase()))
                })
                .unwrap_or(false);
            if !is_self_subject {
                let is_penis =
                    preferred_shape == Some(crate::visualize_modal::TargetShape::Phallic);
                let is_height = !is_penis
                    && matches!(
                        preferred_shape,
                        Some(
                            crate::visualize_modal::TargetShape::Male
                                | crate::visualize_modal::TargetShape::Female
                        )
                    )
                    && subject
                        .as_deref()
                        .map(|s| s.to_ascii_lowercase().contains("height"))
                        .unwrap_or(false);
                if is_penis || is_height {
                    if let Some(own_prof) = self.profiles.get(&own_name.to_lowercase()) {
                        let own_gender = sess
                            .with_character(&own_name, |c| c.effective_gender())
                            .unwrap_or(Gender::None);
                        if let Some(you_inp) =
                            crate::profile::measurements::build_own_you_stage_input(
                                own_prof,
                                self.mappings.as_ref(),
                                own_gender,
                                is_penis,
                            )
                        {
                            self.modals.visualize.custom_inputs.push(you_inp);
                        }
                    }
                }
            }
        }
        self.modals.active = ActiveModal::VisualizeMeasurement;
    }

    pub(super) fn open_profile_compare(
        &mut self,
        character_name: String,
        initial_mode: Option<crate::profile::measurements::ProfileCompareMode>,
    ) {
        if let Some(target_prof) = self.profiles.get(&character_name.to_lowercase()) {
            let (target_gender, own_info) = if let Some(TabMode::Connected(sess)) =
                self.tabs.get(self.active_tab_idx).map(|t| &t.mode)
            {
                let tg = sess
                    .with_character(&character_name, |c| c.effective_gender())
                    .unwrap_or(Gender::None);
                let own_name = sess.own_character.clone();
                let own_g = sess
                    .with_character(&own_name, |c| c.effective_gender())
                    .unwrap_or(Gender::None);
                (tg, Some((own_name, own_g)))
            } else {
                (Gender::None, None)
            };
            let target_ext =
                crate::profile::measurements::extract_profile_compare_entries(
                    target_prof,
                    self.mappings.as_ref(),
                    target_gender,
                );
            let (own_height, own_penis, own_volume) = if let Some((own_name, own_g)) = own_info {
                if own_name.eq_ignore_ascii_case(&character_name) {
                    (None, None, None)
                } else if let Some(own_prof) = self.profiles.get(&own_name.to_lowercase()) {
                    let own_ext = crate::profile::measurements::extract_profile_compare_entries(
                        own_prof,
                        self.mappings.as_ref(),
                        own_g,
                    );
                    (own_ext.height, own_ext.penis, own_ext.volume)
                } else {
                    (None, None, None)
                }
            } else {
                (None, None, None)
            };

            let target_height = target_ext.height;
            let target_penis = target_ext.penis;
            let target_volume = target_ext.volume;

            let chosen_mode = initial_mode
                .filter(|m| match m {
                    crate::profile::measurements::ProfileCompareMode::Height => {
                        target_height.is_some()
                    }
                    crate::profile::measurements::ProfileCompareMode::Penis => {
                        target_penis.is_some()
                    }
                    crate::profile::measurements::ProfileCompareMode::Volume => {
                        target_volume.is_some()
                    }
                })
                .or_else(|| {
                    if target_height
                        .as_ref()
                        .is_some_and(|e| e.image_url.is_some())
                    {
                        Some(crate::profile::measurements::ProfileCompareMode::Height)
                    } else if target_penis.as_ref().is_some_and(|e| e.image_url.is_some()) {
                        Some(crate::profile::measurements::ProfileCompareMode::Penis)
                    } else if target_height.is_some() {
                        Some(crate::profile::measurements::ProfileCompareMode::Height)
                    } else if target_penis.is_some() {
                        Some(crate::profile::measurements::ProfileCompareMode::Penis)
                    } else if target_volume.is_some() {
                        Some(crate::profile::measurements::ProfileCompareMode::Volume)
                    } else {
                        None
                    }
                });

            if let Some(active_mode) = chosen_mode {
                if self.modals.active != ActiveModal::None
                    && self.modals.active != ActiveModal::VisualizeMeasurement
                {
                    self.modals.return_to_modal = Some(self.modals.active);
                }
                self.modals.visualize.open_profile_compare(
                    crate::profile::measurements::ProfileCompareContext {
                        character_name,
                        active_mode,
                        target_height,
                        target_penis,
                        target_volume,
                        own_height,
                        own_penis,
                        own_volume,
                    },
                );
                self.modals.active = ActiveModal::VisualizeMeasurement;
            }
        }
    }
}
