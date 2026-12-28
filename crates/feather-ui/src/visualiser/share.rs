//! Shareable Visualiser comparison snapshots (`[i=fvis1://<base64url>]<summary>[/i]`)
//! and PNG image encoding for Save / Auto-Upload sharing.

use super::{
    comparison::Comparison,
    encoding::{b64url_decode, b64url_encode},
    model::FootPose,
    saved_chars::CharacterViewKind,
    views::{MAX_KG, MIN_KG},
    volume_display_subject, ItemRef,
};
use fchat_storage::GeneralSettings;

use super::sidebar::CustomStageInput;
use super::stage::{
    format_short_imperial, format_short_metric, format_short_weight, StageLayoutMode, VisualizeMode,
};
use super::ui_options::StageBackground;
use super::volume::{format_container_summary, VolumeAmount, VolumeStageEntry};
use super::{RefObjectKind, RemoteImageState, TargetShape, VisualizeState};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

fn is_zero_weight(kg: &f64) -> bool {
    *kg == 0.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualiserSnapshot {
    /// Mode: 0 = Length, 1 = Weight, 2 = Volume
    pub m: u8,
    /// Penis layout: 0 = Vertical, 1 = Opposite, 2 = LeftToRight
    #[serde(default)]
    pub l: u8,
    /// Penis/Foot side view toggle
    #[serde(default)]
    pub sv: bool,
    /// Foot resting flat on the ground (`Side down` pose)
    #[serde(default, skip_serializing_if = "is_false")]
    pub fd: bool,
    /// Foot viewed from above while standing (`Top view` pose)
    #[serde(default, skip_serializing_if = "is_false")]
    pub ft: bool,
    /// Profile-pic-only card mode
    #[serde(default)]
    pub ao: bool,
    /// Stage background: 0 = White, 1 = Black, 2 = Transparent
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub bg: u8,
    /// Hide floating cards
    #[serde(default, skip_serializing_if = "is_false")]
    pub nc: bool,
    /// Hide scale grid lines
    #[serde(default, skip_serializing_if = "is_false")]
    pub ng: bool,
    /// Hide scale ruler & labels
    #[serde(default, skip_serializing_if = "is_false")]
    pub nr: bool,
    /// Hide ground / origin baseline
    #[serde(default, skip_serializing_if = "is_false")]
    pub nb: bool,
    /// Hide dashed target top line
    #[serde(default, skip_serializing_if = "is_false")]
    pub nt: bool,
    pub lbl: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    pub cm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero_weight")]
    pub kg: f64,
    /// TargetShape index
    pub sh: u8,
    /// Nine RGB bytes for the three visible model regions, packed for chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surl: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vt: String,
    /// Volume amount: None = Zero, Some(l) with l < 0 = Infinite, Some(l) >= 0 = Liters(l)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub va: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inps: Vec<SnapInput>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vins: Vec<SnapVolInput>,
    /// Stage camera zoom multiplier (`1.0..=16.0`), omitted at default `1.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f32>,
    /// Normalized stage camera pan `[x, y]` in `[-1.0, 1.0]`, omitted when centered or unzoomed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapInput {
    // Older clients stored only the global side flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<bool>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fd: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ft: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub character: bool,
    pub lbl: String,
    pub cm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero_weight")]
    pub kg: f64,
    pub sh: u8,
    /// Nine RGB bytes for the three visible model regions, packed for chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surl: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapVolInput {
    #[serde(default, skip_serializing_if = "is_false")]
    pub character: bool,
    pub t: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tier: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub va: Option<f64>,
}

fn shape_to_u8(s: TargetShape) -> u8 {
    match s {
        TargetShape::Male => 0,
        TargetShape::Female => 1,
        TargetShape::Cylinder => 2,
        TargetShape::Phallic => 3,
        TargetShape::BoxPillar => 4,
        TargetShape::Sphere => 5,
        TargetShape::Foot => 6,
    }
}

pub(crate) fn u8_to_shape(v: u8) -> TargetShape {
    match v {
        1 => TargetShape::Female,
        2 => TargetShape::Cylinder,
        3 => TargetShape::Phallic,
        4 => TargetShape::BoxPillar,
        5 => TargetShape::Sphere,
        6 => TargetShape::Foot,
        _ => TargetShape::Male,
    }
}

fn ref_to_u8(r: RefObjectKind) -> u8 {
    super::REF_OBJECTS
        .iter()
        .find(|spec| spec.kind == r)
        .map(|spec| spec.id)
        .unwrap_or(0)
}

pub(crate) fn u8_to_ref(v: u8) -> Option<RefObjectKind> {
    super::REF_OBJECTS
        .iter()
        .find(|spec| spec.id == v)
        .map(|spec| spec.kind)
}

fn vol_to_opt(v: VolumeAmount) -> Option<f64> {
    match v {
        VolumeAmount::Zero => None,
        VolumeAmount::Liters(l) => Some(l.max(0.0)),
        VolumeAmount::Infinite => Some(-1.0),
    }
}

pub(crate) fn opt_to_vol(v: Option<f64>) -> VolumeAmount {
    match v {
        None => VolumeAmount::Zero,
        Some(l) if l < 0.0 => VolumeAmount::Infinite,
        Some(l) => VolumeAmount::from_liters(l),
    }
}

/// Share only the visible axis and active image for each figure.
pub fn snapshot_from_state(vis: &VisualizeState, general: &GeneralSettings) -> VisualiserSnapshot {
    let scene = Comparison::for_dialog(vis, general);
    let volume = scene.volumes.first();
    let target = scene.figures.first();
    let side = target.is_some_and(|f| f.side || f.foot_pose == FootPose::SideDown);
    let fd =
        target.is_some_and(|f| f.shape == TargetShape::Foot && f.foot_pose == FootPose::SideDown);
    let ft = target.is_some_and(|f| f.shape == TargetShape::Foot && f.foot_pose == FootPose::Top);
    let mut refs = Vec::new();
    let mut inps = Vec::new();
    for f in scene.figures.iter().skip(1) {
        if let ItemRef::Builtin(kind) = f.id {
            refs.push(ref_to_u8(kind));
            continue;
        }
        let inp_side = f.side || f.foot_pose == FootPose::SideDown;
        let inp_fd = f.shape == TargetShape::Foot && f.foot_pose == FootPose::SideDown;
        let inp_ft = f.shape == TargetShape::Foot && f.foot_pose == FootPose::Top;
        inps.push(SnapInput {
            lbl: f.title.clone(),
            cm: f.cm,
            w: f.width,
            kg: if vis.mode == VisualizeMode::Weight {
                f.kg
            } else {
                0.0
            },
            sh: shape_to_u8(f.shape),
            rgb: f.model_tones.map(|t| b64url_encode(t.as_flattened())),
            url: f.url.clone().filter(|_| !f.side),
            surl: f.url.clone().filter(|_| f.side),
            side: ((f.shape == TargetShape::Phallic || f.shape == TargetShape::Foot)
                && inp_side != side)
                .then_some(inp_side),
            fd: inp_fd,
            ft: inp_ft,
            character: f.character,
        });
    }
    let (z, p) = super::zoom::encode_camera_snapshot(vis.stage_zoom, vis.stage_pan);
    VisualiserSnapshot {
        m: match vis.mode {
            VisualizeMode::Length => 0,
            VisualizeMode::Weight => 1,
            VisualizeMode::Volume => 2,
        },
        l: match vis.penis_layout {
            StageLayoutMode::Vertical => 0,
            StageLayoutMode::OppositeSides => 1,
            StageLayoutMode::LeftToRight => 2,
        },
        sv: side,
        fd,
        ft,
        ao: vis.ui_options.avatar_only_cards,
        bg: vis.ui_options.background.to_u8(),
        nc: !vis.ui_options.show_cards,
        ng: !vis.ui_options.show_grid_lines,
        nr: !vis.ui_options.show_ruler,
        nb: !vis.ui_options.show_ground_line,
        nt: !vis.ui_options.show_target_line,
        lbl: volume
            .map(|v| format_container_summary(v.amount))
            .unwrap_or_else(|| vis.label.clone()),
        sub: if volume.is_some() {
            volume_display_subject(vis)
        } else {
            vis.subject.clone()
        },
        cm: target.map_or(0.0, |f| f.cm),
        w: target.and_then(|f| f.width),
        kg: target
            .filter(|_| vis.mode == VisualizeMode::Weight)
            .map_or(0.0, |f| f.kg),
        sh: target.map_or(0, |f| shape_to_u8(f.shape)),
        rgb: target
            .and_then(|f| f.model_tones)
            .map(|t| b64url_encode(t.as_flattened())),
        url: target.filter(|f| !f.side).and_then(|f| f.url.clone()),
        surl: target.filter(|f| f.side).and_then(|f| f.url.clone()),
        vt: volume.map(|v| v.tier_label.clone()).unwrap_or_default(),
        va: volume.and_then(|v| vol_to_opt(v.amount)),
        refs,
        inps,
        vins: scene
            .volumes
            .iter()
            .skip(1)
            .map(|v| SnapVolInput {
                t: v.title.clone(),
                tier: v.tier_label.clone(),
                va: vol_to_opt(v.amount),
                character: v.character,
            })
            .collect(),
        z,
        p,
    }
}

/// Encode the live `VisualizeState` into a shareable BBCode tag that renders as plain italic
/// summary text on other F-Chat clients and an interactive comparison in Feather.
pub fn encode_visualiser_bbcode(vis: &VisualizeState, general: &GeneralSettings) -> String {
    let snap = snapshot_from_state(vis, general);
    let json = serde_json::to_vec(&snap).unwrap_or_default();
    let b64 = b64url_encode(&json);
    let summary = build_plain_summary(vis);
    format!("[i=fvis1://{b64}]{summary}[/i]")
}

fn build_plain_summary(vis: &VisualizeState) -> String {
    let volume = volume_display_subject(vis);
    let lead = if vis.mode == VisualizeMode::Volume {
        volume.as_deref().unwrap_or("Cumshot")
    } else {
        vis.subject.as_deref().unwrap_or(vis.label.as_str())
    };
    match vis.mode {
        VisualizeMode::Length => {
            if let Some(w) = vis.target_width_cm {
                format!(
                    "Comparison: {lead} ({} × {} dia)",
                    format_short_imperial(vis.target_cm),
                    format_short_imperial(w)
                )
            } else {
                format!(
                    "Comparison: {lead} ({} / {})",
                    format_short_metric(vis.target_cm),
                    format_short_imperial(vis.target_cm)
                )
            }
        }
        VisualizeMode::Weight => {
            format!(
                "Comparison: {lead} ({})",
                format_short_weight(vis.target_kg)
            )
        }
        VisualizeMode::Volume => {
            format!(
                "Comparison: {lead} ({})",
                format_container_summary(vis.target_volume)
            )
        }
    }
}

/// Decode a `fvis1://` base64url payload back into a `VisualiserSnapshot`.
pub fn decode_visualiser_snapshot(payload: &str) -> Option<VisualiserSnapshot> {
    let clean = payload
        .trim()
        .strip_prefix("fvis1://")
        .or_else(|| payload.trim().strip_prefix("FVIS1://"))
        .unwrap_or(payload.trim());
    let bytes = b64url_decode(clean)?;
    serde_json::from_slice(&bytes).ok()
}

/// Restore a `VisualiserSnapshot` onto `vis`, recreating all measurements, layouts, side view,
/// built-in references, and comparison inputs.
pub fn apply_snapshot_to_state(vis: &mut VisualizeState, snap: VisualiserSnapshot) {
    *vis = VisualizeState::default();
    vis.initialized = true;
    vis.mode = match snap.m {
        1 => VisualizeMode::Weight,
        2 => VisualizeMode::Volume,
        _ => VisualizeMode::Length,
    };
    vis.penis_layout = match snap.l {
        1 => StageLayoutMode::OppositeSides,
        2 => StageLayoutMode::LeftToRight,
        _ => StageLayoutMode::Vertical,
    };

    vis.ui_options.avatar_only_cards = snap.ao;
    vis.ui_options.background = StageBackground::from_u8(snap.bg);
    vis.ui_options.snapshot_background_locked = true;
    vis.ui_options.show_cards = !snap.nc;
    vis.ui_options.show_grid_lines = !snap.ng;
    vis.ui_options.show_ruler = !snap.nr;
    vis.ui_options.show_ground_line = !snap.nb;
    vis.ui_options.show_target_line = !snap.nt;
    vis.label = snap.lbl;
    vis.subject = snap.sub;
    if snap.cm > 0.0 {
        vis.target_cm = snap
            .cm
            .clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
        vis.target_base_cm = vis.target_cm;
        vis.target_scale = 1.0;
    }
    vis.target_width_cm = snap.w.filter(|v| v.is_finite() && *v > 0.0);
    if snap.kg > 0.0 {
        vis.target_kg = snap.kg.clamp(MIN_KG, MAX_KG);
    }
    vis.target_shape = u8_to_shape(snap.sh);
    vis.target_shared_tones = snap.rgb.as_deref().and_then(super::encoding::decode_tones);
    vis.target_view =
        CharacterViewKind::for_shape_pose(vis.target_shape, snap.sv, snap.fd, snap.ft);
    vis.front_image_url = snap.url.filter(|u| !u.trim().is_empty());
    vis.side_image_url = snap.surl.filter(|u| !u.trim().is_empty());
    vis.remote_image_url = if vis.target_view.is_horizontal_source() {
        vis.side_image_url.clone()
    } else {
        vis.front_image_url.clone()
    };
    vis.use_remote_image = vis.remote_image_url.is_some();
    if vis.mode == VisualizeMode::Volume || !snap.vt.is_empty() || snap.va.is_some() {
        vis.target_volume_tier = snap.vt;
        vis.target_volume = opt_to_vol(snap.va);
        vis.volume_custom_str = super::volume::format_short_volume_metric(vis.target_volume);
    }
    vis.selected_refs = snap
        .refs
        .into_iter()
        .filter_map(u8_to_ref)
        .collect::<HashSet<_>>();
    vis.custom_inputs = snap
        .inps
        .into_iter()
        .map(|i| {
            let shape = u8_to_shape(i.sh);
            let front = i.url.filter(|u| !u.trim().is_empty());
            let side = i.surl.filter(|u| !u.trim().is_empty());
            let view_kind =
                CharacterViewKind::for_shape_pose(shape, i.side.unwrap_or(snap.sv), i.fd, i.ft);
            let active_url = if view_kind.is_horizontal_source() {
                side.clone()
            } else {
                front.clone()
            };
            let cm =
                i.cm.clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
            CustomStageInput {
                character: i.character,
                label: i.lbl,
                height_cm: cm,
                base_height_cm: cm,
                scale: 1.0,
                width_cm: i.w.filter(|v| v.is_finite() && *v > 0.0),
                weight_kg: if i.kg > 0.0 {
                    i.kg.clamp(MIN_KG, MAX_KG)
                } else {
                    0.0
                },
                shape,
                view_kind,
                character_data: None,
                image_url: active_url,
                front_image_url: front,
                side_image_url: side,
                colors: Default::default(),
                shared_tones: i.rgb.as_deref().and_then(super::encoding::decode_tones),
                force_model: false,
                remote_state: RemoteImageState::None,
            }
        })
        .collect();
    vis.volume_inputs = snap
        .vins
        .into_iter()
        .map(|v| VolumeStageEntry {
            character: v.character,
            title: v.t,
            tier_label: v.tier,
            amount: opt_to_vol(v.va),
            is_target: false,
            avatar: None,
        })
        .collect();
    let (zoom, pan) = super::zoom::decode_camera_snapshot(snap.z, snap.p);
    vis.stage_zoom = zoom;
    vis.stage_pan = pan;
}

/// Encode an `egui::ColorImage` to PNG bytes for saving or auto-uploading.
pub fn encode_color_image_png(img: &egui::ColorImage) -> Result<Vec<u8>, String> {
    let w = img.size[0] as u32;
    let h = img.size[1] as u32;
    if w == 0 || h == 0 {
        return Err("Empty canvas image.".into());
    }
    let mut raw = Vec::with_capacity((w * h * 4) as usize);
    for px in &img.pixels {
        raw.extend_from_slice(&px.to_srgba_unmultiplied());
    }
    let mut out = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut out);
    image::ImageEncoder::write_image(encoder, &raw, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    Ok(out)
}

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
