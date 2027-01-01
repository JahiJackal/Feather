//! Saved characters for quick Visualiser comparisons, per-character view switching
//! (`Person` / `Penis` / `Penis (Side)`), on-demand remote image caching, and the
//! Settings → Visualiser management tab.

use super::model::FootPose;
pub use super::view_kind::{CharacterViewCategory, CharacterViewKind};
use super::RemoteImageState;
use super::{estimate_phallic_weight_kg, TargetShape};
use crate::fonts::bold_font_family;
use crate::media::{add_avatar_image, ImageCache};
use crate::modals::ModalAction;
use crate::profile::measurements::{ProfileCompareEntry, ProfileVolumeEntry};
use crate::theme::ThemePalette;
use crate::visualiser::stage::{format_short_imperial, format_short_metric};
use crate::visualiser::volume::{format_container_summary, VolumeAmount};
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use fchat_storage::{GeneralSettings, SavedVisualiserCharacter};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Anthropometric foot-length-to-height ratio for male body shapes (~15.4% of stature).
pub const MALE_FOOT_HEIGHT_RATIO: f64 = 0.154;
/// Anthropometric foot-length-to-height ratio for female body shapes (~14.8% of stature).
pub const FEMALE_FOOT_HEIGHT_RATIO: f64 = 0.148;
/// Fallback average male foot length in cm when neither foot length nor height is known.
pub const DEFAULT_FOOT_CM: f64 = 27.0;
/// Fallback average female foot length in cm when neither foot length nor height is known.
pub const DEFAULT_FEMALE_FOOT_CM: f64 = 24.4;

/// Estimate a character's 1x foot length in cm from their height and body shape
/// (male vs. female anthropometric foot-to-stature proportions).
/// Falls back to a body-shape average when height is unavailable.
pub fn estimate_foot_length_cm(ch: &SavedVisualiserCharacter) -> f64 {
    let female = body_shape_from_str(&ch.body_shape) == TargetShape::Female;
    match ch.height_cm.filter(|h| h.is_finite() && *h > 0.0) {
        Some(height_cm) => {
            let ratio = if female {
                FEMALE_FOOT_HEIGHT_RATIO
            } else {
                MALE_FOOT_HEIGHT_RATIO
            };
            (height_cm * ratio).clamp(super::measurements::MIN_CM, super::measurements::MAX_CM)
        }
        None => {
            if female {
                DEFAULT_FEMALE_FOOT_CM
            } else {
                DEFAULT_FOOT_CM
            }
        }
    }
}

/// Resolved per-view parameters for rendering a `SavedVisualiserCharacter` on the stage.
#[derive(Debug, Clone)]
pub struct ResolvedCharacterView {
    pub height_cm: f64,
    pub width_cm: Option<f64>,
    pub weight_kg: f64,
    pub shape: TargetShape,
    pub image_url: Option<String>,
    pub horizontal_source: bool,
    pub foot_pose: FootPose,
    pub label: String,
}

pub fn body_shape_from_str(s: &str) -> TargetShape {
    if s.eq_ignore_ascii_case("female") {
        TargetShape::Female
    } else {
        TargetShape::Male
    }
}

pub fn body_shape_to_str(shape: TargetShape) -> String {
    match shape {
        TargetShape::Female => "female".to_string(),
        _ => "male".to_string(),
    }
}

