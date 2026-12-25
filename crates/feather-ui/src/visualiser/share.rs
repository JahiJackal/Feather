//! Shareable Visualiser comparison snapshots (`[i=fvis1://<base64url>]<summary>[/i]`)
//! and PNG image encoding for Save / Auto-Upload sharing.

use super::sidebar::CustomStageInput;
use super::stage::{
    format_short_imperial, format_short_metric, format_short_weight, StageLayoutMode, VisualizeMode,
};
use super::volume::{format_container_summary, VolumeAmount, VolumeStageEntry};
use crate::visualize_modal::{RefObjectKind, RemoteImageState, TargetShape, VisualizeState};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualiserSnapshot {
    /// Mode: 0 = Length, 1 = Weight, 2 = Volume
    pub m: u8,
    /// Penis layout: 0 = Vertical, 1 = Opposite, 2 = LeftToRight
    #[serde(default)]
    pub l: u8,
    /// Penis side view toggle
    #[serde(default)]
    pub sv: bool,
    /// Profile-pic-only card mode
    #[serde(default)]
    pub ao: bool,
    pub lbl: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    pub cm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(default)]
    pub kg: f64,
    /// TargetShape index
    pub sh: u8,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapInput {
    pub lbl: String,
    pub cm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(default)]
    pub kg: f64,
    pub sh: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surl: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapVolInput {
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
    }
}

fn u8_to_shape(v: u8) -> TargetShape {
    match v {
        1 => TargetShape::Female,
        2 => TargetShape::Cylinder,
        3 => TargetShape::Phallic,
        4 => TargetShape::BoxPillar,
        5 => TargetShape::Sphere,
        _ => TargetShape::Male,
    }
}

fn ref_to_u8(r: RefObjectKind) -> u8 {
    match r {
        RefObjectKind::SodaCan => 0,
        RefObjectKind::Smartphone => 1,
        RefObjectKind::SodaBottle500 => 2,
        RefObjectKind::HouseCat => 3,
        RefObjectKind::Ruler1Ft => 4,
        RefObjectKind::SodaBottle2L => 5,
        RefObjectKind::BaseballBat => 6,
        RefObjectKind::CarSedan => 7,
        RefObjectKind::AvgFemale => 8,
        RefObjectKind::AvgMale => 9,
        RefObjectKind::Doorway => 10,
        RefObjectKind::SchoolBus => 11,
        RefObjectKind::Elephant => 12,
        RefObjectKind::Giraffe => 13,
        RefObjectKind::TwoStoryHouse => 14,
        RefObjectKind::StatueOfLiberty => 15,
        RefObjectKind::BigBen => 16,
        RefObjectKind::GreatPyramid => 17,
        RefObjectKind::EiffelTower => 18,
        RefObjectKind::EmpireState => 19,
        RefObjectKind::BurjKhalifa => 20,
    }
}

fn u8_to_ref(v: u8) -> Option<RefObjectKind> {
    Some(match v {
        0 => RefObjectKind::SodaCan,
        1 => RefObjectKind::Smartphone,
        2 => RefObjectKind::SodaBottle500,
        3 => RefObjectKind::HouseCat,
        4 => RefObjectKind::Ruler1Ft,
        5 => RefObjectKind::SodaBottle2L,
        6 => RefObjectKind::BaseballBat,
        7 => RefObjectKind::CarSedan,
        8 => RefObjectKind::AvgFemale,
        9 => RefObjectKind::AvgMale,
        10 => RefObjectKind::Doorway,
        11 => RefObjectKind::SchoolBus,
        12 => RefObjectKind::Elephant,
        13 => RefObjectKind::Giraffe,
        14 => RefObjectKind::TwoStoryHouse,
        15 => RefObjectKind::StatueOfLiberty,
        16 => RefObjectKind::BigBen,
        17 => RefObjectKind::GreatPyramid,
        18 => RefObjectKind::EiffelTower,
        19 => RefObjectKind::EmpireState,
        20 => RefObjectKind::BurjKhalifa,
        _ => return None,
    })
}

