//! Measurement Visualiser modal (`ActiveModal::VisualizeMeasurement`):
//! Renders crisp black vector silhouettes on a white background with dual Metric & Imperial
//! scale markings so the user can visually compare any right-clicked measurement against
//! common everyday objects, people, animals, and famous landmarks.

use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::svg_silhouettes::{self, get_or_rasterize_silhouette, SvgSilhouetteDef};
use crate::theme::ThemePalette;
use crate::visualize_presets::{
    copy_color_image_to_clipboard, crop_color_image, spawn_remote_preset_fetch,
    DownloadedRemotePreset,
};
use crate::visualiser::preset_cache::{
    clear_visualiser_preset_cache, get_or_load_preset, seed_preset_texture, PresetTexLookup,
};
use crate::visualiser::sidebar::{CustomStageInput, NewInputDraft};
use crate::visualiser::stage::{
    format_short_imperial, format_short_metric, format_short_weight,
    format_short_weight_imperial, paint_comparison_stage, StageItem, StageLayoutMode,
    VisualizeMode,
};
use crate::visualiser::volume::{
    format_container_summary, format_short_volume_imperial, format_short_volume_metric,
    CumshotTier, VolumeAmount, VolumeStageEntry,
};
use crate::visualiser::volume_stage::paint_volume_stage;
use egui::{Color32, Pos2, Rect, RichText, Sense, TextureHandle, TextureOptions, Vec2};
use fchat_storage::{CustomVisualiserPreset, GeneralSettings};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetShape {
    Male,
    Female,
    Cylinder,
    Phallic,
    BoxPillar,
    Sphere,
}

impl TargetShape {
    pub const ALL: &'static [Self] = &[
        Self::Male,
        Self::Female,
        Self::Cylinder,
        Self::Phallic,
        Self::BoxPillar,
        Self::Sphere,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Male => "Human (Male)",
            Self::Female => "Human (Female)",
            Self::Cylinder => "Cylinder / Rod",
            Self::Phallic => "Phallic",
            Self::BoxPillar => "Box / Pillar",
            Self::Sphere => "Sphere / Circle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefCategory {
    Small,
    PeopleAndEveryday,
    Buildings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefObjectKind {
    SodaCan,
    Smartphone,
    SodaBottle500,
    HouseCat,
    Ruler1Ft,
    SodaBottle2L,
    BaseballBat,
    CarSedan,
    AvgFemale,
    AvgMale,
    Doorway,
    SchoolBus,
    Elephant,
    Giraffe,
    TwoStoryHouse,
    StatueOfLiberty,
    BigBen,
    GreatPyramid,
    EiffelTower,
    EmpireState,
    BurjKhalifa,
}

#[derive(Debug, Clone, Copy)]
pub struct RefObjectSpec {
    pub kind: RefObjectKind,
    pub name: &'static str,
    pub height_cm: f64,
    pub weight_kg: f64,
    pub category: RefCategory,
}

pub const REF_OBJECTS: &[RefObjectSpec] = &[
    // Small Objects
    RefObjectSpec { kind: RefObjectKind::SodaCan, name: "Soda Can (12 oz)", height_cm: 12.3, weight_kg: 0.36, category: RefCategory::Small },
    RefObjectSpec { kind: RefObjectKind::Smartphone, name: "Smartphone", height_cm: 15.0, weight_kg: 0.20, category: RefCategory::Small },
    RefObjectSpec { kind: RefObjectKind::SodaBottle500, name: "Soda Bottle (500 ml)", height_cm: 20.5, weight_kg: 0.50, category: RefCategory::Small },
    RefObjectSpec { kind: RefObjectKind::HouseCat, name: "House Cat", height_cm: 25.0, weight_kg: 4.5, category: RefCategory::Small },
    RefObjectSpec { kind: RefObjectKind::Ruler1Ft, name: "Ruler (1 ft)", height_cm: 30.48, weight_kg: 0.05, category: RefCategory::Small },
    RefObjectSpec { kind: RefObjectKind::SodaBottle2L, name: "2L Soda Bottle", height_cm: 31.0, weight_kg: 2.1, category: RefCategory::Small },
    RefObjectSpec { kind: RefObjectKind::BaseballBat, name: "Baseball Bat", height_cm: 86.0, weight_kg: 0.9, category: RefCategory::Small },
    // People & Everyday
    RefObjectSpec { kind: RefObjectKind::CarSedan, name: "Sedan Car", height_cm: 145.0, weight_kg: 1_500.0, category: RefCategory::PeopleAndEveryday },
    RefObjectSpec { kind: RefObjectKind::AvgFemale, name: "Average Female", height_cm: 164.0, weight_kg: 72.0, category: RefCategory::PeopleAndEveryday },
    RefObjectSpec { kind: RefObjectKind::AvgMale, name: "Average Male", height_cm: 177.0, weight_kg: 85.0, category: RefCategory::PeopleAndEveryday },
    RefObjectSpec { kind: RefObjectKind::Doorway, name: "Standard Doorway", height_cm: 203.0, weight_kg: 35.0, category: RefCategory::PeopleAndEveryday },
    RefObjectSpec { kind: RefObjectKind::SchoolBus, name: "School Bus", height_cm: 320.0, weight_kg: 12_500.0, category: RefCategory::PeopleAndEveryday },
    RefObjectSpec { kind: RefObjectKind::Elephant, name: "African Elephant", height_cm: 330.0, weight_kg: 6_000.0, category: RefCategory::PeopleAndEveryday },
    RefObjectSpec { kind: RefObjectKind::Giraffe, name: "Giraffe", height_cm: 520.0, weight_kg: 1_200.0, category: RefCategory::PeopleAndEveryday },
    // Famous Buildings & Landmarks
    RefObjectSpec { kind: RefObjectKind::TwoStoryHouse, name: "2-Story House", height_cm: 800.0, weight_kg: 90_000.0, category: RefCategory::Buildings },
    RefObjectSpec { kind: RefObjectKind::StatueOfLiberty, name: "Statue of Liberty", height_cm: 9_300.0, weight_kg: 225_000.0, category: RefCategory::Buildings },
    RefObjectSpec { kind: RefObjectKind::BigBen, name: "Big Ben", height_cm: 9_600.0, weight_kg: 8_667_000.0, category: RefCategory::Buildings },
    RefObjectSpec { kind: RefObjectKind::GreatPyramid, name: "Great Pyramid", height_cm: 13_880.0, weight_kg: 5_900_000_000.0, category: RefCategory::Buildings },
    RefObjectSpec { kind: RefObjectKind::EiffelTower, name: "Eiffel Tower", height_cm: 33_000.0, weight_kg: 10_100_000.0, category: RefCategory::Buildings },
    RefObjectSpec { kind: RefObjectKind::EmpireState, name: "Empire State Bldg", height_cm: 44_320.0, weight_kg: 331_000_000.0, category: RefCategory::Buildings },
    RefObjectSpec { kind: RefObjectKind::BurjKhalifa, name: "Burj Khalifa", height_cm: 82_800.0, weight_kg: 500_000_000.0, category: RefCategory::Buildings },
];

/// Stable identity for an item currently shown on the stage, used for selection/edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ItemRef {
    Target,
    Input(usize),
    Preset(String),
    Builtin(RefObjectKind),
}

pub enum RemoteImageState {
    None,
    Loading,
    Ready {
        texture: TextureHandle,
        aspect: f32,
    },
    Error(String),
}