/// Build a `SavedVisualiserCharacter` from extracted profile height, penis, and volume entries.
pub fn saved_character_from_entries(
    name: String,
    height: Option<&ProfileCompareEntry>,
    penis: Option<&ProfileCompareEntry>,
    volume: Option<&ProfileVolumeEntry>,
) -> SavedVisualiserCharacter {
    let body_shape = height
        .map(|h| body_shape_to_str(h.shape))
        .unwrap_or_else(|| "male".to_string());
    let (volume_liters, volume_infinite, volume_tier) = match volume {
        Some(v) => match v.amount {
            VolumeAmount::Zero => (Some(0.0), false, Some(v.tier_label.clone())),
            VolumeAmount::Liters(l) => (Some(l), false, Some(v.tier_label.clone())),
            VolumeAmount::Infinite => (None, true, Some(v.tier_label.clone())),
        },
        None => (None, false, None),
    };
    SavedVisualiserCharacter {
        name,
        body_shape,
        skin_tone: penis.or(height).and_then(|entry| entry.skin_tone),
        nail_color: penis.or(height).and_then(|entry| entry.nail_color),
        height_cm: height.map(|h| h.cm),
        height_label: height.map(|h| h.label.clone()),
        height_image_url: height.and_then(|h| h.image_url.clone()),
        penis_length_cm: penis.map(|p| p.cm),
        penis_diameter_cm: penis.and_then(|p| p.width_cm),
        penis_label: penis.map(|p| p.label.clone()),
        penis_image_url: penis.and_then(|p| p.image_url.clone()),
        penis_side_image_url: penis.and_then(|p| p.side_image_url.clone()),
        foot_length_cm: penis.or(height).and_then(|entry| entry.foot_length_cm),
        foot_label: penis.or(height).and_then(|entry| entry.foot_label.clone()),
        sizes: height
            .or(penis)
            .map(|entry| entry.sizes.clone())
            .unwrap_or_default(),
        volume_liters,
        volume_infinite,
        volume_tier,
    }
}

/// Convert a saved character's stored volume fields back into a `VolumeAmount`.
pub fn saved_character_volume(ch: &SavedVisualiserCharacter) -> Option<(VolumeAmount, String)> {
    if ch.volume_infinite {
        return Some((
            VolumeAmount::Infinite,
            ch.volume_tier.clone().unwrap_or_else(|| "Infinite".into()),
        ));
    }
    ch.volume_liters.map(|l| {
        let amt = VolumeAmount::from_liters(l);
        let tier = ch
            .volume_tier
            .clone()
            .unwrap_or_else(|| format_container_summary(amt));
        (amt, tier)
    })
}

/// Whether `ch` has measurement data for `view`.
pub fn character_supports_view(ch: &SavedVisualiserCharacter, view: CharacterViewKind) -> bool {
    match view {
        CharacterViewKind::Person => ch.height_cm.is_some_and(|v| v > 0.0),
        CharacterViewKind::Penis | CharacterViewKind::PenisSide => {
            ch.penis_length_cm.is_some_and(|v| v > 0.0)
        }
        CharacterViewKind::Foot
        | CharacterViewKind::FootTop
        | CharacterViewKind::FootSide
        | CharacterViewKind::FootSideDown => true,
    }
}

/// Resolve the exact measurement, silhouette shape, and FPM image URL for `ch` in `view`.
/// Falls back to whichever measurement is present if the requested view has no data.
pub fn resolve_character_view(
    ch: &SavedVisualiserCharacter,
    requested: CharacterViewKind,
) -> Option<(CharacterViewKind, ResolvedCharacterView)> {
    let view = if character_supports_view(ch, requested) {
        requested
    } else if character_supports_view(ch, CharacterViewKind::Person) {
        CharacterViewKind::Person
    } else if character_supports_view(ch, CharacterViewKind::Penis) {
        if requested == CharacterViewKind::PenisSide {
            CharacterViewKind::PenisSide
        } else {
            CharacterViewKind::Penis
        }
    } else {
        return None;
    };

    let resolved = match view {
        CharacterViewKind::Person => {
            let h = ch
                .height_cm?
                .clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
            ResolvedCharacterView {
                height_cm: h,
                width_cm: None,
                weight_kg: 0.0,
                shape: body_shape_from_str(&ch.body_shape),
                image_url: ch.height_image_url.clone(),
                horizontal_source: false,
                foot_pose: FootPose::Sole,
                label: ch
                    .height_label
                    .clone()
                    .unwrap_or_else(|| format_short_metric(h)),
            }
        }
        CharacterViewKind::Penis | CharacterViewKind::PenisSide => {
            let l = ch
                .penis_length_cm?
                .clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
            let d = ch.penis_diameter_cm.filter(|v| v.is_finite() && *v > 0.0);
            let side = view.is_horizontal_source();
            ResolvedCharacterView {
                height_cm: l,
                width_cm: d,
                weight_kg: estimate_phallic_weight_kg(l, d),
                shape: TargetShape::Phallic,
                image_url: if side {
                    ch.penis_side_image_url.clone()
                } else {
                    ch.penis_image_url.clone()
                },
                horizontal_source: side,
                foot_pose: FootPose::Sole,
                label: ch
                    .penis_label
                    .clone()
                    .unwrap_or_else(|| format_short_imperial(l)),
            }
        }
        CharacterViewKind::Foot
        | CharacterViewKind::FootTop
        | CharacterViewKind::FootSide
        | CharacterViewKind::FootSideDown => {
            let l = ch
                .foot_length_cm
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or_else(|| estimate_foot_length_cm(ch))
                .clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
            ResolvedCharacterView {
                height_cm: l,
                width_cm: None,
                weight_kg: 0.0,
                shape: TargetShape::Foot,
                image_url: None,
                horizontal_source: view.is_horizontal_source(),
                foot_pose: view.foot_pose(),
                label: ch
                    .foot_label
                    .clone()
                    .unwrap_or_else(|| format_short_metric(l)),
            }
        }
    };
    Some((view, resolved))
}

