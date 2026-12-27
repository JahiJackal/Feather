//! Character-scoped profile metadata editor. Only the user saves changes on F-List.
mod examples;
mod fields;
mod gallery;
mod review;
#[cfg(test)]
mod tests;

use super::fpm_report::{render_fpm_detection_report, render_rgb_field_row, NAIL_SWATCHES};
use crate::{
    media::ImageCache,
    modals::{show_centered_modal, ModalAction},
    theme::ThemePalette,
};
use egui::{Color32, RichText, Ui};
use fchat_protocol::{
    generate_fpm1_record, is_valid_iana_timezone, parse_fpm_metadata, CharacterColor,
    CharacterProfile, FpmGeneratorInput,
};
use fields::ImageField;

#[derive(Default)]
pub struct FpmSettingsUiState {
    owner: Option<String>,
    description_hash: Option<u64>,
    source: FpmGeneratorInput,
    draft: FpmGeneratorInput,
    conflict: bool,
    requested: bool,
    detected_timezone: Option<Option<String>>,
    step: usize,
    gallery: Option<ImageField>,
    album: Option<crate::profile::gallery_tabs::SelectedGallery>,
    test_snippet: String,
    copied: Option<String>,
}

const STEPS: [&str; 4] = [
    "Chat profile",
    "Visualiser images",
    "Size & colors",
    "Review & copy",
];

impl FpmSettingsUiState {
    pub fn close_gallery(&mut self) -> bool {
        self.gallery.take().is_some()
    }

    fn sync(&mut self, name: Option<&str>, profile: Option<&CharacterProfile>) {
        if self.owner.as_deref() != name {
            *self = Self {
                owner: name.map(String::from),
                ..Default::default()
            };
        }
        let Some(profile) = profile else { return };
        let hash = hash_description(&profile.description);
        if self.description_hash == Some(hash) {
            return;
        }
        self.description_hash = Some(hash);
        let next = from_profile(profile);
        if self.draft == self.source || self.draft == next {
            self.draft = next.clone();
            self.conflict = false;
        } else if self.source != next {
            self.conflict = true;
        }
        self.source = next;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        name: Option<&str>,
        profile: Option<&CharacterProfile>,
        loading: bool,
        images: &mut ImageCache,
        p: &ThemePalette,
        actions: &mut Vec<ModalAction>,
    ) -> bool {
        self.sync(name, profile);
        if let Some(name) = name {
            if !self.requested && profile.is_none() && !loading {
                actions.push(ModalAction::FetchProfile(name.into()));
            }
            self.requested = true;
        }
        if let Some(field) = self.gallery {
            self.show_gallery(ctx, field, profile, loading, images, p, actions);
            return true;
        }
        let mut open = true;
        let mut leave = false;
        let title = format!("Profile Metadata  ·  {}", name.unwrap_or("Offline draft"));
        show_centered_modal(
            ctx,
            "profile_metadata",
            title,
            [924., 676.],
            p,
            &mut open,
            |ui| {
                ui.spacing_mut().button_padding = egui::vec2(10., 5.);
                ui.spacing_mut().interact_size.y = 26.;
                let step_width =
                    ((ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.).floor();
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in STEPS.iter().enumerate() {
                        let active = self.step == i;
                        let text = RichText::new(format!("{}   {label}", i + 1))
                            .strong()
                            .color(if active {
                                Color32::WHITE
                            } else {
                                p.text_primary
                            });
                        if ui
                            .add(
                                egui::Button::new(text)
                                    .fill(if active { p.accent } else { p.sidebar_bg })
                                    .corner_radius(6.)
                                    .min_size(egui::vec2(step_width, 34.)),
                            )
                            .clicked()
                        {
                            self.step = i;
                        }
                    }
                });
                ui.add_space(6.);
                let h = (ui.available_height() - 54.).max(80.);
                egui::ScrollArea::vertical()
                    .id_salt(("metadata", self.step))
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 14.).max(180.));
                        ui.spacing_mut().item_spacing.y = 6.;
                        ui.push_id(self.step, |ui| {
                            self.profile_status(ui, profile, loading, p, actions);
                            if self.step == 3 {
                                self.review(ui, profile, p, actions);
                            } else {
                                self.fields(ui, profile, images, p);
                            }
                        });
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.step == 0 {
                            "Back to Settings"
                        } else {
                            "Back"
                        })
                        .clicked()
                    {
                        if self.step == 0 {
                            leave = true;
                        } else {
                            self.step -= 1;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let next = match self.step {
                            0 => "Next  ·  Images",
                            1 => "Next  ·  Measurements",
                            2 => "Review BBCode",
                            _ => "Back to Settings",
                        };
                        if self.step == 3 {
                            leave = ui.button(next).clicked();
                        } else if primary(ui, next, p).clicked() {
                            self.step += 1;
                        }
                        ui.small(format!("Step {} of 4", self.step + 1));
                    });
                });
            },
        );
        open && !leave
    }

    fn profile_status(
        &mut self,
        ui: &mut Ui,
        profile: Option<&CharacterProfile>,
        loading: bool,
        p: &ThemePalette,
        actions: &mut Vec<ModalAction>,
    ) {
        if let Some(name) = &self.owner {
            if loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small("Loading your profile and gallery…");
                });
            } else if profile.is_none() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        p.warning,
                        "Profile unavailable. You can still enter values manually.",
                    );
                    if ui.button("Retry").clicked() {
                        actions.push(ModalAction::FetchProfile(name.clone()));
                    }
                });
            }
        } else {
            ui.small("Connect a character to use their gallery and open the profile editor.");
        }
        if self.conflict {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(p.warning, "The profile changed while you were editing.");
                if ui.button("Keep my draft").clicked() {
                    self.conflict = false;
                }
                if ui.button("Load profile values").clicked() {
                    self.draft = self.source.clone();
                    self.conflict = false;
                }
            });
        }
    }
}

fn primary(ui: &mut Ui, label: &str, p: &ThemePalette) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(p.accent)
            .corner_radius(6.)
            .min_size(egui::vec2(0., 30.)),
    )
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

fn from_profile(prof: &CharacterProfile) -> FpmGeneratorInput {
    let meta = parse_fpm_metadata(&prof.description);
    let defaults = FpmGeneratorInput::default();
    FpmGeneratorInput {
        avatar_url: meta.avatar.unwrap_or_default(),
        namecolor: meta.namecolor,
        include_timezone: meta.timezone.is_some(),
        timezone: meta.timezone.unwrap_or_default(),
        feather_height_img: meta.feather_height_img.unwrap_or_default(),
        feather_penis_img: meta.feather_penis_img.unwrap_or_default(),
        feather_penis_side_img: meta.feather_penis_side_img.unwrap_or_default(),
        feather_cum_vol: meta.feather_cum_vol.unwrap_or_default(),
        feather_foot_len: meta.feather_foot_len.unwrap_or_default(),
        include_skin_color: meta.feather_skin_color.is_some(),
        feather_skin_color: meta
            .feather_skin_color
            .unwrap_or(defaults.feather_skin_color),
        include_nail_color: meta.feather_nail_color.is_some(),
        feather_nail_color: meta
            .feather_nail_color
            .unwrap_or(defaults.feather_nail_color),
        feather_sizes: meta.feather_sizes,
    }
}
