//! Settings → Profile Metadata (FPM) tab:
//! - Generates conforming `[i=fpm1://...][/i]` BBCode (standard keys + Feather Visualiser keys)
//! - Validates and inspects the logged-in character's live F-List profile FPM record
//! - Allows pasting & testing any FPM BBCode snippet live

use crate::fonts::bold_font_family;
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Stroke};
use fchat_protocol::{
    generate_fpm1_record, is_valid_iana_timezone, parse_fpm_metadata, CharacterColor,
    CharacterProfile, FpmGeneratorInput, FpmMetadata,
};

#[derive(Default)]
pub struct FpmSettingsUiState {
    pub loaded_for_char: String,
    pub loaded_desc_hash: Option<u64>,
    pub gen_input: FpmGeneratorInput,
    pub test_snippet: String,
    pub copied_feedback: bool,
    /// IANA timezone detected from the machine the app is running on (lazily cached).
    pub detected_timezone: Option<String>,
    /// Whether system timezone detection has been attempted yet (avoid re-querying every frame).
    pub timezone_detect_done: bool,
}

fn hash_description(desc: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    desc.hash(&mut h);
    h.finish()
}

/// Ask the OS for this machine's IANA timezone (e.g. `America/Fortaleza`), if it can be
/// determined and passes FPM's IANA-name validation.
fn detect_system_timezone() -> Option<String> {
    iana_time_zone::get_timezone()
        .ok()
        .filter(|tz| is_valid_iana_timezone(tz.as_str()))
}

/// Resolve the timezone to pre-fill when the "Include timezone" toggle is switched on:
/// keep whatever the user already typed, otherwise fall back to the detected device timezone.
fn default_timezone_on_enable(current: &str, detected: Option<&str>) -> Option<String> {
    if current.trim().is_empty() {
        detected.map(str::to_string)
    } else {
        None
    }
}

const FPM_COLORS: [CharacterColor; 12] = [
    CharacterColor::Red,
    CharacterColor::Blue,
    CharacterColor::White,
    CharacterColor::Yellow,
    CharacterColor::Pink,
    CharacterColor::Gray,
    CharacterColor::Green,
    CharacterColor::Orange,
    CharacterColor::Purple,
    CharacterColor::Black,
    CharacterColor::Brown,
    CharacterColor::Cyan,
];

