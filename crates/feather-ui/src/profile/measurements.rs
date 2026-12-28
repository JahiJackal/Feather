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
    if low.contains("cumshot") || low.contains("ball") || low.contains("testicle") {
        return None;
    }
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
    if is_penis && (low.contains("length") || low.contains("size")) {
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

    // Find the first positive decimal number token in `text` (e.g. "9", "7.5", "7,5", "~8.25", "7-9").
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut seen_dot = false;
            while i < bytes.len() {
                if bytes[i].is_ascii_digit() {
                    i += 1;
                } else if (bytes[i] == b'.' || bytes[i] == b',')
                    && !seen_dot
                    && i + 1 < bytes.len()
                    && bytes[i + 1].is_ascii_digit()
                {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num_str = text[start..i].replace(',', ".");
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
    pub skin_tone: Option<[u8; 3]>,
    pub nail_color: Option<[u8; 3]>,
    pub foot_length_cm: Option<f64>,
    pub foot_label: Option<String>,
    pub sizes: Vec<fchat_storage::SavedVisualiserSize>,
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
    pub own_character_name: Option<String>,
    pub active_mode: ProfileCompareMode,
    pub target_height: Option<ProfileCompareEntry>,
    pub target_penis: Option<ProfileCompareEntry>,
    pub target_volume: Option<ProfileVolumeEntry>,
    pub own_height: Option<ProfileCompareEntry>,
    pub own_penis: Option<ProfileCompareEntry>,
    pub own_volume: Option<ProfileVolumeEntry>,
}

impl ExtractedProfileCompare {
    pub fn character_snapshot(&self, name: String) -> fchat_storage::SavedVisualiserCharacter {
        let mut character = crate::visualiser::saved_chars::saved_character_from_entries(
            name, self.height.as_ref(), self.penis.as_ref(), self.volume.as_ref(),
        );
        // A measurement linked in prose may be the profile's only measurement.
        character.skin_tone = self.skin_tone;
        character.nail_color = self.nail_color;
        character
    }
}

pub struct ExtractedProfileCompare {
    skin_tone: Option<[u8; 3]>,
    nail_color: Option<[u8; 3]>,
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
        let meta = id.and_then(|id| mappings.and_then(|m| m.infotags.get(&id)));
        let label = meta
            .map(|it| it.name.clone())
            .unwrap_or_else(|| k.clone());
        let is_list = meta.is_some_and(|it| it.kind == "list");
        let val = if is_list {
            raw_val
                .parse::<u64>()
                .ok()
                .and_then(|lid| mappings.and_then(|m| m.listitems.get(&lid)))
                .map(|li| li.value.clone())
                .unwrap_or_else(|| raw_val.clone())
        } else {
            raw_val.clone()
        };
        if !val.trim().is_empty() {
            resolved_items.push((label, val));
        }
    }

    let fpm = fchat_protocol::parse_fpm_metadata(&prof.description);
    let has_fpm_custom = fpm.feather_height_img.is_some()
        || fpm.feather_penis_img.is_some()
        || fpm.feather_penis_side_img.is_some()
        || fpm.feather_cum_vol.is_some()
        || fpm.feather_foot_len.is_some()
        || fpm.feather_skin_color.is_some()
        || fpm.feather_nail_color.is_some()
        || !fpm.feather_sizes.is_empty();

    let effective_gender = if gender != fchat_protocol::Gender::None {
        gender
    } else {
        resolved_items
            .iter()
            .find_map(|(l, v)| {
                if l.trim().eq_ignore_ascii_case("gender") {
                    let g = fchat_protocol::Gender::from_protocol_str(v.trim());
                    (g != fchat_protocol::Gender::None).then_some(g)
                } else {
                    None
                }
            })
            .unwrap_or(fchat_protocol::Gender::None)
    };

    let human_shape = match effective_gender {
        fchat_protocol::Gender::Female
        | fchat_protocol::Gender::Shemale
        | fchat_protocol::Gender::Herm
        | fchat_protocol::Gender::Transgender => crate::visualize_modal::TargetShape::Female,
        _ => crate::visualize_modal::TargetShape::Male,
    };

    let skin_tone = fpm
        .feather_skin_color
        .or_else(|| super::skin_tone::from_items(&resolved_items));
    let nail_color = fpm.feather_nail_color;
    let foot_label = fpm.feather_foot_len.clone();
    let foot_length_cm = foot_label
        .as_deref()
        .and_then(fchat_protocol::parse_fpm_length_cm);
    let sizes: Vec<fchat_storage::SavedVisualiserSize> = fpm
        .feather_sizes
        .iter()
        .filter_map(|p| {
            let cm = fchat_protocol::parse_fpm_length_cm(&p.height)?;
            Some(fchat_storage::SavedVisualiserSize {
                name: p.name.clone(),
                height_cm: cm,
                label: p.height.clone(),
            })
        })
        .collect();
    let height_entry = if let Some(first_size) = sizes.first() {
        Some(ProfileCompareEntry {
            skin_tone,
            nail_color,
            foot_length_cm,
            foot_label: foot_label.clone(),
            sizes: sizes.clone(),
            label: first_size.label.clone(),
            cm: first_size.height_cm,
            width_cm: None,
            shape: human_shape,
            image_url: fpm.feather_height_img.clone(),
            side_image_url: None,
        })
    } else {
        resolved_items.iter().find_map(|(l, v)| {
            if is_height_field(l) {
                find_measurements(v).into_iter().find_map(|m| {
                    m.length_cm
                        .filter(|c| *c > 0.0)
                        .map(|cm| ProfileCompareEntry {
                            skin_tone,
                            nail_color,
                            foot_length_cm,
                            foot_label: foot_label.clone(),
                            sizes: sizes.clone(),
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
        })
    };

    let penis_entry = if let Some(comb) = extract_combined_penis_measurement(&resolved_items) {
        Some(ProfileCompareEntry {
            skin_tone,
            nail_color,
            foot_length_cm,
            foot_label: foot_label.clone(),
            sizes: sizes.clone(),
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
                    skin_tone,
                    nail_color,
                    foot_length_cm,
                    foot_label: foot_label.clone(),
                    sizes: sizes.clone(),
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
        skin_tone,
        nail_color,
        height: height_entry,
        penis: penis_entry,
        volume: volume_entry,
        has_fpm_custom,
    }
}

/// Build an automatic comparison input from the logged-in user's own character profile
/// (using their FPM `featherheightimg` / `featherpenisimg` if configured, or a scaled silhouette).
pub fn build_own_you_stage_input(
    own_name: &str,
    own_prof: &fchat_protocol::CharacterProfile,
    mappings: Option<&fchat_protocol::MappingList>,
    own_gender: fchat_protocol::Gender,
    is_penis: bool,
) -> Option<crate::visualiser::sidebar::CustomStageInput> {
    let ext = extract_profile_compare_entries(own_prof, mappings, own_gender);
    let label = if !own_name.trim().is_empty() {
        own_name.trim().to_string()
    } else if !own_prof.name.trim().is_empty() {
        own_prof.name.trim().to_string()
    } else {
        "You".to_string()
    };
    let char_data = crate::visualiser::saved_chars::saved_character_from_entries(
        label,
        ext.height.as_ref(),
        ext.penis.as_ref(),
        ext.volume.as_ref(),
    );
    let view_kind = if is_penis {
        crate::visualiser::saved_chars::CharacterViewKind::Penis
    } else {
        crate::visualiser::saved_chars::CharacterViewKind::Person
    };
    crate::visualiser::sidebar::CustomStageInput::from_character(char_data, view_kind)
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
    fn bare_number_cock_length_assumes_inches_for_compare_detection() {
        let mut prof = fchat_protocol::CharacterProfile::default();
        prof.infotags
            .insert("Cock length".to_string(), "9".to_string());
        let ext = extract_profile_compare_entries(&prof, None, fchat_protocol::Gender::Male);
        let penis = ext.penis.expect("bare number cock length should be detected");
        assert_eq!(penis.label, "9\"");
        assert!((penis.cm - 22.86).abs() < 0.01);

        let mut prof_size = fchat_protocol::CharacterProfile::default();
        prof_size
            .infotags
            .insert("Cock size".to_string(), "8,5".to_string());
        let ext2 = extract_profile_compare_entries(&prof_size, None, fchat_protocol::Gender::Male);
        let penis2 = ext2.penis.expect("bare number cock size should be detected");
        assert_eq!(penis2.label, "8.5\"");
        assert!((penis2.cm - 21.59).abs() < 0.01);
    }

    #[test]
    fn bare_number_text_infotag_is_not_corrupted_by_listitems_table() {
        let mut mappings = fchat_protocol::MappingList::default();
        mappings.infotags.insert(
            42,
            fchat_protocol::MappingInfotag {
                id: 42,
                name: "Penis length".to_string(),
                kind: "text".to_string(),
                list: None,
                group_id: 1,
            },
        );
        mappings.listitems.insert(
            7,
            fchat_protocol::MappingListItem {
                id: 7,
                name: "other".to_string(),
                value: "Unrelated List Value".to_string(),
            },
        );
        let mut prof = fchat_protocol::CharacterProfile::default();
        prof.infotags.insert("42".to_string(), "7".to_string());
        let ext = extract_profile_compare_entries(
            &prof,
            Some(&mappings),
            fchat_protocol::Gender::Male,
        );
        let penis = ext
            .penis
            .expect("bare '7' in text infotag must not be replaced by listitems[7]");
        assert_eq!(penis.label, "7\"");
        assert!((penis.cm - 17.78).abs() < 0.01);
    }

    #[test]
    fn format_profile_subject_formats_clean_possessive() {
        assert_eq!(format_profile_subject("Alex", "Penis length"), "Alex's Penis");
        assert_eq!(format_profile_subject("Alex", "Height/length"), "Alex's Height");
        assert_eq!(format_profile_subject("Alex", "Penis girth"), "Alex's Penis Girth");
        assert_eq!(format_profile_subject("Alex", "Tail length"), "Alex's Tail length");
    }

    #[test]
    fn fpm_skin_and_nail_colors_override_infotag_and_flag_fpm_custom() {
        let mut prof = fchat_protocol::CharacterProfile {
            name: "ColorTest".into(),
            description:
                "[i=fpm1://featherskincolor=#223344;feathernailcolor=#ff1166;featherfootlen=12in][/i]"
                    .into(),
            ..Default::default()
        };
        prof.infotags.insert("Height/Length".into(), "175 cm".into());
        prof.infotags.insert("Skin color".into(), "Pale".into());
        let ext = extract_profile_compare_entries(&prof, None, fchat_protocol::Gender::Female);
        assert!(ext.has_fpm_custom);
        let h = ext.height.expect("height extracted");
        assert_eq!(h.skin_tone, Some([0x22, 0x33, 0x44]));
        assert_eq!(h.nail_color, Some([0xff, 0x11, 0x66]));
        assert_eq!(h.foot_label.as_deref(), Some("12in"));
        assert!((h.foot_length_cm.unwrap() - 30.48).abs() < 0.01);
    }

    #[test]
    fn fpm_sizes_provide_default_height_without_height_infotag() {
        let prof = fchat_protocol::CharacterProfile {
            name: "SizeShifter".into(),
            description: "[i=fpm1://feathersizes=Normal size:170cm|Giant Size:340cm|Mega:10m][/i]"
                .into(),
            ..Default::default()
        };
        let ext = extract_profile_compare_entries(&prof, None, fchat_protocol::Gender::Female);
        assert!(ext.has_fpm_custom);
        let h = ext.height.expect("first FPM size should provide default height");
        assert!((h.cm - 170.0).abs() < 1e-6);
        assert_eq!(h.sizes.len(), 3);
        assert_eq!(h.sizes[0].name, "Normal size");
        assert_eq!(h.sizes[1].name, "Giant Size");
        assert!((h.sizes[1].height_cm / h.sizes[0].height_cm - 2.0).abs() < 1e-6);
    }
}