pub struct VisualizeState {
    pub label: String,
    pub subject: Option<String>,
    pub target_cm: f64,
    /// Optional explicit real-world width/diameter in cm (e.g. Penis Length × Diameter compare).
    pub target_width_cm: Option<f64>,
    /// Comparison axis (length vs weight).
    pub mode: VisualizeMode,
    /// Layout orientation used in Penis comparison mode.
    pub penis_layout: StageLayoutMode,
    /// Whether Penis mode uses the side-view silhouette & FPM `featherpenissideimg`.
    pub penis_side_view: bool,
    /// When true, character cards show only the character's profile picture (no text box).
    pub avatar_only_cards: bool,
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
    /// When set, renders the target measurement using the matching custom preset's PNG/SVG.
    pub custom_target_preset_id: Option<String>,
    /// When opened from a `[url=...]Visualiser: <size>[/url]` link, holds the remote image URL.
    pub remote_image_url: Option<String>,
    pub front_image_url: Option<String>,
    pub side_image_url: Option<String>,
    pub use_remote_image: bool,
    pub remote_image_rx: Option<Receiver<Result<DownloadedRemotePreset, String>>>,
    pub remote_image_state: RemoteImageState,
    pub save_preset_name: String,
    pub save_preset_status: Option<(String, bool)>,
    pub save_preset_modal_open: bool,
    pub selected_refs: HashSet<RefObjectKind>,
    pub selected_custom_refs: HashSet<String>,
    /// Ad-hoc comparison inputs added via the collapsible "Add Input" sidebar menu.
    pub custom_inputs: Vec<CustomStageInput>,
    pub new_input_draft: NewInputDraft,
    /// When opened from a character profile's Compare flow, allows switching between Height & Penis.
    pub profile_compare: Option<crate::profile::measurements::ProfileCompareContext>,
    pub pending_share_capture: bool,
    pub share_capture_delay: bool,
    pub share_menu_open: bool,
    pub share_upload_rx: Option<Receiver<Result<String, String>>>,
    pub last_stage_rect: Option<Rect>,
    /// `(message, is_error, expiry_time_secs)`
    pub share_status: Option<(String, bool, f64)>,
    /// Whether the floating controls panel is expanded over the stage.
    pub sidebar_open: bool,
    /// Currently selected stage figure (for inline edit / reorder / rename).
    pub selected: Option<ItemRef>,
    /// Text buffer backing the rename field in the floating editor.
    pub rename_buffer: String,
}

impl Default for VisualizeState {
    fn default() -> Self {
        let mut s = Self {
            label: "5'10\"".to_string(),
            subject: None,
            target_cm: 177.8,
            target_width_cm: None,
            mode: VisualizeMode::Length,
            penis_layout: StageLayoutMode::Vertical,
            penis_side_view: false,
            avatar_only_cards: false,
            target_kg: 70.0,
            target_volume: CumshotTier::Unrealistic.volume(),
            target_volume_tier: CumshotTier::Unrealistic.label().to_string(),
            volume_custom_str: "300ml".to_string(),
            volume_inputs: Vec::new(),
            volume_draft_label: String::new(),
            volume_draft_value: "2L".to_string(),
            target_shape: TargetShape::Male,
            custom_target_preset_id: None,
            remote_image_url: None,
            front_image_url: None,
            side_image_url: None,
            use_remote_image: false,
            remote_image_rx: None,
            remote_image_state: RemoteImageState::None,
            save_preset_name: String::new(),
            save_preset_status: None,
            save_preset_modal_open: false,
            selected_refs: HashSet::new(),
            selected_custom_refs: HashSet::new(),
            custom_inputs: Vec::new(),
            new_input_draft: NewInputDraft::default(),
            profile_compare: None,
            pending_share_capture: false,
            share_capture_delay: false,
            share_menu_open: false,
            share_upload_rx: None,
            last_stage_rect: None,
            share_status: None,
            sidebar_open: false,
            selected: None,
            rename_buffer: String::new(),
        };
        s.apply_smart_defaults();
        s
    }
}

impl VisualizeState {
    pub fn is_penis_mode(&self) -> bool {
        self.mode == VisualizeMode::Length
            && (self.target_shape == TargetShape::Phallic
                || self.profile_compare.as_ref().is_some_and(|pc| {
                    pc.active_mode == crate::profile::measurements::ProfileCompareMode::Penis
                }))
    }

    pub fn set_penis_side_view(&mut self, side: bool) {
        self.penis_side_view = side;
        let next_url = if side {
            self.side_image_url.clone()
        } else {
            self.front_image_url.clone()
        };
        if self.remote_image_url != next_url {
            self.remote_image_url = next_url;
            self.use_remote_image = self.remote_image_url.is_some();
            self.remote_image_rx = None;
            self.remote_image_state = RemoteImageState::None;
        }
        for inp in &mut self.custom_inputs {
            if inp.shape == TargetShape::Phallic {
                let inp_next = if side {
                    inp.side_image_url.clone()
                } else {
                    inp.front_image_url.clone()
                };
                if inp.image_url != inp_next {
                    inp.image_url = inp_next;
                    inp.remote_rx = None;
                    inp.remote_state = RemoteImageState::None;
                }
            }
        }
    }

    pub fn open_for(
        &mut self,
        label: String,
        cm: f64,
        width_cm: Option<f64>,
        subject: Option<String>,
        preferred_shape: Option<TargetShape>,
        image_url: Option<String>,
    ) {
        self.label = label;
        self.subject = subject.filter(|s| !s.trim().is_empty());
        self.target_cm = cm.max(0.5);
        self.target_width_cm = width_cm.filter(|w| *w > 0.1);
        self.mode = VisualizeMode::Length;
        self.custom_target_preset_id = None;
        self.remote_image_url = image_url.filter(|u| !u.trim().is_empty());
        self.front_image_url = self.remote_image_url.clone();
        self.side_image_url = None;
        self.use_remote_image = self.remote_image_url.is_some();
        self.remote_image_rx = None;
        self.remote_image_state = RemoteImageState::None;
        self.save_preset_name = self
            .subject
            .clone()
            .unwrap_or_else(|| format!("Visualiser ({})", self.label));
        self.save_preset_status = None;
        self.save_preset_modal_open = false;
        self.profile_compare = None;
        self.pending_share_capture = false;
        self.share_capture_delay = false;
        self.share_menu_open = false;
        self.share_upload_rx = None;
        self.share_status = None;
        self.sidebar_open = false;
        self.selected = None;
        self.rename_buffer.clear();
        self.apply_defaults_for_shape(preferred_shape);
    }

    /// Open the Visualiser with a character's full profile comparison context (Height &/or Penis)
    /// and the user's own character data ready for live dropdown switching.
    pub fn open_profile_compare(
        &mut self,
        ctx: crate::profile::measurements::ProfileCompareContext,
    ) {
        let mode = ctx.active_mode;
        self.profile_compare = Some(ctx);
        self.apply_profile_compare_mode(mode);
    }

