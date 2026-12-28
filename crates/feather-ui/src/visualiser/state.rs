pub use super::remote::RemoteImageState;
use crate::profile::measurements::{ProfileCompareContext, ProfileCompareMode as Mode};
use crate::visualiser::{
    capture::ShareCapturePhase,
    references::{RefObjectKind, TargetShape},
    saved_chars::{saved_character_from_entries, CharacterViewKind},
    sidebar::{CustomStageInput, NewInputDraft},
    stage::{StageLayoutMode, VisualizeMode},
    ui_options::StageUiOptions,
    volume::{format_short_volume_metric, CumshotTier, VolumeAmount, VolumeStageEntry},
};
use fchat_storage::SavedVisualiserCharacter;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Receiver;

/// Stable identity for an item currently shown on the stage, used for selection/edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ItemRef {
    Target,
    Input(usize),
    SavedChar(String),
    Builtin(RefObjectKind),
}

use super::measurements::LengthUnit;

pub struct VisualizeState {
    pub label: String,
    pub subject: Option<String>,
    pub target_cm: f64,
    /// Unscaled base length (cm) for the target's active view, used to compute `target_scale`.
    pub target_base_cm: f64,
    /// Uniform linear scale multiplier applied across all views of the target character.
    pub target_scale: f64,
    /// Optional explicit real-world width/diameter in cm (e.g. Penis Length × Diameter compare).
    pub target_width_cm: Option<f64>,
    /// Comparison axis (length vs weight).
    pub mode: VisualizeMode,
    /// Layout orientation used in Penis comparison mode.
    pub penis_layout: StageLayoutMode,
    /// Visualiser canvas appearance, card display, and grid element toggles.
    pub ui_options: StageUiOptions,
    /// Target weight in kg for the Weight comparison tab.
    pub target_kg: f64,
    /// Target volume & tier label for the Volume comparison tab.
    pub target_volume: VolumeAmount,
    pub target_volume_tier: String,
    pub volume_custom_str: String,
    pub volume_inputs: Vec<VolumeStageEntry>,
    pub volume_draft_label: String,
    pub volume_draft_value: String,
    pub target_shape: TargetShape,
    /// Active anatomical view (`Person` / `Penis` / `PenisSide`) of the target figure.
    pub target_view: CharacterViewKind,
    pub(super) target_colors: super::model_settings::SceneColors,
    pub(super) saved_colors: HashMap<String, super::model_settings::SceneColors>,
    pub(super) target_shared_tones: Option<super::model::Tones>,
    /// Full character profile measurements for the target (for Save Character & click-to-switch).
    pub target_character_data: Option<SavedVisualiserCharacter>,
    /// When opened from a `[url=...]Visualiser: <size>[/url]` link, holds the remote image URL.
    pub remote_image_url: Option<String>,
    pub front_image_url: Option<String>,
    pub side_image_url: Option<String>,
    pub use_remote_image: bool,
    pub remote_image_state: RemoteImageState,
    pub selected_refs: HashSet<RefObjectKind>,
    /// Names of saved characters currently checked for comparison on the stage.
    pub selected_saved_chars: HashSet<String>,
    /// Per-saved-character view override (`Person` / `Penis` / `PenisSide`).
    pub saved_char_models: HashSet<String>,
    pub saved_char_views: HashMap<String, CharacterViewKind>,
    /// Per-saved-character linear scale multiplier preserved across Person / Foot / Penis views.
    pub saved_char_scales: HashMap<String, f64>,
    /// Selected measurement unit in the floating figure editor card.
    pub editor_unit: LengthUnit,
    /// Ad-hoc comparison inputs added via the collapsible "Add Input" sidebar menu.
    pub custom_inputs: Vec<CustomStageInput>,
    pub new_input_draft: NewInputDraft,
    /// When opened from a character profile's Compare flow, allows switching between Height & Penis.
    pub profile_compare: Option<ProfileCompareContext>,
    pub share_capture: ShareCapturePhase,
    pub share_menu_open: bool,
    pub share_upload_rx: Option<Receiver<Result<String, String>>>,

    /// `(message, is_error, expiry_time_secs)`
    pub share_status: Option<(String, bool, f64)>,
    /// Whether the Visualiser has been opened/initialized at least once this session.
    /// When `true`, clicking the top-bar Visualiser button resumes the current stage as-is.
    pub initialized: bool,
    /// Whether the floating controls panel is expanded over the stage.
    pub sidebar_open: bool,
    /// Currently selected stage figure (for inline edit / view switching / reorder).
    pub selected: Option<ItemRef>,
    /// Stage zoom multiplier (`1.0` = fit all, up to `16.0`).
    pub stage_zoom: f32,
    /// Normalized stage pan offset in `[-1.0, 1.0]` per axis when zoomed in (`stage_zoom > 1.0`).
    pub stage_pan: egui::Vec2,
}

