//! Profile measurement helpers: bare-number inch fallback for Penis Length / Girth / Diameter,
//! combined Length × Diameter comparison extraction, and clean `<Character>'s <property>` titles.

use crate::unit_convert::find_measurements;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenisFieldKind {
    Length,
    Girth,
    Diameter,
}

#[derive(Debug, Clone)]
pub struct CombinedPenisMeasurement {
    pub length_cm: f64,
    pub length_label: String,
    pub diameter_cm: f64,
    pub girth_or_dia_label: String,
}

/// Returns `true` if `field_label` represents a character's overall height/stature field.
pub fn is_height_field(field_label: &str) -> bool {
    let low = field_label.trim().to_ascii_lowercase();
    low.contains("height") || low.contains("stature")
}

/// Returns `true` if `field_label` represents an F-List Cumshot size / output field.
pub fn is_cumshot_field(field_label: &str) -> bool {
    let low = field_label.trim().to_ascii_lowercase();
    low.contains("cumshot") || low.contains("cum output") || low.contains("cum volume")
}

/// Classifies an F-List profile infotag label as Penis Length, Girth, or Diameter.
pub fn classify_penis_field(field_label: &str) -> Option<PenisFieldKind> {
    let low = field_label.trim().to_ascii_lowercase();
    let is_penis = low.contains("penis")
        || low.contains("cock")
        || low.contains("dick")
        || low.contains("shaft")
        || low.contains("phallus");
    if low.contains("diameter") {
        return Some(PenisFieldKind::Diameter);
    }
    if low.contains("girth") || (is_penis && low.contains("thickness")) {
        return Some(PenisFieldKind::Girth);
    }
    if is_penis && low.contains("length") {
        return Some(PenisFieldKind::Length);
    }
    None
}