    /// Switch the active profile comparison mode (`Height`, `Penis`, or `Volume`) in-place,
    /// updating both the target character's measurement and the automatic `"You"` entry.
    pub fn apply_profile_compare_mode(
        &mut self,
        mode: crate::profile::measurements::ProfileCompareMode,
    ) {
        let Some(mut pc) = self.profile_compare.take() else {
            return;
        };
        // Always pre-seed volume data from the profile compare context when available
        // so switching to the Volume tab directly works seamlessly too.
        if let Some(ref vol) = pc.target_volume {
            self.target_volume = vol.amount;
            self.target_volume_tier = vol.tier_label.clone();
            self.volume_inputs.clear();
            if let Some(ref own_vol) = pc.own_volume {
                self.volume_inputs.push(VolumeStageEntry {
                    title: "You".to_string(),
                    tier_label: own_vol.tier_label.clone(),
                    amount: own_vol.amount,
                    is_target: false,
                    avatar: None,
                });
            }
        }
        if mode == crate::profile::measurements::ProfileCompareMode::Volume {
            if let Some(ref vol) = pc.target_volume {
                pc.active_mode = mode;
                self.mode = VisualizeMode::Volume;
                self.subject = Some(format!("{}'s Cumshot", pc.character_name));
                self.label = format_container_summary(vol.amount);
                self.sidebar_open = false;
                self.selected = None;
            }
            self.profile_compare = Some(pc);
            return;
        }
        let (target_opt, own_opt, prop_name) = match mode {
            crate::profile::measurements::ProfileCompareMode::Height => {
                (pc.target_height.clone(), pc.own_height.clone(), "Height")
            }
            crate::profile::measurements::ProfileCompareMode::Penis => {
                (pc.target_penis.clone(), pc.own_penis.clone(), "Penis")
            }
            crate::profile::measurements::ProfileCompareMode::Volume => unreachable!(),
        };
        if let Some(entry) = target_opt {
            pc.active_mode = mode;
            let side_img = entry.side_image_url.clone();
            self.open_for(
                entry.label,
                entry.cm,
                entry.width_cm,
                Some(format!("{}'s {prop_name}", pc.character_name)),
                Some(entry.shape),
                entry.image_url,
            );
            self.side_image_url = side_img.filter(|u| !u.trim().is_empty());
            if let Some(you) = own_opt {
                self.custom_inputs.push(CustomStageInput {
                    label: "You".to_string(),
                    height_cm: you.cm,
                    width_cm: you.width_cm,
                    weight_kg: 0.0,
                    shape: you.shape,
                    custom_preset_id: None,
                    image_url: you.image_url.clone(),
                    front_image_url: you.image_url,
                    side_image_url: you.side_image_url,
                    remote_rx: None,
                    remote_state: RemoteImageState::None,
                });
            }
            if mode == crate::profile::measurements::ProfileCompareMode::Penis
                && self.penis_side_view
            {
                self.set_penis_side_view(true);
            }
        }
        self.profile_compare = Some(pc);
    }

    pub fn release_loaded_media(&mut self) {
        if !matches!(self.remote_image_state, RemoteImageState::None) {
            self.remote_image_state = RemoteImageState::None;
        }
        self.remote_image_rx = None;
        for inp in &mut self.custom_inputs {
            if !matches!(inp.remote_state, RemoteImageState::None) {
                inp.remote_state = RemoteImageState::None;
            }
            inp.remote_rx = None;
        }
    }
}