impl Default for VisualizeState {
    fn default() -> Self {
        let mut s = Self {
            label: "5'10\"".to_string(),
            subject: None,
            target_cm: 177.8,
            target_base_cm: 177.8,
            target_scale: 1.0,
            target_width_cm: None,
            mode: VisualizeMode::Length,
            penis_layout: StageLayoutMode::Vertical,

            ui_options: StageUiOptions::default(),
            target_kg: super::views::DEFAULT_KG,
            target_volume: CumshotTier::Unrealistic.volume(),
            target_volume_tier: CumshotTier::Unrealistic.label().to_string(),
            volume_custom_str: "300ml".to_string(),
            volume_inputs: Vec::new(),
            volume_draft_label: String::new(),
            volume_draft_value: "2L".to_string(),
            target_shape: TargetShape::Male,
            target_view: CharacterViewKind::Person,
            target_colors: Default::default(),
            saved_colors: HashMap::new(),
            target_shared_tones: None,
            target_character_data: None,
            remote_image_url: None,
            front_image_url: None,
            side_image_url: None,
            use_remote_image: false,
            remote_image_state: RemoteImageState::None,
            selected_refs: HashSet::new(),
            selected_saved_chars: HashSet::new(),
            saved_char_models: HashSet::new(),
            saved_char_views: HashMap::new(),
            saved_char_scales: HashMap::new(),
            editor_unit: LengthUnit::Cm,
            custom_inputs: Vec::new(),
            new_input_draft: NewInputDraft::default(),
            profile_compare: None,
            share_capture: ShareCapturePhase::Idle,
            share_menu_open: false,
            share_upload_rx: None,

            share_status: None,
            initialized: false,
            sidebar_open: false,
            selected: None,
            stage_zoom: 1.0,
            stage_pan: egui::Vec2::ZERO,
        };
        s.apply_smart_defaults();
        s
    }
}

impl VisualizeState {
    pub fn open_for(
        &mut self,
        label: String,
        cm: f64,
        width_cm: Option<f64>,
        subject: Option<String>,
        preferred_shape: Option<TargetShape>,
        image_url: Option<String>,
    ) {
        let mut ui_options = self.ui_options;
        ui_options.snapshot_background_locked = false;
        *self = Self {
            ui_options,
            penis_layout: self.penis_layout,
            editor_unit: self.editor_unit,
            ..Self::default()
        };
        self.label = label;
        self.subject = subject.filter(|s| !s.trim().is_empty());
        self.target_cm = cm.clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
        self.target_base_cm = self.target_cm;
        self.target_scale = 1.0;
        self.target_width_cm = width_cm.filter(|w| w.is_finite() && *w > 0.0);
        self.mode = VisualizeMode::Length;
        self.remote_image_url = image_url.filter(|u| !u.trim().is_empty());
        self.front_image_url = self.remote_image_url.clone();
        self.use_remote_image = self.remote_image_url.is_some();
        self.apply_defaults_for_shape(preferred_shape);
        self.target_view = CharacterViewKind::for_shape(self.target_shape, false);
        self.sync_penis_weights();
        self.initialized = true;
    }

    /// Open the Visualiser with a character's full profile comparison context (Height &/or Penis)
    /// and the user's own character data ready for live dropdown switching.
    pub fn open_profile_compare(&mut self, ctx: ProfileCompareContext) {
        let mode = ctx.active_mode;
        self.load_profile(ctx, mode);
    }

    /// Switch the active profile comparison mode (`Height`, `Penis`, or `Volume`) in-place,
    /// updating both the target character's measurement and the automatic `"You"` entry.
    pub fn apply_profile_compare_mode(&mut self, mode: Mode) {
        if mode == Mode::Volume {
            self.switch_mode(VisualizeMode::Volume);
        } else if let Some(pc) = self.profile_compare.take() {
            let prev_target_scale = self.target_scale;
            let prev_own_scale = self.custom_inputs.first().map(|i| i.scale).unwrap_or(1.0);
            let target_colors = self.target_colors;
            let own_colors = self.custom_inputs.iter().find_map(|i| {
                let ch = i.character_data.as_ref()?;
                (Some(&ch.name) == pc.own_character_name.as_ref()).then_some(i.colors)
            });
            self.load_profile(pc, mode);
            self.target_colors = target_colors;
            if let (Some(own), Some(colors)) = (self.custom_inputs.first_mut(), own_colors) {
                own.colors = colors;
            }
            if (prev_target_scale - 1.0).abs() > 1e-6 {
                self.apply_target_scale(prev_target_scale);
            }
            if (prev_own_scale - 1.0).abs() > 1e-6 {
                if let Some(own) = self.custom_inputs.first_mut() {
                    own.apply_scale(prev_own_scale);
                }
            }
        }
    }