pub fn render_fpm_settings_tab(
    ui: &mut egui::Ui,
    state: &mut FpmSettingsUiState,
    own_character: Option<&str>,
    own_profile: Option<&CharacterProfile>,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    // Detect the machine's IANA timezone once (cheap OS query, cached across frames).
    if !state.timezone_detect_done {
        state.detected_timezone = detect_system_timezone();
        state.timezone_detect_done = true;
    }

    // Sync generator fields whenever the active character changes or their profile newly loads/refreshes.
    let char_key = own_character.unwrap_or("").to_ascii_lowercase();
    let desc_hash = own_profile.map(|p| hash_description(&p.description));
    if state.loaded_for_char != char_key
        || (desc_hash.is_some() && state.loaded_desc_hash != desc_hash)
    {
        state.loaded_for_char = char_key;
        state.loaded_desc_hash = desc_hash;
        state.copied_feedback = false;
        state.test_snippet.clear();
        if let Some(prof) = own_profile {
            let meta = parse_fpm_metadata(&prof.description);
            state.gen_input = FpmGeneratorInput {
                avatar_url: meta.avatar.unwrap_or_default(),
                namecolor: meta.namecolor,
                include_timezone: meta.timezone.is_some(),
                timezone: meta.timezone.unwrap_or_default(),
                feather_height_img: meta.feather_height_img.unwrap_or_default(),
                feather_penis_img: meta.feather_penis_img.unwrap_or_default(),
                feather_penis_side_img: meta.feather_penis_side_img.unwrap_or_default(),
                feather_cum_vol: meta.feather_cum_vol.unwrap_or_default(),
            };
        } else {
            state.gen_input = FpmGeneratorInput::default();
        }
    }

    ui.label(
        RichText::new(
            "F-List Profile Metadata (FPM) embeds invisible metadata in your F-List profile description so compatible clients can show your custom portrait, name color, timezone, and Feather Visualiser images.",
        )
        .small()
        .color(palette.text_muted),
    );
    ui.add_space(6.0);

    // ─── CARD 1: BBCODE GENERATOR ────────────────────────────────────────────
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let gen_heading = match own_character {
                Some(name) => format!("Generate Profile Metadata BBCode — {name}"),
                None => "Generate Profile Metadata BBCode".to_string(),
            };
            ui.label(
                RichText::new(gen_heading)
                    .family(bold_font_family())
                    .color(palette.text_primary),
            );
            ui.add_space(4.0);

            egui::Grid::new("fpm_gen_grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Custom Portrait (avatar):").small());
                    ui.add(
                        egui::TextEdit::singleline(&mut state.gen_input.avatar_url)
                            .hint_text("https://static.f-list.net/images/charimage/...")
                            .desired_width(340.0),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Name Color (namecolor):").small());
                    let selected_text = state
                        .gen_input
                        .namecolor
                        .map(|c| c.as_str())
                        .unwrap_or("None");
                    egui::ComboBox::from_id_salt("fpm_namecolor_combo")
                        .selected_text(selected_text)
                        .width(160.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.gen_input.namecolor, None, "None");
                            for col in FPM_COLORS {
                                ui.selectable_value(
                                    &mut state.gen_input.namecolor,
                                    Some(col),
                                    col.as_str(),
                                );
                            }
                        });
                    ui.end_row();

                    ui.label(RichText::new("Time Zone (timezone):").small());
                    ui.horizontal(|ui| {
                        let was_included = state.gen_input.include_timezone;
                        ui.checkbox(&mut state.gen_input.include_timezone, "Include");
                        // Offer the detected device timezone as the default the first time the
                        // feature is turned on (leaving any user-typed value untouched).
                        if state.gen_input.include_timezone && !was_included {
                            if let Some(fill) = default_timezone_on_enable(
                                &state.gen_input.timezone,
                                state.detected_timezone.as_deref(),
                            ) {
                                state.gen_input.timezone = fill;
                            }
                        }
                        ui.add_enabled(
                            state.gen_input.include_timezone,
                            egui::TextEdit::singleline(&mut state.gen_input.timezone)
                                .hint_text("e.g. America/New_York")
                                .desired_width(240.0),
                        );
                    });
                    ui.end_row();

                    ui.label(RichText::new("Height Visualiser Image:").small());
                    ui.add(
                        egui::TextEdit::singleline(&mut state.gen_input.feather_height_img)
                            .hint_text("https://... (shown on Compare Height & 'You')")
                            .desired_width(340.0),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Penis Visualiser Image:").small());
                    ui.add(
                        egui::TextEdit::singleline(&mut state.gen_input.feather_penis_img)
                            .hint_text("https://... (shown on Compare Penis & 'You')")
                            .desired_width(340.0),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Penis Side View Image:").small());
                    ui.add(
                        egui::TextEdit::singleline(&mut state.gen_input.feather_penis_side_img)
                            .hint_text("https://... (shown when Side View is toggled on)")
                            .desired_width(340.0),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Custom Cum Output:").small());
                    ui.add(
                        egui::TextEdit::singleline(&mut state.gen_input.feather_cum_vol)
                            .hint_text("e.g. 300ml, 2.5L, 24gal, 3pools, infinite")
                            .desired_width(340.0),
                    );
                    ui.end_row();
                });

            if state.gen_input.include_timezone {
                ui.add_space(2.0);
                if let Some(detected) = &state.detected_timezone {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Detected on this device: {detected}"))
                                .small()
                                .color(palette.text_muted),
                        );
                        if state.gen_input.timezone.trim() == detected.as_str() {
                            ui.label(RichText::new("✓ in use").small().color(palette.success));
                        } else if ui.small_button("Use detected").clicked() {
                            state.gen_input.timezone = detected.clone();
                        }
                    });
                }
                ui.label(
                    RichText::new(
                        "Privacy note: your IANA timezone is public on your F-List profile and reveals your approximate region.",
                    )
                    .small()
                    .color(palette.warning),
                );
            }

            ui.add_space(6.0);
            match generate_fpm1_record(&state.gen_input) {
                Ok(mut generated) => {
                    ui.label(
                        RichText::new("Paste this anywhere in your F-List profile description:")
                            .small()
                            .color(palette.text_muted),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut generated)
                            .desired_rows(2)
                            .desired_width(ui.available_width())
                            .interactive(true),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("📋 Copy BBCode")
                                        .small()
                                        .family(bold_font_family())
                                        .color(Color32::WHITE),
                                )
                                .fill(palette.accent)
                                .corner_radius(5.0),
                            )
                            .clicked()
                        {
                            ui.ctx().copy_text(generated.clone());
                            state.copied_feedback = true;
                        }
                        if ui.button("Test Below").clicked() {
                            state.test_snippet = generated.clone();
                        }
                        if state.copied_feedback {
                            ui.label(
                                RichText::new("Copied to clipboard!")
                                    .small()
                                    .color(palette.success),
                            );
                        }
                    });
                }
                Err(err) => {
                    state.copied_feedback = false;
                    ui.label(RichText::new(err).small().color(palette.text_muted));
                }
            }
        });

    ui.add_space(10.0);

    // ─── CARD 2: LIVE PROFILE SELF-CHECK ─────────────────────────────────────
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Active Character Profile Detection")
                        .family(bold_font_family())
                        .color(palette.text_primary),
                );
                if let Some(ch_name) = own_character {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("🔄 Refresh My Profile")
                            .on_hover_text("Re-fetch your F-List profile to test changes immediately")
                            .clicked()
                        {
                            actions.push(ModalAction::FetchProfile(ch_name.to_string()));
                        }
                    });
                }
            });
            ui.add_space(4.0);

            if let (Some(ch_name), Some(prof)) = (own_character, own_profile) {
                let meta = parse_fpm_metadata(&prof.description);
                ui.label(
                    RichText::new(format!(
                        "Inspecting {ch_name}'s profile ({} FPM record(s) found):",
                        meta.records_found
                    ))
                    .small()
                    .color(palette.text_muted),
                );
                ui.add_space(4.0);
                render_fpm_detection_report(ui, &meta, palette);
            } else if let Some(ch_name) = own_character {
                ui.label(
                    RichText::new(format!(
                        "Profile for {ch_name} is not loaded yet. Click Refresh My Profile."
                    ))
                    .small()
                    .color(palette.text_muted),
                );
            } else {
                ui.label(
                    RichText::new("Connect a character to inspect your live F-List profile.")
                        .small()
                        .color(palette.text_muted),
                );
            }
        });

    ui.add_space(10.0);

    // ─── CARD 3: TEST ANY BBCODE SNIPPET ─────────────────────────────────────
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Test Any FPM BBCode Snippet")
                    .family(bold_font_family())
                    .color(palette.text_primary),
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut state.test_snippet)
                    .hint_text("Paste [i=fpm1://...][/i] here to check how Feather parses it...")
                    .desired_rows(2)
                    .desired_width(ui.available_width()),
            );
            if !state.test_snippet.trim().is_empty() {
                ui.add_space(4.0);
                let test_meta = parse_fpm_metadata(&state.test_snippet);
                render_fpm_detection_report(ui, &test_meta, palette);
            }
        });
}