fn vol_to_opt(v: VolumeAmount) -> Option<f64> {
    match v {
        VolumeAmount::Zero => None,
        VolumeAmount::Liters(l) => Some(l.max(0.0)),
        VolumeAmount::Infinite => Some(-1.0),
    }
}

fn opt_to_vol(v: Option<f64>) -> VolumeAmount {
    match v {
        None => VolumeAmount::Zero,
        Some(l) if l < 0.0 => VolumeAmount::Infinite,
        Some(l) => VolumeAmount::from_liters(l),
    }
}

/// Build a complete `VisualiserSnapshot` from the live `VisualizeState`.
pub fn snapshot_from_state(vis: &VisualizeState) -> VisualiserSnapshot {
    let mut refs: Vec<u8> = vis.selected_refs.iter().map(|&r| ref_to_u8(r)).collect();
    refs.sort_unstable();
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
        sv: vis.penis_side_view,
        ao: vis.avatar_only_cards,
        lbl: vis.label.clone(),
        sub: vis.subject.clone(),
        cm: vis.target_cm,
        w: vis.target_width_cm,
        kg: vis.target_kg,
        sh: shape_to_u8(vis.target_shape),
        url: vis.front_image_url.clone(),
        surl: vis.side_image_url.clone(),
        vt: vis.target_volume_tier.clone(),
        va: vol_to_opt(vis.target_volume),
        refs,
        inps: vis
            .custom_inputs
            .iter()
            .map(|i| SnapInput {
                lbl: i.label.clone(),
                cm: i.height_cm,
                w: i.width_cm,
                kg: i.weight_kg,
                sh: shape_to_u8(i.shape),
                url: i.front_image_url.clone(),
                surl: i.side_image_url.clone(),
            })
            .collect(),
        vins: vis
            .volume_inputs
            .iter()
            .map(|v| SnapVolInput {
                t: v.title.clone(),
                tier: v.tier_label.clone(),
                va: vol_to_opt(v.amount),
            })
            .collect(),
    }
}

/// Encode the live `VisualizeState` into a shareable BBCode tag that renders as plain italic
/// summary text on other F-Chat clients and as a `"See comparison"` button in Feather.
pub fn encode_visualiser_bbcode(vis: &VisualizeState) -> String {
    let snap = snapshot_from_state(vis);
    let json = serde_json::to_vec(&snap).unwrap_or_default();
    let b64 = b64url_encode(&json);
    let summary = build_plain_summary(vis);
    format!("[i=fvis1://{b64}]{summary}[/i]")
}

fn build_plain_summary(vis: &VisualizeState) -> String {
    let lead = vis.subject.as_deref().unwrap_or(vis.label.as_str());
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
            format!("Comparison: {lead} ({})", format_short_weight(vis.target_kg))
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
    vis.penis_side_view = snap.sv;
    vis.avatar_only_cards = snap.ao;
    vis.label = snap.lbl;
    vis.subject = snap.sub;
    vis.target_cm = snap.cm.max(0.5);
    vis.target_width_cm = snap.w.filter(|v| *v > 0.1);
    vis.target_kg = snap.kg.max(0.1);
    vis.target_shape = u8_to_shape(snap.sh);
    vis.custom_target_preset_id = None;
    vis.front_image_url = snap.url.filter(|u| !u.trim().is_empty());
    vis.side_image_url = snap.surl.filter(|u| !u.trim().is_empty());
    vis.remote_image_url = if vis.penis_side_view {
        vis.side_image_url.clone()
    } else {
        vis.front_image_url.clone()
    };
    vis.use_remote_image = vis.remote_image_url.is_some();
    vis.remote_image_rx = None;
    vis.remote_image_state = RemoteImageState::None;
    vis.target_volume_tier = snap.vt;
    vis.target_volume = opt_to_vol(snap.va);
    vis.selected_refs = snap
        .refs
        .into_iter()
        .filter_map(u8_to_ref)
        .collect::<HashSet<_>>();
    vis.selected_custom_refs.clear();
    vis.custom_inputs = snap
        .inps
        .into_iter()
        .map(|i| {
            let shape = u8_to_shape(i.sh);
            let front = i.url.filter(|u| !u.trim().is_empty());
            let side = i.surl.filter(|u| !u.trim().is_empty());
            let active_url = if vis.penis_side_view && shape == TargetShape::Phallic {
                side.clone()
            } else {
                front.clone()
            };
            CustomStageInput {
                label: i.lbl,
                height_cm: i.cm.max(0.5),
                width_cm: i.w.filter(|v| *v > 0.1),
                weight_kg: i.kg.max(0.0),
                shape,
                custom_preset_id: None,
                image_url: active_url,
                front_image_url: front,
                side_image_url: side,
                remote_rx: None,
                remote_state: RemoteImageState::None,
            }
        })
        .collect();
    vis.volume_inputs = snap
        .vins
        .into_iter()
        .map(|v| VolumeStageEntry {
            title: v.t,
            tier_label: v.tier,
            amount: opt_to_vol(v.va),
            is_target: false,
            avatar: None,
        })
        .collect();
    vis.profile_compare = None;
    vis.sidebar_open = false;
    vis.selected = None;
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

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4 + 2) / 3);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(n & 63) as usize] as char);
        }
    }
    out
}