    fn load_profile(&mut self, mut pc: ProfileCompareContext, mode: Mode) {
        let target_char_snapshot = saved_character_from_entries(
            pc.character_name.clone(),
            pc.target_height.as_ref(),
            pc.target_penis.as_ref(),
            pc.target_volume.as_ref(),
        );
        let own_label = pc
            .own_character_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let own_char_snapshot = saved_character_from_entries(
            own_label.unwrap_or("You").to_string(),
            pc.own_height.as_ref(),
            pc.own_penis.as_ref(),
            pc.own_volume.as_ref(),
        );
        let base = match mode {
            Mode::Height => pc.target_height.as_ref(),
            Mode::Penis => pc.target_penis.as_ref(),
            Mode::Volume => pc.target_height.as_ref().or(pc.target_penis.as_ref()),
        };
        if let Some(entry) = base {
            let prop = if entry.shape == TargetShape::Phallic {
                "Penis"
            } else {
                "Height"
            };
            self.open_for(
                entry.label.clone(),
                entry.cm,
                entry.width_cm,
                Some(format!("{}'s {prop}", pc.character_name)),
                Some(entry.shape),
                entry.image_url.clone(),
            );
            self.side_image_url = entry
                .side_image_url
                .clone()
                .filter(|u| !u.trim().is_empty());
            if let Some(you) = CustomStageInput::from_character(own_char_snapshot, self.target_view)
            {
                self.custom_inputs.push(you);
            }
        } else {
            let mut ui_options = self.ui_options;
            ui_options.snapshot_background_locked = false;
            *self = Self {
                ui_options,
                penis_layout: self.penis_layout,
                ..Self::default()
            };
            self.subject = Some(pc.character_name.clone());
        }
        self.target_character_data = Some(target_char_snapshot);
        if let Some(vol) = &pc.target_volume {
            self.target_volume = vol.amount;
            self.target_volume_tier = vol.tier_label.clone();
            self.volume_custom_str = format_short_volume_metric(vol.amount);
            if let Some(own) = &pc.own_volume {
                self.volume_inputs.push(VolumeStageEntry {
                    title: own_label.unwrap_or("You").to_string(),
                    tier_label: own.tier_label.clone(),
                    amount: own.amount,
                    is_target: false,
                    avatar: None,
                    character: own_label.is_some(),
                });
            }
        }
        pc.active_mode = mode;
        self.profile_compare = Some(pc);
        if mode == Mode::Volume {
            self.mode = VisualizeMode::Volume;
        }
        self.initialized = true;
    }

    pub fn switch_mode(&mut self, mode: VisualizeMode) {
        self.selected = None;
        self.stage_zoom = 1.0;
        self.stage_pan = egui::Vec2::ZERO;
        self.mode = mode;
        self.sync_profile_mode();
        if mode == VisualizeMode::Weight {
            self.sync_penis_weights();
        }
    }

    pub(super) fn sync_profile_mode(&mut self) {
        if let Some(pc) = &mut self.profile_compare {
            pc.active_mode = if self.mode == VisualizeMode::Volume && pc.target_volume.is_some() {
                Mode::Volume
            } else if self.target_view.is_penis() {
                Mode::Penis
            } else {
                Mode::Height
            };
        }
    }

    pub fn remove_input(&mut self, idx: usize) {
        if idx >= self.custom_inputs.len() {
            return;
        }
        self.custom_inputs.remove(idx);
        if let Some(ItemRef::Input(selected)) = &mut self.selected {
            if *selected == idx {
                self.selected = None;
            } else if *selected > idx {
                *selected -= 1;
            }
        }
    }

    pub(crate) fn remove_item(&mut self, item: &ItemRef) {
        match item {
            ItemRef::Input(idx) => {
                self.remove_input(*idx);
            }
            ItemRef::SavedChar(name) => {
                self.remove_saved_character(name);
                if self.selected.as_ref() == Some(item) {
                    self.selected = None;
                }
            }
            ItemRef::Builtin(k) => {
                self.selected_refs.remove(k);
                if self.selected.as_ref() == Some(item) {
                    self.selected = None;
                }
            }
            ItemRef::Target => {}
        }
    }