fn volume_display_subject(vis: &VisualizeState) -> Option<String> {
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

fn target_shape_svg(shape: TargetShape, penis_side_view: bool) -> SvgSilhouetteDef {
    match shape {
        TargetShape::Male => svg_silhouettes::SVG_HUMAN_MALE,
        TargetShape::Female => svg_silhouettes::SVG_HUMAN_FEMALE,
        TargetShape::Cylinder => svg_silhouettes::SVG_CYLINDER,
        TargetShape::Phallic => {
            if penis_side_view {
                svg_silhouettes::SVG_PHALLIC_SIDE
            } else {
                svg_silhouettes::SVG_PHALLIC
            }
        }
        TargetShape::BoxPillar => svg_silhouettes::SVG_BOX_PILLAR,
        TargetShape::Sphere => svg_silhouettes::SVG_SPHERE,
    }
}

fn ref_object_svg(kind: RefObjectKind) -> SvgSilhouetteDef {
    match kind {
        RefObjectKind::SodaCan => svg_silhouettes::SVG_SODA_CAN,
        RefObjectKind::Smartphone => svg_silhouettes::SVG_SMARTPHONE,
        RefObjectKind::SodaBottle500 => svg_silhouettes::SVG_SODA_BOTTLE,
        RefObjectKind::HouseCat => svg_silhouettes::SVG_HOUSE_CAT,
        RefObjectKind::Ruler1Ft => svg_silhouettes::SVG_RULER,
        RefObjectKind::SodaBottle2L => svg_silhouettes::SVG_SODA_BOTTLE_2L,
        RefObjectKind::BaseballBat => svg_silhouettes::SVG_BASEBALL_BAT,
        RefObjectKind::CarSedan => svg_silhouettes::SVG_CAR_SEDAN,
        RefObjectKind::AvgFemale => svg_silhouettes::SVG_HUMAN_FEMALE,
        RefObjectKind::AvgMale => svg_silhouettes::SVG_HUMAN_MALE,
        RefObjectKind::Doorway => svg_silhouettes::SVG_DOORWAY,
        RefObjectKind::SchoolBus => svg_silhouettes::SVG_SCHOOL_BUS,
        RefObjectKind::Elephant => svg_silhouettes::SVG_ELEPHANT,
        RefObjectKind::Giraffe => svg_silhouettes::SVG_GIRAFFE,
        RefObjectKind::TwoStoryHouse => svg_silhouettes::SVG_TWO_STORY_HOUSE,
        RefObjectKind::StatueOfLiberty => svg_silhouettes::SVG_STATUE_OF_LIBERTY,
        RefObjectKind::BigBen => svg_silhouettes::SVG_BIG_BEN,
        RefObjectKind::GreatPyramid => svg_silhouettes::SVG_GREAT_PYRAMID,
        RefObjectKind::EiffelTower => svg_silhouettes::SVG_EIFFEL_TOWER,
        RefObjectKind::EmpireState => svg_silhouettes::SVG_EMPIRE_STATE,
        RefObjectKind::BurjKhalifa => svg_silhouettes::SVG_BURJ_KHALIFA,
    }
}

/// Infer the most appropriate silhouette shape for a character's profile measurement
/// based on the Info field name (e.g. Height, Penis Length, Bust) and character gender.
pub fn infer_profile_shape(
    field_label: Option<&str>,
    gender: fchat_protocol::Gender,
    cm: f64,
) -> Option<TargetShape> {
    let human_shape = match gender {
        fchat_protocol::Gender::Female
        | fchat_protocol::Gender::Shemale
        | fchat_protocol::Gender::Herm => TargetShape::Female,
        _ => TargetShape::Male,
    };

    if let Some(lbl) = field_label {
        let low = lbl.to_ascii_lowercase();
        if low.contains("penis")
            || low.contains("cock")
            || low.contains("dick")
            || low.contains("shaft")
            || low.contains("member")
            || low.contains("phallus")
        {
            return Some(TargetShape::Phallic);
        }
        if low.contains("tail")
            || low.contains("horn")
            || low.contains("tongue")
            || low.contains("girth")
            || low.contains("clit")
            || (low.contains("length") && !low.contains("height"))
        {
            return Some(TargetShape::Cylinder);
        }
        if low.contains("breast")
            || low.contains("bust")
            || low.contains("boob")
            || low.contains("ball")
            || low.contains("testicle")
            || low.contains("butt")
            || low.contains("hip")
        {
            return Some(TargetShape::Sphere);
        }
        if low.contains("height") || low.contains("stature") || low.contains("tall") {
            return Some(human_shape);
        }
    }

    if cm >= 42.0 {
        Some(human_shape)
    } else {
        Some(TargetShape::Cylinder)
    }
}

pub fn show_visualize_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    session: Option<&fchat_core::ChatSession>,
    general: &mut GeneralSettings,
    images: &mut crate::media::ImageCache,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let own_character = session.map(|s| s.own_character.as_str());
    let now_secs = ctx.input(|i| i.time);
    let mut open = true;
    let mut open_preset_settings = false;
    let vis = &mut modals.visualize;

    // Kick off or poll remote image fetch when opened from a Visualiser URL tag
    if let Some(url) = vis.remote_image_url.clone() {
        if matches!(vis.remote_image_state, RemoteImageState::None) && vis.remote_image_rx.is_none()
        {
            vis.remote_image_state = RemoteImageState::Loading;
            vis.remote_image_rx = Some(spawn_remote_preset_fetch(url, ctx.clone()));
        }
        if let Some(rx) = &vis.remote_image_rx {
            match rx.try_recv() {
                Ok(Ok(dl)) => {
                    let aspect =
                        (dl.image.size[0].max(1) as f32) / (dl.image.size[1].max(1) as f32);
                    let outline =
                        crate::visualiser::outline::OutlineProfile::from_color_image(&dl.image);
                    let tex = ctx.load_texture(
                        format!("vis_remote_{}", vis.remote_image_url.as_deref().unwrap_or("")),
                        dl.image,
                        TextureOptions::LINEAR,
                    );
                    crate::visualiser::outline::record_outline_profile(ctx, tex.id(), outline);
                    vis.remote_image_state = RemoteImageState::Ready {
                        texture: tex,
                        aspect,
                    };
                    vis.remote_image_rx = None;
                }
                Ok(Err(e)) => {
                    vis.remote_image_state = RemoteImageState::Error(e);
                    vis.remote_image_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    vis.remote_image_state =
                        RemoteImageState::Error("Image download cancelled.".into());
                    vis.remote_image_rx = None;
                }
            }
        }
    }

    // Kick off or poll remote image fetches for any custom inputs with an image URL
    for (idx, inp) in vis.custom_inputs.iter_mut().enumerate() {
        if let Some(url) = inp.image_url.clone() {
            if matches!(inp.remote_state, RemoteImageState::None) && inp.remote_rx.is_none() {
                inp.remote_state = RemoteImageState::Loading;
                inp.remote_rx = Some(spawn_remote_preset_fetch(url, ctx.clone()));
            }
            if let Some(rx) = &inp.remote_rx {
                match rx.try_recv() {
                    Ok(Ok(dl)) => {
                        let aspect =
                            (dl.image.size[0].max(1) as f32) / (dl.image.size[1].max(1) as f32);
                        let outline =
                            crate::visualiser::outline::OutlineProfile::from_color_image(&dl.image);
                        let tex = ctx.load_texture(
                            format!("vis_input_remote_{idx}_{}", inp.image_url.as_deref().unwrap_or("")),
                            dl.image,
                            TextureOptions::LINEAR,
                        );
                        crate::visualiser::outline::record_outline_profile(ctx, tex.id(), outline);
                        inp.remote_state = RemoteImageState::Ready {
                            texture: tex,
                            aspect,
                        };
                        inp.remote_rx = None;
                    }
                    Ok(Err(e)) => {
                        inp.remote_state = RemoteImageState::Error(e);
                        inp.remote_rx = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(std::time::Duration::from_millis(80));
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        inp.remote_state =
                            RemoteImageState::Error("Image download cancelled.".into());
                        inp.remote_rx = None;
                    }
                }
            }
        }
    }

    // Poll any in-flight canvas share auto-upload
    if let Some(rx) = &vis.share_upload_rx {
        match rx.try_recv() {
            Ok(Ok(url)) => {
                ctx.copy_text(url.clone());
                vis.share_status =
                    Some(("Uploaded & copied link to clipboard!".into(), false, now_secs + 4.5));
                vis.share_upload_rx = None;
            }
            Ok(Err(err)) => {
                vis.share_status = Some((format!("Upload failed: {err}"), true, now_secs + 6.0));
                vis.share_upload_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                vis.share_status = Some(("Upload cancelled.".into(), true, now_secs + 4.0));
                vis.share_upload_rx = None;
            }
        }
    }

    // Trigger Screenshot on the clean frame AFTER overlays are hidden so zero UI buttons appear in the PNG.
    if vis.share_capture_delay {
        vis.share_capture_delay = false;
        vis.pending_share_capture = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
            egui::UserData::default(),
        ));
    }

    // Handle completed screenshot event for Save Image / Auto-Upload
    if vis.pending_share_capture {
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(full_img) = shot {
            vis.pending_share_capture = false;
            let ppp = ctx.pixels_per_point();
            let cropped = vis
                .last_stage_rect
                .and_then(|r| crop_color_image(&full_img, r, ppp));
            match cropped {
                Some(img) => {
                    let _ = copy_color_image_to_clipboard(&img);
                    match crate::visualiser::share::encode_color_image_png(&img) {
                        Ok(png_bytes) => {
                            let uniq_id = Uuid::new_v4().simple().to_string();
                            let filename = format!("feather-comparison-{}.png", &uniq_id[..8]);
                            if crate::uploader::is_uploader_configured(&general.image_uploader) {
                                let rx = crate::uploader::spawn_one_shot_upload(
                                    png_bytes,
                                    filename,
                                    general.image_uploader.clone(),
                                    ctx.clone(),
                                );
                                vis.share_upload_rx = Some(rx);
                                vis.share_status =
                                    Some(("Uploading image...".into(), false, now_secs + 60.0));
                            } else {
                                std::thread::spawn(move || {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_title("Save Visualiser Image")
                                        .set_file_name(&filename)
                                        .add_filter("PNG Image", &["png"])
                                        .save_file()
                                    {
                                        let _ = std::fs::write(path, png_bytes);
                                    }
                                });
                                vis.share_status = Some((
                                    "Copied image & opened Save dialog!".into(),
                                    false,
                                    now_secs + 4.0,
                                ));
                            }
                        }
                        Err(e) => {
                            vis.share_status = Some((e, true, now_secs + 5.0));
                        }
                    }
                }
                None => {
                    vis.share_status =
                        Some(("Could not crop visualiser stage.".into(), true, now_secs + 4.0));
                }
            }
        }
    }

    if let Some((_, _, exp)) = vis.share_status {
        if now_secs >= exp {
            vis.share_status = None;
        }
    }

    // Clear stale custom target preset if it was deleted in Settings
    if let Some(ref cid) = vis.custom_target_preset_id {
        if !general.custom_visualiser_presets.iter().any(|p| &p.id == cid) {
            vis.custom_target_preset_id = None;
        }
    }

    let (axis_metric, axis_imperial, lead) = match vis.mode {
        VisualizeMode::Length => (
            format_short_metric(vis.target_cm),
            format_short_imperial(vis.target_cm),
            vis.label.clone(),
        ),
        VisualizeMode::Weight => (
            format_short_weight(vis.target_kg),
            format_short_weight_imperial(vis.target_kg),
            format_short_weight(vis.target_kg),
        ),
        VisualizeMode::Volume => (
            format_short_volume_metric(vis.target_volume),
            format_short_volume_imperial(vis.target_volume),
            format_container_summary(vis.target_volume),
        ),
    };
    let display_subject = if vis.mode == VisualizeMode::Volume {
        volume_display_subject(vis)
    } else {
        vis.subject.clone()
    };
    let title = if let Some(subj) = &display_subject {
        format!("Visualise: {subj} — {lead}  ({} • {})", axis_metric, axis_imperial)
    } else {
        format!("Visualise: {lead}  ({} • {})", axis_metric, axis_imperial)
    };

    // Match the Profile modal's 92% viewport dimensions so silhouettes & pictures have generous room
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() * 0.92).min(screen.width() - 32.0).max(320.0);
    let modal_h = (screen.height() * 0.92).min(screen.height() - 32.0).max(260.0);

    show_centered_modal(
        ctx,
        "visualize_measurement",
        title,
        [modal_w, modal_h],
        palette,
        &mut open,
        |ui| {
            let total_w = ui.available_width();
            let total_h = ui.available_height();

            // Full-window stage.
            let (stage_rect, stage_resp) =
                ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click());
            vis.last_stage_rect = Some(stage_rect);
            let painter = ui.painter_at(stage_rect);

            if vis.mode == VisualizeMode::Volume {
                let target_title =
                    volume_display_subject(vis).unwrap_or_else(|| "Cumshot".to_string());
                let target_avatar = resolve_character_avatar(
                    ui.ctx(),
                    images,
                    &target_title,
                    vis.profile_compare.as_ref().map(|pc| pc.character_name.as_str()),
                    own_character,
                );
                let mut vol_entries = Vec::with_capacity(1 + vis.volume_inputs.len());
                vol_entries.push(VolumeStageEntry {
                    title: target_title,
                    tier_label: vis.target_volume_tier.clone(),
                    amount: vis.target_volume,
                    is_target: true,
                    avatar: target_avatar,
                });
                for v in &vis.volume_inputs {
                    let mut entry = v.clone();
                    entry.avatar = resolve_character_avatar(
                        ui.ctx(),
                        images,
                        &entry.title,
                        None,
                        own_character,
                    );
                    vol_entries.push(entry);
                }
                let _ = paint_volume_stage(
                    &painter,
                    stage_rect,
                    &vol_entries,
                    None,
                    vis.avatar_only_cards,
                );
            } else {
                // Build the ordered stage items + their stable identities.
                let (stage_items, item_refs) =
                    build_stage_items(ui, vis, general, images, own_character);
                let selected_idx = vis
                    .selected
                    .as_ref()
                    .and_then(|sel| item_refs.iter().position(|r| r == sel));
                let active_layout = if vis.is_penis_mode() {
                    vis.penis_layout
                } else {
                    StageLayoutMode::Vertical
                };
                let hit_rects = paint_comparison_stage(
                    &painter,
                    stage_rect,
                    vis.target_cm,
                    &stage_items,
                    vis.mode,
                    active_layout,
                    selected_idx,
                    vis.avatar_only_cards,
                );

                // Click a figure (or its caption) to select it for editing.
                if stage_resp.clicked() {
                    if let Some(pos) = stage_resp.interact_pointer_pos() {
                        let hit = hit_rects.iter().position(|r| r.contains(pos));
                        vis.selected = hit.map(|i| item_refs[i].clone());
                        if let Some(sel) = &vis.selected {
                            vis.rename_buffer = stage_item_name(sel, vis, general);
                        }
                    }
                }
            }

            // Draw the controls on top of the graph (omitted during canvas capture so saved PNGs have zero UI).
            if !vis.share_capture_delay
                && !vis.pending_share_capture
                && render_stage_overlays(ui, stage_rect, now_secs, vis, general, palette, actions)
            {
                open_preset_settings = true;
            }
        },
    );

    if open_preset_settings {
        vis.release_loaded_media();
        modals.settings_tab = 5;
        modals.active = ActiveModal::Settings;
    } else if !open {
        vis.release_loaded_media();
        clear_visualiser_preset_cache(ctx);
        modals.dismiss();
    }
}

