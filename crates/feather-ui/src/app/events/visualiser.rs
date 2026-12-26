use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::modals::ActiveModal;
use fchat_protocol::Gender;

impl FeatherApp {
    /// Open the Visualiser from the top-right toolbar button:
    /// - If the Visualiser has already been used this session, reopen it exactly as left.
    /// - Otherwise, initialize it with just the active tab's own character (no extra refs).
    pub(in crate::app) fn open_general_visualiser(&mut self) {
        if !self.modals.visualize.initialized {
            let own_info = self
                .tabs
                .get(self.active_tab_idx)
                .and_then(|t| match &t.mode {
                    TabMode::Connected(sess) => {
                        let name = sess.own_character.clone();
                        let gender = sess
                            .with_character(&name, |c| c.effective_gender())
                            .unwrap_or(Gender::None);
                        Some((name, gender))
                    }
                    _ => None,
                });

            if let Some((own_name, own_gender)) = own_info {
                let fallback_shape = crate::visualize_modal::infer_profile_shape(
                    Some("Height"),
                    own_gender,
                    170.0,
                )
                .unwrap_or(crate::visualize_modal::TargetShape::Male);

                if let Some(own_prof) = self.profiles.get(&own_name.to_lowercase()) {
                    let ext = crate::profile::measurements::extract_profile_compare_entries(
                        own_prof,
                        self.mappings.as_ref(),
                        own_gender,
                    );
                    let chosen_mode = if ext.height.is_some() {
                        Some(crate::profile::measurements::ProfileCompareMode::Height)
                    } else if ext.penis.is_some() {
                        Some(crate::profile::measurements::ProfileCompareMode::Penis)
                    } else if ext.volume.is_some() {
                        Some(crate::profile::measurements::ProfileCompareMode::Volume)
                    } else {
                        None
                    };
                    if let Some(active_mode) = chosen_mode {
                        self.modals.visualize.open_profile_compare(
                            crate::profile::measurements::ProfileCompareContext {
                                character_name: own_name,
                                own_character_name: None,
                                active_mode,
                                target_height: ext.height,
                                target_penis: ext.penis,
                                target_volume: ext.volume,
                                own_height: None,
                                own_penis: None,
                                own_volume: None,
                            },
                        );
                        self.modals.visualize.clear_references();
                    } else {
                        self.modals.visualize.open_for(
                            "5'7\"".into(),
                            170.0,
                            None,
                            Some(own_name.clone()),
                            Some(fallback_shape),
                            None,
                        );
                        self.modals.visualize.clear_references();
                        let mut fallback_char =
                            crate::visualiser::saved_chars::saved_character_from_entries(
                                own_name, None, None, None,
                            );
                        fallback_char.body_shape =
                            crate::visualiser::saved_chars::body_shape_to_str(fallback_shape);
                        fallback_char.height_cm = Some(170.0);
                        self.modals.visualize.target_character_data = Some(fallback_char);
                    }
                } else {
                    self.fetch_profile(own_name.clone());
                    self.modals.visualize.open_for(
                        "5'7\"".into(),
                        170.0,
                        None,
                        Some(own_name.clone()),
                        Some(fallback_shape),
                        None,
                    );
                    self.modals.visualize.clear_references();
                    let mut fallback_char =
                        crate::visualiser::saved_chars::saved_character_from_entries(
                            own_name, None, None, None,
                        );
                    fallback_char.body_shape =
                        crate::visualiser::saved_chars::body_shape_to_str(fallback_shape);
                    fallback_char.height_cm = Some(170.0);
                    self.modals.visualize.target_character_data = Some(fallback_char);
                }
            } else {
                self.modals.visualize.clear_references();
                self.modals.visualize.initialized = true;
            }
        }
        self.modals.return_to_modal = None;
        self.modals.active = ActiveModal::VisualizeMeasurement;
    }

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
        // Populate target character data when opened from a character's profile measurement
        // so "Save <Character>" and click-to-switch Person / Penis / Side View work seamlessly.
        if let Some((owner_name, _)) = subject.as_deref().and_then(|s| s.split_once("'s ")) {
            let owner_trim = owner_name.trim();
            if !owner_trim.is_empty() {
                if let Some(target_prof) = self.profiles.get(&owner_trim.to_lowercase()) {
                    let target_gender = self
                        .tabs
                        .get(self.active_tab_idx)
                        .and_then(|t| match &t.mode {
                            TabMode::Connected(sess) => sess
                                .with_character(owner_trim, |c| c.effective_gender()),
                            _ => None,
                        })
                        .unwrap_or(Gender::None);
                    let ext = crate::profile::measurements::extract_profile_compare_entries(
                        target_prof,
                        self.mappings.as_ref(),
                        target_gender,
                    );
                    self.modals.visualize.target_character_data = Some(
                        crate::visualiser::saved_chars::saved_character_from_entries(
                            owner_trim.to_string(),
                            ext.height.as_ref(),
                            ext.penis.as_ref(),
                            ext.volume.as_ref(),
                        ),
                    );
                }
            }
        }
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
                                &own_name,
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
            let (own_character_name, own_height, own_penis, own_volume) =
                if let Some((own_name, own_g)) = own_info {
                    if own_name.eq_ignore_ascii_case(&character_name) {
                        (None, None, None, None)
                    } else if let Some(own_prof) = self.profiles.get(&own_name.to_lowercase()) {
                        let own_ext =
                            crate::profile::measurements::extract_profile_compare_entries(
                                own_prof,
                                self.mappings.as_ref(),
                                own_g,
                            );
                        (Some(own_name), own_ext.height, own_ext.penis, own_ext.volume)
                    } else {
                        (Some(own_name), None, None, None)
                    }
                } else {
                    (None, None, None, None)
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
                        own_character_name,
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