/// Extracts a bare positive number from `text` and interprets it as inches,
/// returning `(label, cm)` ONLY when `find_measurements(text)` detects no explicit unit.
pub fn parse_bare_inches_fallback(text: &str) -> Option<(String, f64)> {
    if find_measurements(text).iter().any(|m| m.length_cm.is_some()) {
        return None;
    }

    // Find the first positive decimal number token in `text` (e.g. "9", "7.5", "~8.25", "7-9").
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut seen_dot = false;
            while i < bytes.len() {
                if bytes[i].is_ascii_digit() {
                    i += 1;
                } else if bytes[i] == b'.' && !seen_dot && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num_str = &text[start..i];
            if let Ok(val) = num_str.parse::<f64>() {
                if val > 0.0 && val <= 10_000.0 {
                    return Some((format!("{num_str}\""), val * 2.54));
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Extracts a length in cm from `text` — first preferring any explicit unit measurement,
/// otherwise falling back to a bare number assumed to be inches.
pub fn extract_cm_or_bare_inches(text: &str) -> Option<(String, f64)> {
    if let Some(m) = find_measurements(text)
        .into_iter()
        .find(|m| m.length_cm.is_some_and(|cm| cm > 0.0))
    {
        if let Some(cm) = m.length_cm {
            return Some((m.original, cm));
        }
    }
    parse_bare_inches_fallback(text)
}

/// Scans an Info tab's `(label, value)` pairs for both Penis Length and Penis Girth / Diameter.
/// Converts circumference (Girth) to diameter (`girth / π`) unless the field or text specifies diameter.
pub fn extract_combined_penis_measurement(
    items: &[(String, String)],
) -> Option<CombinedPenisMeasurement> {
    let mut length: Option<(String, f64)> = None;
    let mut diameter: Option<(String, f64)> = None;

    for (label, val) in items {
        let Some(kind) = classify_penis_field(label) else {
            continue;
        };
        let Some((parsed_lbl, cm)) = extract_cm_or_bare_inches(val) else {
            continue;
        };
        match kind {
            PenisFieldKind::Length => {
                if length.is_none() {
                    length = Some((parsed_lbl, cm));
                }
            }
            PenisFieldKind::Diameter => {
                diameter = Some((parsed_lbl, cm));
            }
            PenisFieldKind::Girth => {
                if diameter.is_none() {
                    let val_low = val.to_ascii_lowercase();
                    let is_explicit_dia = val_low.contains("diameter")
                        || val_low.contains("dia")
                        || val_low.contains("wide")
                        || val_low.contains("across");
                    let dia_cm = if is_explicit_dia {
                        cm
                    } else {
                        cm / std::f64::consts::PI
                    };
                    diameter = Some((parsed_lbl, dia_cm));
                }
            }
        }
    }

    let (length_label, length_cm) = length?;
    let (girth_or_dia_label, diameter_cm) = diameter?;
    Some(CombinedPenisMeasurement {
        length_cm,
        length_label,
        diameter_cm,
        girth_or_dia_label,
    })
}

/// Produces a clean `"<Character Name>'s <property>"` title for the Visualiser
/// (e.g. `"Alex's Penis"`, `"Alex's Height"`, `"Alex's Penis Girth"`).
pub fn format_profile_subject(character_name: &str, field_label: &str) -> String {
    let low = field_label.trim().to_ascii_lowercase();
    let prop = if low == "penis length" || low == "cock length" || low == "dick length" {
        "Penis"
    } else if low == "height/length" || low == "height / length" {
        "Height"
    } else if low == "penis girth" || low == "girth" {
        "Penis Girth"
    } else if low == "penis diameter" || low == "diameter" {
        "Penis Diameter"
    } else {
        field_label.trim()
    };
    format!("{character_name}'s {prop}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileCompareMode {
    Height,
    Penis,
    Volume,
}

impl ProfileCompareMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Height => "Height",
            Self::Penis => "Penis (Length & Girth)",
            Self::Volume => "Volume (Cumshot)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProfileCompareEntry {
    pub label: String,
    pub cm: f64,
    pub width_cm: Option<f64>,
    pub shape: crate::visualize_modal::TargetShape,
    pub image_url: Option<String>,
    pub side_image_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ProfileVolumeEntry {
    pub tier_label: String,
    pub amount: crate::visualiser::volume::VolumeAmount,
}

#[derive(Debug, Clone)]
pub struct ProfileCompareContext {
    pub character_name: String,
    pub active_mode: ProfileCompareMode,
    pub target_height: Option<ProfileCompareEntry>,
    pub target_penis: Option<ProfileCompareEntry>,
    pub target_volume: Option<ProfileVolumeEntry>,
    pub own_height: Option<ProfileCompareEntry>,
    pub own_penis: Option<ProfileCompareEntry>,
    pub own_volume: Option<ProfileVolumeEntry>,
}

pub struct ExtractedProfileCompare {
    pub height: Option<ProfileCompareEntry>,
    pub penis: Option<ProfileCompareEntry>,
    pub volume: Option<ProfileVolumeEntry>,
    pub has_fpm_custom: bool,
}

/// Extract a character's detectable Height, Penis (Length + optional Diameter), and Cumshot
/// Volume entries along with whether they have FPM custom Visualiser metadata.
pub fn extract_profile_compare_entries(
    prof: &fchat_protocol::CharacterProfile,
    mappings: Option<&fchat_protocol::MappingList>,
    gender: fchat_protocol::Gender,
) -> ExtractedProfileCompare {
    let mut resolved_items: Vec<(String, String)> = Vec::new();
    for (k, raw_val) in &prof.infotags {
        let id = k.parse::<u64>().ok();
        let label = id
            .and_then(|id| mappings.and_then(|m| m.infotags.get(&id)))
            .map(|it| it.name.clone())
            .unwrap_or_else(|| k.clone());
        let val = raw_val
            .parse::<u64>()
            .ok()
            .and_then(|lid| mappings.and_then(|m| m.listitems.get(&lid)))
            .map(|li| li.value.clone())
            .unwrap_or_else(|| raw_val.clone());
        if !val.trim().is_empty() {
            resolved_items.push((label, val));
        }
    }

    let fpm = fchat_protocol::parse_fpm_metadata(&prof.description);
    let has_fpm_custom = fpm.feather_height_img.is_some()
        || fpm.feather_penis_img.is_some()
        || fpm.feather_penis_side_img.is_some()
        || fpm.feather_cum_vol.is_some();

    let human_shape = match gender {
        fchat_protocol::Gender::Female
        | fchat_protocol::Gender::Shemale
        | fchat_protocol::Gender::Herm => crate::visualize_modal::TargetShape::Female,
        _ => crate::visualize_modal::TargetShape::Male,
    };

    let height_entry = resolved_items.iter().find_map(|(l, v)| {
        if is_height_field(l) {
            find_measurements(v)
                .into_iter()
                .find_map(|m| {
                    m.length_cm
                        .filter(|c| *c > 0.0)
                        .map(|cm| ProfileCompareEntry {
                            label: m.original,
                            cm,
                            width_cm: None,
                            shape: human_shape,
                            image_url: fpm.feather_height_img.clone(),
                            side_image_url: None,
                        })
                })
        } else {
            None
        }
    });

    let penis_entry = if let Some(comb) = extract_combined_penis_measurement(&resolved_items) {
        Some(ProfileCompareEntry {
            label: format!("{} × {}", comb.length_label, comb.girth_or_dia_label),
            cm: comb.length_cm,
            width_cm: Some(comb.diameter_cm),
            shape: crate::visualize_modal::TargetShape::Phallic,
            image_url: fpm.feather_penis_img.clone(),
            side_image_url: fpm.feather_penis_side_img.clone(),
        })
    } else {
        resolved_items.iter().find_map(|(l, v)| {
            if classify_penis_field(l) == Some(PenisFieldKind::Length) {
                extract_cm_or_bare_inches(v).map(|(lbl, cm)| ProfileCompareEntry {
                    label: lbl,
                    cm,
                    width_cm: None,
                    shape: crate::visualize_modal::TargetShape::Phallic,
                    image_url: fpm.feather_penis_img.clone(),
                    side_image_url: fpm.feather_penis_side_img.clone(),
                })
            } else {
                None
            }
        })
    };

    // Prefer explicit FPM `feathercumvol` over generic F-List `Cumshot size` infotag.
    let volume_entry = fpm
        .feather_cum_vol
        .as_deref()
        .and_then(|raw| {
            crate::visualiser::volume::parse_volume_string(raw).map(|amount| ProfileVolumeEntry {
                tier_label: format!("Custom: {raw}"),
                amount,
            })
        })
        .or_else(|| {
            resolved_items.iter().find_map(|(l, v)| {
                if is_cumshot_field(l) {
                    crate::visualiser::volume::parse_cumshot_tier(v).map(|tier| {
                        ProfileVolumeEntry {
                            tier_label: tier.label().to_string(),
                            amount: tier.volume(),
                        }
                    })
                } else {
                    None
                }
            })
        });

    ExtractedProfileCompare {
        height: height_entry,
        penis: penis_entry,
        volume: volume_entry,
        has_fpm_custom,
    }
}

/// Build an automatic `"You"` comparison input from the logged-in user's own character profile
/// (using their FPM `featherheightimg` / `featherpenisimg` if configured, or a scaled silhouette).
pub fn build_own_you_stage_input(
    own_prof: &fchat_protocol::CharacterProfile,
    mappings: Option<&fchat_protocol::MappingList>,
    own_gender: fchat_protocol::Gender,
    is_penis: bool,
) -> Option<crate::visualiser::sidebar::CustomStageInput> {
    let ext = extract_profile_compare_entries(own_prof, mappings, own_gender);
    let entry = if is_penis { ext.penis? } else { ext.height? };
    Some(crate::visualiser::sidebar::CustomStageInput {
        label: "You".to_string(),
        height_cm: entry.cm,
        width_cm: entry.width_cm,
        weight_kg: 0.0,
        shape: entry.shape,
        custom_preset_id: None,
        image_url: entry.image_url.clone(),
        front_image_url: entry.image_url,
        side_image_url: entry.side_image_url,
        remote_rx: None,
        remote_state: crate::visualize_modal::RemoteImageState::None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_inches_fallback_triggers_only_when_unit_missing() {
        let (lbl, cm) = parse_bare_inches_fallback("8.5").unwrap();
        assert_eq!(lbl, "8.5\"");
        assert!((cm - 21.59).abs() < 0.01);

        // Explicit unit should return None from bare fallback (handled by unit_convert)
        assert!(parse_bare_inches_fallback("20 cm").is_none());
        assert!(parse_bare_inches_fallback("8 inches").is_none());
        assert!(parse_bare_inches_fallback("Average").is_none());
    }

    #[test]
    fn combined_penis_converts_girth_to_diameter_and_keeps_diameter() {
        let items = vec![
            ("Penis length".to_string(), "10".to_string()),
            ("Penis girth".to_string(), "6.28".to_string()),
        ];
        let comb = extract_combined_penis_measurement(&items).unwrap();
        assert!((comb.length_cm - 25.4).abs() < 0.05);
        // 6.28 in girth / pi ≈ 2.0 in diameter ≈ 5.08 cm
        assert!((comb.diameter_cm - 5.08).abs() < 0.05);

        let items_dia = vec![
            ("Penis length".to_string(), "20 cm".to_string()),
            ("Penis diameter".to_string(), "5 cm".to_string()),
        ];
        let comb_dia = extract_combined_penis_measurement(&items_dia).unwrap();
        assert!((comb_dia.length_cm - 20.0).abs() < 0.01);
        assert!((comb_dia.diameter_cm - 5.0).abs() < 0.01);
    }

    #[test]
    fn format_profile_subject_formats_clean_possessive() {
        assert_eq!(format_profile_subject("Alex", "Penis length"), "Alex's Penis");
        assert_eq!(format_profile_subject("Alex", "Height/length"), "Alex's Height");
        assert_eq!(format_profile_subject("Alex", "Penis girth"), "Alex's Penis Girth");
        assert_eq!(format_profile_subject("Alex", "Tail length"), "Alex's Tail length");
    }
}