fn resolve_character_avatar(
    ctx: &egui::Context,
    images: &mut crate::media::ImageCache,
    label: &str,
    explicit_char: Option<&str>,
    own_character: Option<&str>,
) -> Option<egui::TextureId> {
    let char_name = if let Some(name) = explicit_char.filter(|s| !s.trim().is_empty()) {
        Some(name)
    } else if label.eq_ignore_ascii_case("you") {
        own_character
    } else if let Some((owner, _)) = label.split_once("'s ") {
        let trimmed = owner.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    } else {
        None
    };
    char_name
        .and_then(|name| images.get_or_load_avatar(ctx, name))
        .map(|(tex, _)| tex.id())
}

fn build_stage_items(
    ui: &egui::Ui,
    vis: &VisualizeState,
    general: &GeneralSettings,
    images: &mut crate::media::ImageCache,
    own_character: Option<&str>,
) -> (Vec<StageItem>, Vec<ItemRef>) {
    let mut stage_items: Vec<StageItem> = Vec::new();
    let mut item_refs: Vec<ItemRef> = Vec::new();
    let weight_mode = vis.mode == VisualizeMode::Weight;

    // 1. Target
    {
        let horizontal_source = vis.penis_side_view && vis.is_penis_mode();
        let remote_tex = if vis.use_remote_image {
            match &vis.remote_image_state {
                RemoteImageState::Ready {
                    texture, aspect, ..
                } => {
                    let eff_aspect = if horizontal_source {
                        (1.0 / (*aspect).max(0.05)).clamp(0.05, 8.0)
                    } else {
                        *aspect
                    };
                    Some((texture.clone(), eff_aspect))
                }
                _ => None,
            }
        } else {
            None
        };
        let (texture, aspect) = if let Some(rt) = remote_tex {
            rt
        } else if let Some(ct) = vis
            .custom_target_preset_id
            .as_ref()
            .and_then(|cid| {
                general
                    .custom_visualiser_presets
                    .iter()
                    .find(|p| &p.id == cid)
            })
            .and_then(|p| match get_or_load_preset(ui.ctx(), p) {
                PresetTexLookup::Ready(tex, aspect) => {
                    let eff_aspect = if horizontal_source {
                        (1.0 / aspect.max(0.05)).clamp(0.05, 8.0)
                    } else {
                        aspect
                    };
                    Some((tex, eff_aspect))
                }
                _ => None,
            })
        {
            ct
        } else {
            let def = target_shape_svg(vis.target_shape, vis.penis_side_view);
            let nat_aspect = if horizontal_source {
                (def.vb_h / def.vb_w.max(1.0)).clamp(0.05, 8.0)
            } else {
                def.aspect()
            };
            let base_aspect = vis
                .target_width_cm
                .map(|w| (w / vis.target_cm.max(0.5)).clamp(0.08, 4.0) as f32)
                .unwrap_or(nat_aspect);
            (get_or_rasterize_silhouette(ui.ctx(), def), base_aspect)
        };

        let title = vis
            .subject
            .clone()
            .unwrap_or_else(|| vis.label.clone());
        let subtitle = if let Some(w_cm) = vis.target_width_cm {
            format!(
                "{} × {} dia\n{} × {} dia",
                format_short_metric(vis.target_cm),
                format_short_metric(w_cm),
                format_short_imperial(vis.target_cm),
                format_short_imperial(w_cm),
            )
        } else {
            format!(
                "{}\n{}",
                format_short_metric(vis.target_cm),
                format_short_imperial(vis.target_cm)
            )
        };
        let top_cap = if weight_mode {
            Some(format_short_weight(vis.target_kg))
        } else {
            Some(
                vis.subject
                    .clone()
                    .unwrap_or_else(|| vis.label.clone()),
            )
        };
        let target_avatar = resolve_character_avatar(
            ui.ctx(),
            images,
            &title,
            vis.profile_compare
                .as_ref()
                .map(|pc| pc.character_name.as_str()),
            own_character,
        );
        stage_items.push(StageItem {
            title,
            subtitle,
            top_cap,
            height_cm: vis.target_cm,
            texture,
            aspect,
            is_target: true,
            horizontal_source,
            avatar: target_avatar,
        });
        item_refs.push(ItemRef::Target);
    }

    // 1b. Custom inputs
    for (idx, inp) in vis.custom_inputs.iter().enumerate() {
        let horizontal_source = vis.penis_side_view && inp.shape == TargetShape::Phallic;
        let (texture, aspect) = match &inp.remote_state {
            RemoteImageState::Ready {
                texture, aspect, ..
            } => {
                let eff_aspect = if horizontal_source {
                    (1.0 / (*aspect).max(0.05)).clamp(0.05, 8.0)
                } else {
                    *aspect
                };
                (texture.clone(), eff_aspect)
            }
            _ => inp
                .custom_preset_id
                .as_ref()
                .and_then(|cid| {
                    general
                        .custom_visualiser_presets
                        .iter()
                        .find(|p| &p.id == cid)
                })
                .and_then(|p| match get_or_load_preset(ui.ctx(), p) {
                    PresetTexLookup::Ready(tex, aspect) => {
                        let eff_aspect = if horizontal_source {
                            (1.0 / aspect.max(0.05)).clamp(0.05, 8.0)
                        } else {
                            aspect
                        };
                        Some((tex, eff_aspect))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    let def = target_shape_svg(inp.shape, vis.penis_side_view);
                    let nat_aspect = if horizontal_source {
                        (def.vb_h / def.vb_w.max(1.0)).clamp(0.05, 8.0)
                    } else {
                        def.aspect()
                    };
                    let base_aspect = inp
                        .width_cm
                        .map(|w| (w / inp.height_cm.max(0.5)).clamp(0.08, 4.0) as f32)
                        .unwrap_or(nat_aspect);
                    (get_or_rasterize_silhouette(ui.ctx(), def), base_aspect)
                }),
        };
        let subtitle = if let Some(w_cm) = inp.width_cm {
            format!(
                "{} × {} dia\n{} × {} dia",
                format_short_metric(inp.height_cm),
                format_short_metric(w_cm),
                format_short_imperial(inp.height_cm),
                format_short_imperial(w_cm),
            )
        } else {
            format!(
                "{}\n{}",
                format_short_metric(inp.height_cm),
                format_short_imperial(inp.height_cm)
            )
        };
        let top_cap = if weight_mode && inp.weight_kg > 0.0 {
            Some(format_short_weight(inp.weight_kg))
        } else {
            Some(inp.label.clone())
        };
        let inp_avatar =
            resolve_character_avatar(ui.ctx(), images, &inp.label, None, own_character);
        stage_items.push(StageItem {
            title: inp.label.clone(),
            subtitle,
            top_cap,
            height_cm: inp.height_cm,
            texture,
            aspect,
            is_target: false,
            horizontal_source,
            avatar: inp_avatar,
        });
        item_refs.push(ItemRef::Input(idx));
    }

    // 2. Custom presets
    for preset in general
        .custom_visualiser_presets
        .iter()
        .filter(|p| vis.selected_custom_refs.contains(&p.id))
    {
        let (texture, aspect) = match get_or_load_preset(ui.ctx(), preset) {
            PresetTexLookup::Ready(tex, aspect) => (tex, aspect),
            _ => {
                let def = svg_silhouettes::SVG_BOX_PILLAR;
                (get_or_rasterize_silhouette(ui.ctx(), def), def.aspect())
            }
        };
        let top_cap = if weight_mode && preset.weight_kg > 0.0 {
            Some(format_short_weight(preset.weight_kg))
        } else {
            None
        };
        stage_items.push(StageItem {
            title: preset.name.clone(),
            subtitle: format!(
                "{} ({})",
                format_short_metric(preset.height_cm),
                format_short_imperial(preset.height_cm)
            ),
            top_cap,
            height_cm: preset.height_cm,
            texture,
            aspect,
            is_target: false,
            horizontal_source: false,
            avatar: None,
        });
        item_refs.push(ItemRef::Preset(preset.id.clone()));
    }

    // 3. Built-in refs
    for spec in REF_OBJECTS
        .iter()
        .filter(|r| vis.selected_refs.contains(&r.kind))
    {
        let def = ref_object_svg(spec.kind);
        let texture = get_or_rasterize_silhouette(ui.ctx(), def);
        let top_cap = if weight_mode {
            Some(format_short_weight(spec.weight_kg))
        } else {
            None
        };
        stage_items.push(StageItem {
            title: spec.name.to_string(),
            subtitle: format!(
                "{} ({})",
                format_short_metric(spec.height_cm),
                format_short_imperial(spec.height_cm)
            ),
            top_cap,
            height_cm: spec.height_cm,
            texture,
            aspect: def.aspect(),
            is_target: false,
            horizontal_source: false,
            avatar: None,
        });
        item_refs.push(ItemRef::Builtin(spec.kind));
    }

    (stage_items, item_refs)
}

fn stage_item_name(sel: &ItemRef, vis: &VisualizeState, general: &GeneralSettings) -> String {
    match sel {
        ItemRef::Target => vis.subject.clone().unwrap_or_else(|| vis.label.clone()),
        ItemRef::Input(idx) => vis
            .custom_inputs
            .get(*idx)
            .map(|i| i.label.clone())
            .unwrap_or_default(),
        ItemRef::Preset(id) => general
            .custom_visualiser_presets
            .iter()
            .find(|p| &p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_default(),
        ItemRef::Builtin(kind) => REF_OBJECTS
            .iter()
            .find(|r| r.kind == *kind)
            .map(|r| r.name.to_string())
            .unwrap_or_default(),
    }
}

fn apply_rename(sel: &ItemRef, vis: &mut VisualizeState) {
    let name = vis.rename_buffer.trim().to_string();
    if name.is_empty() {
        return;
    }
    match sel {
        ItemRef::Target => vis.subject = Some(name),
        ItemRef::Input(idx) => {
            if let Some(inp) = vis.custom_inputs.get_mut(*idx) {
                inp.label = name;
            }
        }
        _ => {}
    }
}

fn render_stage_overlays(
    ui: &mut egui::Ui,
    stage_rect: Rect,
    now_secs: f64,
    vis: &mut VisualizeState,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) -> bool {
    let mut open_preset_settings = false;

    // Top-left: sidebar toggle (square button).
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(stage_rect.min.x + 8.0, stage_rect.min.y + 8.0),
            Vec2::new(28.0, 30.0),
        )),
        |ui| {
            let toggle_lbl = if vis.sidebar_open { "✕" } else { "☰" };
            let toggle = egui::Button::new(
                RichText::new(toggle_lbl)
                    .small()
                    .strong()
                    .color(palette.text_primary),
            )
            .fill(palette.panel_bg)
            .stroke(egui::Stroke::new(1.0_f32, palette.border))
            .corner_radius(6.0)
            .min_size(Vec2::splat(24.0));
            if ui
                .add(toggle)
                .on_hover_text("Toggle controls panel")
                .clicked()
            {
                vis.sidebar_open = !vis.sidebar_open;
            }
        },
    );

    // Top-center: segmented mode bar (Length | Weight | Volume), matching the Friends/Members bar.
    let seg_w = 78.0_f32;
    let tabs_w = (VisualizeMode::ALL.len() as f32) * seg_w + 14.0;
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(stage_rect.center().x - tabs_w * 0.5, stage_rect.min.y + 8.0),
            Vec2::new(tabs_w, 32.0),
        )),
        |ui| {
            egui::Frame::new()
                .fill(palette.sidebar_bg)
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(3))
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for m in VisualizeMode::ALL {
                            let selected = vis.mode == *m;
                            let btn = egui::Button::new(
                                RichText::new(m.label())
                                    .small()
                                    .strong()
                                    .color(if selected {
                                        Color32::WHITE
                                    } else {
                                        palette.text_muted
                                    }),
                            )
                            .fill(if selected {
                                palette.accent
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(4.0)
                            .min_size(Vec2::new(seg_w, 22.0));
                            if ui
                                .add(btn)
                                .on_hover_text(match m {
                                    VisualizeMode::Length => "Compare lengths / heights",
                                    VisualizeMode::Weight => "Compare weights",
                                    VisualizeMode::Volume => "Compare cumshot / liquid volumes",
                                })
                                .clicked()
                                && !selected
                            {
                                if *m == VisualizeMode::Volume {
                                    if vis
                                        .profile_compare
                                        .as_ref()
                                        .is_some_and(|pc| pc.target_volume.is_some())
                                    {
                                        vis.apply_profile_compare_mode(
                                            crate::profile::measurements::ProfileCompareMode::Volume,
                                        );
                                    } else {
                                        vis.mode = VisualizeMode::Volume;
                                    }
                                } else if *m == VisualizeMode::Length
                                    && vis.profile_compare.as_ref().is_some_and(|pc| {
                                        pc.active_mode
                                            == crate::profile::measurements::ProfileCompareMode::Volume
                                    })
                                {
                                    let next = vis.profile_compare.as_ref().and_then(|pc| {
                                        if pc.target_height.is_some() {
                                            Some(
                                                crate::profile::measurements::ProfileCompareMode::Height,
                                            )
                                        } else if pc.target_penis.is_some() {
                                            Some(
                                                crate::profile::measurements::ProfileCompareMode::Penis,
                                            )
                                        } else {
                                            None
                                        }
                                    });
                                    if let Some(pm) = next {
                                        vis.apply_profile_compare_mode(pm);
                                    } else {
                                        vis.mode = VisualizeMode::Length;
                                    }
                                } else {
                                    vis.mode = *m;
                                }
                            }
                        }
                    });
                });
        },
    );

    // Top-right: save-as-preset (when a linked image is present) & loading/error feedback.
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(stage_rect.max.x - 360.0, stage_rect.min.y + 8.0),
            Vec2::new(352.0, 30.0),
        )),
        |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if vis.remote_image_url.is_some() {
                    match &vis.remote_image_state {
                        RemoteImageState::Loading => {
                            ui.spinner();
                            ui.label(
                                RichText::new("Loading linked image...")
                                    .small()
                                    .color(palette.text_muted),
                            );
                        }
                        RemoteImageState::Error(err) => {
                            ui.label(
                                RichText::new(format!("Image error: {err}"))
                                    .small()
                                    .color(Color32::from_rgb(235, 95, 95)),
                            );
                        }
                        RemoteImageState::Ready { .. } => {
                            if let Some((ref msg, is_err)) = vis.save_preset_status {
                                let col = if is_err {
                                    Color32::from_rgb(235, 95, 95)
                                } else {
                                    Color32::from_rgb(90, 210, 130)
                                };
                                ui.label(RichText::new(msg).small().color(col));
                            } else if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Save this preset")
                                            .small()
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(46, 152, 92)),
                                )
                                .on_hover_text(
                                    "Save this image as a reusable custom Visualiser preset",
                                )
                                .clicked()
                            {
                                vis.save_preset_modal_open = true;
                            }
                        }
                        RemoteImageState::None => {}
                    }
                }
            });
        },
    );

    // Left sidebar overlay (when toggled open).
    if vis.sidebar_open {
        let sidebar_rect = Rect::from_min_max(
            Pos2::new(stage_rect.min.x + 8.0, stage_rect.min.y + 46.0),
            Pos2::new(stage_rect.min.x + 276.0, stage_rect.max.y - 8.0),
        );
        ui.allocate_new_ui(
            egui::UiBuilder::new().max_rect(sidebar_rect),
            |ui| {
                if crate::visualiser::sidebar::render_visualiser_sidebar(
                    ui, now_secs, vis, general, palette, actions,
                ) {
                    open_preset_settings = true;
                }
            },
        );
    }

    // Bottom-right: round Share button (hidden during screenshot capture so saved images stay clean).
    if !vis.pending_share_capture {
        let fab_size = 42.0_f32;
        let fab_center = Pos2::new(
            stage_rect.max.x - 16.0 - fab_size * 0.5,
            stage_rect.max.y - 16.0 - fab_size * 0.5,
        );
        let fab_rect = Rect::from_center_size(fab_center, Vec2::splat(fab_size));

        // Status toast directly to the left of the Share FAB
        if let Some((ref msg, is_err, _)) = vis.share_status {
            let toast_col = if is_err {
                Color32::from_rgb(235, 95, 95)
            } else {
                Color32::from_rgb(46, 170, 102)
            };
            let toast_rect = Rect::from_min_max(
                Pos2::new(fab_rect.min.x - 280.0, fab_rect.min.y + 8.0),
                Pos2::new(fab_rect.min.x - 10.0, fab_rect.max.y - 8.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(toast_rect), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(24, 28, 36, 224))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).small().strong().color(toast_col));
                        });
                });
            });
        }

        // Round Share FAB with crisp vector share icon (3 connected nodes)
        let fab_resp = ui.allocate_rect(fab_rect, Sense::click());
        let fab_fill = if fab_resp.hovered() || vis.share_menu_open {
            palette.accent_hover
        } else {
            palette.accent
        };
        let p = ui.painter();
        p.circle_filled(
            fab_center + Vec2::new(0.0, 2.0),
            fab_size * 0.5,
            Color32::from_black_alpha(55),
        );
        p.circle_filled(fab_center, fab_size * 0.5, fab_fill);
        if vis.share_upload_rx.is_some() {
            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(fab_rect.shrink(10.0)),
                |ui| {
                    ui.spinner();
                },
            );
        } else {
            let n_left = fab_center + Vec2::new(-6.0, 0.0);
            let n_top = fab_center + Vec2::new(5.5, -6.5);
            let n_bot = fab_center + Vec2::new(5.5, 6.5);
            let stroke = egui::Stroke::new(2.0_f32, Color32::WHITE);
            p.line_segment([n_left, n_top], stroke);
            p.line_segment([n_left, n_bot], stroke);
            for pt in [n_left, n_top, n_bot] {
                p.circle_filled(pt, 3.0, Color32::WHITE);
            }
        }
        if fab_resp.on_hover_text("Share comparison").clicked() {
            vis.share_menu_open = !vis.share_menu_open;
        }

        // Floating 2-option Share menu directly above the FAB
        if vis.share_menu_open {
            let menu_w = 232.0_f32;
            let menu_h = 104.0_f32;
            let menu_rect = Rect::from_min_size(
                Pos2::new(fab_rect.max.x - menu_w, fab_rect.min.y - menu_h - 8.0),
                Vec2::new(menu_w, menu_h),
            );
            let has_uploader = crate::uploader::is_uploader_configured(&general.image_uploader);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(menu_rect), |ui| {
                egui::Frame::new()
                    .fill(palette.panel_bg)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::same(8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(90),
                    })
                    .show(ui, |ui| {
                        ui.set_width(menu_w - 16.0);
                        let img_sub = if has_uploader {
                            format!(
                                "Upload via {} & copy link",
                                crate::uploader::ImageUploadManager::active_provider_label(
                                    &general.image_uploader
                                )
                            )
                        } else {
                            "Save PNG & copy to clipboard".to_string()
                        };
                        let opt1 = egui::Button::new(
                            RichText::new(format!("🖼 Save Image\n{img_sub}"))
                                .small()
                                .color(palette.text_primary),
                        )
                        .fill(palette.sidebar_bg)
                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                        .corner_radius(6.0)
                        .min_size(Vec2::new(ui.available_width(), 38.0));
                        if ui.add(opt1).clicked() {
                            vis.share_menu_open = false;
                            vis.sidebar_open = false;
                            vis.selected = None;
                            vis.share_capture_delay = true;
                            ui.ctx().request_repaint();
                        }
                        ui.add_space(6.0);
                        let opt2 = egui::Button::new(
                            RichText::new("📋 BBCode\nShows as 'See comparison' in Feather")
                                .small()
                                .color(palette.text_primary),
                        )
                        .fill(palette.sidebar_bg)
                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                        .corner_radius(6.0)
                        .min_size(Vec2::new(ui.available_width(), 38.0));
                        if ui.add(opt2).clicked() {
                            let bb = crate::visualiser::share::encode_visualiser_bbcode(vis);
                            ui.ctx().copy_text(bb);
                            vis.share_menu_open = false;
                            vis.share_status = Some((
                                "Copied comparison BBCode!".into(),
                                false,
                                now_secs + 4.0,
                            ));
                        }
                    });
            });
        }
    }

    // Floating editor for the selected figure.
    if vis.selected.is_some() {
        let editor_rect = Rect::from_min_max(
            Pos2::new(stage_rect.min.x + 12.0, stage_rect.max.y - 84.0),
            Pos2::new(stage_rect.max.x - 12.0, stage_rect.max.y - 12.0),
        );
        ui.allocate_new_ui(
            egui::UiBuilder::new().max_rect(editor_rect),
            |ui| render_stage_editor(ui, vis, palette),
        );
    }

    // Save-preset name modal.
    if vis.save_preset_modal_open {
        let ctx = ui.ctx().clone();
        egui::Window::new("Save Preset")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(&ctx, |ui| {
                ui.set_width(280.0);
                ui.label(
                    RichText::new("Choose a name for this preset:")
                        .small()
                        .color(palette.text_muted),
                );
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut vis.save_preset_name)
                        .hint_text("Preset name...")
                        .desired_width(f32::INFINITY),
                );
                resp.request_focus();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let can_save = !vis.save_preset_name.trim().is_empty();
                    let save_btn =
                        egui::Button::new(RichText::new("Save").strong().color(Color32::WHITE))
                            .fill(palette.accent);
                    if ui.add_enabled(can_save, save_btn).clicked() {
                        let name = vis.save_preset_name.trim().to_string();
                        let id = Uuid::new_v4().to_string();
                        let ready = match &vis.remote_image_state {
                            RemoteImageState::Ready {
                                texture, aspect, ..
                            } => Some((texture.clone(), *aspect)),
                            _ => None,
                        };
                        if let Some((tex, asp)) = ready {
                            seed_preset_texture(&ctx, &id, tex, asp);
                        }
                        general.custom_visualiser_presets.push(CustomVisualiserPreset {
                            id,
                            name: name.clone(),
                            height_cm: vis.target_cm,
                            weight_kg: 0.0,
                            image_path: PathBuf::new(),
                            source_url: vis.remote_image_url.clone(),
                        });
                        actions.push(ModalAction::SaveGeneralSettings);
                        vis.save_preset_status =
                            Some((format!("Saved \"{name}\" as preset!"), false));
                        vis.save_preset_modal_open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        vis.save_preset_modal_open = false;
                    }
                });
            });
    }

    open_preset_settings
}