fn render_fpm_detection_report(ui: &mut egui::Ui, meta: &FpmMetadata, palette: &ThemePalette) {
    if meta.records_found == 0 {
        ui.label(
            RichText::new("No [i=fpm1://...][/i] record detected.")
                .small()
                .color(palette.text_muted),
        );
        return;
    }

    egui::Grid::new(ui.id().with("fpm_resolved_grid"))
        .num_columns(2)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            resolved_row(ui, "avatar", meta.avatar.as_deref(), palette);
            resolved_row(
                ui,
                "namecolor",
                meta.namecolor.map(|c| c.as_str()),
                palette,
            );
            resolved_row(ui, "timezone", meta.timezone.as_deref(), palette);
            resolved_row(
                ui,
                "featherheightimg",
                meta.feather_height_img.as_deref(),
                palette,
            );
            resolved_row(
                ui,
                "featherpenisimg",
                meta.feather_penis_img.as_deref(),
                palette,
            );
            resolved_row(
                ui,
                "featherpenissideimg",
                meta.feather_penis_side_img.as_deref(),
                palette,
            );
            resolved_row(
                ui,
                "feathercumvol",
                meta.feather_cum_vol.as_deref(),
                palette,
            );
        });

    if !meta.diagnostics.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Candidate Pair Trace:")
                .small()
                .family(bold_font_family())
                .color(palette.text_muted),
        );
        for d in &meta.diagnostics {
            let (icon, col) = if d.accepted {
                ("✓", palette.success)
            } else {
                ("✗", palette.danger)
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(icon).small().color(col));
                ui.label(
                    RichText::new(format!("{}={}", d.key, d.raw_value))
                        .small()
                        .monospace()
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(format!("— {}", d.reason))
                        .small()
                        .color(if d.accepted {
                            palette.text_muted
                        } else {
                            palette.warning
                        }),
                );
            });
        }
    }
}

fn resolved_row(ui: &mut egui::Ui, key: &str, val: Option<&str>, palette: &ThemePalette) {
    ui.label(RichText::new(key).small().monospace().color(palette.text_muted));
    if let Some(v) = val {
        ui.label(
            RichText::new(format!("✓ {v}"))
                .small()
                .color(palette.success),
        );
    } else {
        ui.label(RichText::new("—").small().color(palette.text_muted));
    }
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_timezone_uses_detected_when_empty() {
        assert_eq!(
            default_timezone_on_enable("", Some("America/Fortaleza")),
            Some("America/Fortaleza".to_string())
        );
        assert_eq!(
            default_timezone_on_enable("   ", Some("Europe/Berlin")),
            Some("Europe/Berlin".to_string())
        );
    }

    #[test]
    fn default_timezone_preserves_existing_value() {
        assert_eq!(
            default_timezone_on_enable("Asia/Tokyo", Some("America/Fortaleza")),
            None
        );
    }

    #[test]
    fn default_timezone_none_without_detected() {
        assert_eq!(default_timezone_on_enable("", None), None);
    }
}