    pub fn release_loaded_media(&mut self) {
        self.share_capture = ShareCapturePhase::Idle;
        self.remote_image_state = RemoteImageState::None;
        for inp in &mut self.custom_inputs {
            inp.remote_state = RemoteImageState::None;
        }
    }
}

pub(crate) fn volume_display_subject(vis: &VisualizeState) -> Option<String> {
    if let Some(pc) = &vis.profile_compare {
        return Some(format!("{}'s Cumshot", pc.character_name));
    }
    vis.subject.as_deref().map(|s| {
        if let Some((owner, _)) = s.split_once("'s ") {
            format!("{owner}'s Cumshot")
        } else {
            s.to_string()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::measurements::{ProfileCompareEntry, ProfileVolumeEntry};

    #[test]
    fn switching_to_person_restores_body_measurements_before_weight() {
        let entry = |cm, shape| ProfileCompareEntry {
            skin_tone: None,
            nail_color: None,
            foot_length_cm: None,
            foot_label: None,
            sizes: Vec::new(),
            cm,
            shape,
            label: format!("{cm} cm"),
            width_cm: None,
            image_url: None,
            side_image_url: None,
        };
        let mut vis = VisualizeState::default();
        vis.open_profile_compare(ProfileCompareContext {
            character_name: "A".into(),
            own_character_name: Some("SelfChar".into()),
            active_mode: Mode::Penis,
            target_height: Some(entry(180., TargetShape::Male)),
            target_penis: Some(entry(20., TargetShape::Phallic)),
            own_height: Some(entry(150., TargetShape::Female)),
            own_penis: Some(entry(25., TargetShape::Phallic)),
            target_volume: None,
            own_volume: None,
        });
        vis.set_penis_side_view(true);
        vis.set_input_view(0, CharacterViewKind::Penis);
        assert_eq!(vis.target_view, CharacterViewKind::PenisSide);
        assert_eq!(vis.custom_inputs[0].view_kind, CharacterViewKind::Penis);
        vis.set_target_view(
            CharacterViewKind::Person,
            vis.target_character_data.clone().unwrap(),
        );
        vis.set_input_view(0, CharacterViewKind::Person);
        vis.switch_mode(VisualizeMode::Weight);
        assert_eq!(
            vis.profile_compare.as_ref().unwrap().active_mode,
            Mode::Height
        );
        assert_eq!(vis.target_cm, 180.);
        assert_eq!(vis.target_kg, super::super::views::DEFAULT_KG);
        assert_eq!(vis.custom_inputs[0].weight_kg, 0.);
    }

    #[test]
    fn opening_volume_only_profile_resets_both_axes() {
        let mut vis = VisualizeState::default();
        vis.open_for(
            "old".into(),
            124.,
            None,
            None,
            None,
            Some("https://example.org/old".into()),
        );
        vis.selected_saved_chars.insert("old".into());
        vis.open_profile_compare(ProfileCompareContext {
            character_name: "New".into(),
            own_character_name: None,
            active_mode: Mode::Volume,
            target_height: None,
            target_penis: None,
            own_height: None,
            own_penis: None,
            target_volume: Some(ProfileVolumeEntry {
                tier_label: "custom".into(),
                amount: VolumeAmount::Liters(1.),
            }),
            own_volume: None,
        });
        assert!(vis.remote_image_url.is_none() && vis.selected_saved_chars.is_empty());
        assert_eq!(vis.target_volume, VolumeAmount::Liters(1.));
        assert_eq!(
            volume_display_subject(&vis).as_deref(),
            Some("New's Cumshot")
        );
        vis.open_for("next".into(), 150., None, None, None, None);
        assert_eq!(vis.target_volume, VisualizeState::default().target_volume);
    }

    #[test]
    fn remove_item_clears_builtin_saved_and_input_selection() {
        let mut vis = VisualizeState::default();
        vis.selected_refs.insert("avg_male");
        vis.selected = Some(ItemRef::Builtin("avg_male"));
        vis.remove_item(&ItemRef::Builtin("avg_male"));
        assert!(!vis.selected_refs.contains("avg_male"));
        assert_eq!(vis.selected, None);

        vis.selected_saved_chars.insert("Alice".into());
        vis.selected = Some(ItemRef::SavedChar("Alice".into()));
        vis.remove_item(&ItemRef::SavedChar("Alice".into()));
        assert!(!vis.selected_saved_chars.contains("Alice"));
        assert_eq!(vis.selected, None);

        vis.selected = Some(ItemRef::Target);
        vis.remove_item(&ItemRef::Target);
        assert_eq!(vis.selected, Some(ItemRef::Target));
    }
}