fn render_stage_editor(ui: &mut egui::Ui, vis: &mut VisualizeState, palette: &ThemePalette) {
    let Some(sel) = vis.selected.clone() else {
        return;
    };
    let is_target = matches!(sel, ItemRef::Target);

    egui::Frame::new()
        .fill(palette.panel_bg)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut vis.rename_buffer).desired_width(160.0));
                apply_rename(&sel, vis);

                match &sel {
                    ItemRef::Target => {
                        ui.label(RichText::new("H").small().color(palette.text_muted));
                        ui.add(
                            egui::DragValue::new(&mut vis.target_cm)
                                .speed(1.0)
                                .range(0.5..=1_000_000.0)
                                .max_decimals(1),
                        );
                        ui.label(RichText::new("kg").small().color(palette.text_muted));
                        ui.add(
                            egui::DragValue::new(&mut vis.target_kg)
                                .speed(1.0)
                                .range(0.01..=1.0e12)
                                .max_decimals(1),
                        );
                    }
                    ItemRef::Input(idx) => {
                        {
                            if let Some(inp) = vis.custom_inputs.get_mut(*idx) {
                                ui.label(RichText::new("H").small().color(palette.text_muted));
                                ui.add(
                                    egui::DragValue::new(&mut inp.height_cm)
                                        .speed(1.0)
                                        .range(0.5..=1_000_000.0)
                                        .max_decimals(1),
                                );
                                ui.label(RichText::new("kg").small().color(palette.text_muted));
                                ui.add(
                                    egui::DragValue::new(&mut inp.weight_kg)
                                        .speed(1.0)
                                        .range(0.01..=1.0e12)
                                        .max_decimals(1),
                                );
                            }
                        }
                        if vis.custom_inputs.len() > 1 {
                            if ui
                                .add_enabled(*idx > 0, egui::Button::new("←").small())
                                .on_hover_text("Move left among your added inputs")
                                .clicked()
                            {
                                vis.custom_inputs.swap(*idx, *idx - 1);
                                vis.selected = Some(ItemRef::Input(*idx - 1));
                            }
                            if ui
                                .add_enabled(
                                    *idx + 1 < vis.custom_inputs.len(),
                                    egui::Button::new("→").small(),
                                )
                                .on_hover_text("Move right among your added inputs")
                                .clicked()
                            {
                                vis.custom_inputs.swap(*idx, *idx + 1);
                                vis.selected = Some(ItemRef::Input(*idx + 1));
                            }
                        }
                    }
                    _ => {}
                }

                if !is_target && ui.small_button("Remove").clicked() {
                    match &sel {
                        ItemRef::Input(idx) => {
                            vis.custom_inputs.remove(*idx);
                        }
                        ItemRef::Preset(id) => {
                            vis.selected_custom_refs.remove(id);
                        }
                        ItemRef::Builtin(k) => {
                            vis.selected_refs.remove(k);
                        }
                        _ => {}
                    }
                    vis.selected = None;
                }

                if ui.small_button("Done").clicked() {
                    vis.selected = None;
                }
            });
        });
}