/// Insert or update a character in `list` (case-insensitive match by name).
/// Returns `true` if an existing entry was updated, `false` if a new entry was added.
pub fn upsert_saved_character(
    list: &mut Vec<SavedVisualiserCharacter>,
    ch: SavedVisualiserCharacter,
) -> bool {
    if let Some(existing) = list
        .iter_mut()
        .find(|e| e.name.eq_ignore_ascii_case(&ch.name))
    {
        *existing = ch;
        true
    } else {
        list.push(ch);
        false
    }
}

pub fn find_saved_character<'a>(
    list: &'a [SavedVisualiserCharacter],
    name: &str,
) -> Option<&'a SavedVisualiserCharacter> {
    list.iter().find(|e| e.name.eq_ignore_ascii_case(name))
}

// ─── On-Demand Remote Image Cache for Saved Characters ─────────────────────

const SAVED_CHAR_CACHE_ID: &str = "visualiser_saved_char_url_cache_v1";

#[derive(Default)]
struct UrlTexStore {
    slots: HashMap<String, RemoteImageState>,
}

fn cache_id() -> egui::Id {
    egui::Id::new(SAVED_CHAR_CACHE_ID)
}

fn get_or_init_store(ctx: &egui::Context) -> Arc<Mutex<UrlTexStore>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(cache_id(), || Arc::new(Mutex::new(UrlTexStore::default())))
            .clone()
    })
}

/// Purge all on-demand saved-character remote textures when the Visualiser closes.
pub fn clear_saved_char_cache(ctx: &egui::Context) {
    let existing: Option<Arc<Mutex<UrlTexStore>>> = ctx.data(|d| d.get_temp(cache_id()));
    if let Some(store) = existing {
        if let Ok(mut guard) = store.lock() {
            guard.slots.clear();
        }
        ctx.data_mut(|d| {
            d.remove_temp::<Arc<Mutex<UrlTexStore>>>(cache_id());
        });
    }
}

/// Lazily fetch and cache a saved character's remote FPM image URL (with `OutlineProfile`).
pub(super) fn get_or_load_saved_char_image(
    ctx: &egui::Context,
    url: &str,
) -> Option<(super::artwork::Artwork, f32)> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return None;
    }
    let store = get_or_init_store(ctx);
    let mut guard = store.lock().ok()?;

    if !guard.slots.contains_key(trimmed) {
        guard
            .slots
            .insert(trimmed.to_owned(), RemoteImageState::None);
    }
    let slot = guard.slots.get_mut(trimmed)?;
    slot.poll(ctx, trimmed);
    slot.ready()
}