fn b64url_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'-' | b'+' => Some(62),
        b'_' | b'/' => Some(63),
        _ => None,
    }
}

fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let bytes: Vec<u8> = s.bytes().filter(|&b| b != b'=').collect();
    if bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    for chunk in bytes.chunks(4) {
        let v0 = b64url_val(chunk[0])?;
        let v1 = b64url_val(chunk[1])?;
        out.push(((v0 << 2) | (v1 >> 4)) as u8);
        if chunk.len() > 2 {
            let v2 = b64url_val(chunk[2])?;
            out.push((((v1 & 0x0F) << 4) | (v2 >> 2)) as u8);
            if chunk.len() > 3 {
                let v3 = b64url_val(chunk[3])?;
                out.push((((v2 & 0x03) << 6) | v3) as u8);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visualiser_bbcode_roundtrips_full_state_and_parses_in_bbcode() {
        let mut vis = VisualizeState::default();
        vis.mode = VisualizeMode::Length;
        vis.penis_layout = StageLayoutMode::OppositeSides;
        vis.penis_side_view = true;
        vis.subject = Some("Alex's Penis".into());
        vis.target_cm = 24.0;
        vis.target_width_cm = Some(6.0);
        vis.target_shape = TargetShape::Phallic;
        vis.front_image_url = Some("https://iili.io/front.png".into());
        vis.side_image_url = Some("https://iili.io/side.png".into());
        vis.selected_refs = HashSet::from([RefObjectKind::SodaBottle2L]);

        let bb = encode_visualiser_bbcode(&vis);
        assert!(bb.starts_with("[i=fvis1://"));
        assert!(bb.ends_with("[/i]"));

        // Verify fchat_bbcode parses it as VisualiserCompare
        let nodes = fchat_bbcode::BBCodeParser::chat().parse(&bb);
        assert_eq!(nodes.len(), 1);
        let fchat_bbcode::BBCodeNode::VisualiserCompare { payload, summary } = &nodes[0] else {
            panic!("expected VisualiserCompare node, got {:?}", nodes);
        };
        assert!(summary.contains("Alex's Penis"));

        let snap = decode_visualiser_snapshot(payload).expect("valid snapshot");
        let mut restored = VisualizeState::default();
        apply_snapshot_to_state(&mut restored, snap);
        assert_eq!(restored.penis_layout, StageLayoutMode::OppositeSides);
        assert!(restored.penis_side_view);
        assert_eq!(restored.subject.as_deref(), Some("Alex's Penis"));
        assert!((restored.target_cm - 24.0).abs() < 0.01);
        assert_eq!(restored.remote_image_url.as_deref(), Some("https://iili.io/side.png"));
        assert_eq!(restored.selected_refs, HashSet::from([RefObjectKind::SodaBottle2L]));
    }
}