/// Render the **Visualiser** tab inside Settings: manages saved characters.
pub fn render_saved_characters_settings_tab(
    ui: &mut Ui,
    general: &mut GeneralSettings,
    images: &mut ImageCache,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    ui.label(
        RichText::new(
            "Characters you save from the Visualiser appear here and in the Visualiser's \
             Saved Characters list for quick side-by-side Height, Penis, and Volume comparisons.",
        )
        .small()
        .color(palette.text_muted),
    );
    ui.add_space(10.0);

    ui.label(
        RichText::new(format!(
            "Saved Characters ({})",
            general.saved_visualiser_characters.len()
        ))
        .family(bold_font_family())
        .color(palette.text_primary),
    );
    ui.add_space(6.0);

    if general.saved_visualiser_characters.is_empty() {
        ui.label(
            RichText::new(
                "No characters saved yet. Open a character's profile, click Compare, and press \
                 \"Save <Character>\" in the Visualiser to add them here.",
            )
            .small()
            .color(palette.text_muted),
        );
        return;
    }

    let mut remove_idx: Option<usize> = None;
    for (idx, ch) in general.saved_visualiser_characters.iter().enumerate() {
        egui::Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some((tex, sz)) = images.get_or_load_avatar(ui.ctx(), &ch.name) {
                        add_avatar_image(ui, &tex, sz, 36.0, 5.0, Sense::hover());
                    } else {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        ui.painter().rect_filled(r, 5.0, palette.sidebar_bg);
                    }
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&ch.name)
                                .family(bold_font_family())
                                .color(palette.text_primary),
                        );
                        let mut parts = Vec::new();
                        if let Some(h) = ch.height_cm {
                            parts.push(format!(
                                "Height: {} ({})",
                                format_short_metric(h),
                                format_short_imperial(h)
                            ));
                        }
                        if let Some(p) = ch.penis_length_cm {
                            let mut s = format!("Penis: {}", format_short_imperial(p));
                            if let Some(d) = ch.penis_diameter_cm {
                                s.push_str(&format!(" × {} dia", format_short_imperial(d)));
                            }
                            parts.push(s);
                        }
                        if let Some(f) = ch.foot_length_cm {
                            parts.push(format!(
                                "Foot: {} ({})",
                                format_short_metric(f),
                                format_short_imperial(f)
                            ));
                        }
                        if let Some((vol, _)) = saved_character_volume(ch) {
                            parts.push(format!("Cumshot: {}", format_container_summary(vol)));
                        }
                        let summary = if parts.is_empty() {
                            "No measurements recorded".to_string()
                        } else {
                            parts.join("  •  ")
                        };
                        ui.label(RichText::new(summary).small().color(palette.text_muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Remove")
                                        .small()
                                        .color(Color32::from_rgb(240, 100, 100)),
                                )
                                .fill(Color32::TRANSPARENT),
                            )
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    });
                });
            });
        ui.add_space(4.0);
    }

    if let Some(idx) = remove_idx {
        general.saved_visualiser_characters.remove(idx);
        actions.push(ModalAction::SaveGeneralSettings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_and_view_switching_preserve_measurements_and_side_view() {
        let ch = SavedVisualiserCharacter {
            name: "Scythe".into(),
            skin_tone: None,
            nail_color: None,
            body_shape: "female".into(),
            height_cm: Some(182.88),
            height_label: Some("6'0\"".into()),
            height_image_url: Some("https://example.com/h.png".into()),
            penis_length_cm: Some(25.4),
            penis_diameter_cm: Some(5.0),
            penis_label: Some("10\" × 6.2\"".into()),
            penis_image_url: Some("https://example.com/p.png".into()),
            penis_side_image_url: Some("https://example.com/ps.png".into()),
            foot_length_cm: Some(26.5),
            foot_label: Some("26.5cm".into()),
            sizes: Vec::new(),
            volume_liters: Some(2.0),
            volume_infinite: false,
            volume_tier: Some("Excessive".into()),
        };
        let mut list = Vec::new();
        assert!(!upsert_saved_character(&mut list, ch.clone()));
        assert!(upsert_saved_character(&mut list, ch.clone()));
        assert_eq!(list.len(), 1);

        let (vk, person) = resolve_character_view(&list[0], CharacterViewKind::Person).unwrap();
        assert_eq!(vk, CharacterViewKind::Person);
        assert_eq!(person.shape, TargetShape::Female);
        assert!(!person.horizontal_source);
        assert_eq!(
            person.image_url.as_deref(),
            Some("https://example.com/h.png")
        );

        let (vk, penis) = resolve_character_view(&list[0], CharacterViewKind::Penis).unwrap();
        assert_eq!(vk, CharacterViewKind::Penis);
        assert_eq!(penis.shape, TargetShape::Phallic);
        assert!(!penis.horizontal_source);
        assert_eq!(
            penis.image_url.as_deref(),
            Some("https://example.com/p.png")
        );
        assert!(penis.weight_kg > 0.4);

        let (vk, side) = resolve_character_view(&list[0], CharacterViewKind::PenisSide).unwrap();
        assert_eq!(vk, CharacterViewKind::PenisSide);
        assert!(side.horizontal_source);
        assert_eq!(
            side.image_url.as_deref(),
            Some("https://example.com/ps.png")
        );

        let (vk, foot) = resolve_character_view(&list[0], CharacterViewKind::Foot).unwrap();
        assert_eq!(vk, CharacterViewKind::Foot);
        assert_eq!(foot.shape, TargetShape::Foot);
        assert_eq!(foot.height_cm, 26.5);
        assert_eq!(foot.label, "26.5cm");
        assert!(!foot.horizontal_source);

        let (vk, foot_top) = resolve_character_view(&list[0], CharacterViewKind::FootTop).unwrap();
        assert_eq!(vk, CharacterViewKind::FootTop);
        assert_eq!(foot_top.shape, TargetShape::Foot);
        assert_eq!(foot_top.height_cm, 26.5);
        assert!(!foot_top.horizontal_source);
        assert_eq!(foot_top.foot_pose, FootPose::Top);

        let (vk, foot_side) =
            resolve_character_view(&list[0], CharacterViewKind::FootSide).unwrap();
        assert_eq!(vk, CharacterViewKind::FootSide);
        assert_eq!(foot_side.shape, TargetShape::Foot);
        assert_eq!(foot_side.height_cm, 26.5);
        assert!(foot_side.horizontal_source);
        assert_eq!(foot_side.foot_pose, FootPose::SideUp);

        let (vk, foot_down) =
            resolve_character_view(&list[0], CharacterViewKind::FootSideDown).unwrap();
        assert_eq!(vk, CharacterViewKind::FootSideDown);
        assert_eq!(foot_down.shape, TargetShape::Foot);
        assert_eq!(foot_down.height_cm, 26.5);
        assert!(!foot_down.horizontal_source);
        assert_eq!(foot_down.foot_pose, FootPose::SideDown);
    }

    #[test]
    fn estimated_foot_length_scales_with_height_and_body_shape() {
        let male = SavedVisualiserCharacter {
            body_shape: "male".into(),
            height_cm: Some(180.0),
            ..Default::default()
        };
        let female = SavedVisualiserCharacter {
            body_shape: "female".into(),
            height_cm: Some(180.0),
            ..Default::default()
        };
        let (_, m_foot) = resolve_character_view(&male, CharacterViewKind::Foot).unwrap();
        let (_, f_foot) = resolve_character_view(&female, CharacterViewKind::Foot).unwrap();
        assert!((m_foot.height_cm - 180.0 * MALE_FOOT_HEIGHT_RATIO).abs() < 1e-6);
        assert!((f_foot.height_cm - 180.0 * FEMALE_FOOT_HEIGHT_RATIO).abs() < 1e-6);
        assert!(m_foot.height_cm > f_foot.height_cm);

        let no_height_male = SavedVisualiserCharacter {
            body_shape: "male".into(),
            ..Default::default()
        };
        let no_height_female = SavedVisualiserCharacter {
            body_shape: "female".into(),
            ..Default::default()
        };
        assert_eq!(estimate_foot_length_cm(&no_height_male), DEFAULT_FOOT_CM);
        assert_eq!(
            estimate_foot_length_cm(&no_height_female),
            DEFAULT_FEMALE_FOOT_CM
        );
    }
}
