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

use super::examples::{card, Example};
use super::*;
use fchat_protocol::{
    validate_fpm_image_input, validate_fpm_length_value, validate_fpm_volume_value,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ImageField {
    Portrait,
    Height,
    Front,
    Side,
}

impl ImageField {
    pub(super) fn value(self, draft: &mut FpmGeneratorInput) -> &mut String {
        match self {
            Self::Portrait => &mut draft.avatar_url,
            Self::Height => &mut draft.feather_height_img,
            Self::Front => &mut draft.feather_penis_img,
            Self::Side => &mut draft.feather_penis_side_img,
        }
    }
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Portrait => "Chat portrait",
            Self::Height => "Full body · height",
            Self::Front => "Penis · front view",
            Self::Side => "Penis · side view",
        }
    }
    fn help(self) -> &'static str {
        match self {
            Self::Portrait => "Choose a square headshot with the face centered. Compatible clients show it beside messages. Your F-List avatar stays unchanged.",
            Self::Height => "Show the entire standing figure from head to feet. Crop extra space above and below so the height ruler lines up.",
            Self::Front => "Choose a vertical front view with the tip at the top and the base at the bottom. Feather scales it to the profile length.",
            Self::Side => "Choose a horizontal side view with the base on the left and tip on the right. Feather uses this when Side View is selected.",
        }
    }
}

impl FpmSettingsUiState {
    pub(super) fn fields(
        &mut self,
        ui: &mut Ui,
        profile: Option<&CharacterProfile>,
        images: &mut ImageCache,
        p: &ThemePalette,
    ) {
        match self.step {
            0 => {
                ui.label("Pick any fields to generate a hidden BBCode tag for your F-List description. Anyone with access to the profile can read these values.");
                self.image_field(ui, ImageField::Portrait, profile, images, p);
                let col = self
                    .draft
                    .namecolor
                    .and_then(|c| c.rgb(p.dark))
                    .map(|(r, g, b)| Color32::from_rgb(r, g, b))
                    .unwrap_or(p.text_primary);
                let name = self
                    .owner
                    .as_deref()
                    .filter(|n| n.chars().count() < 14)
                    .unwrap_or("Rowan");
                card(
                    ui,
                    p,
                    "Name color",
                    "Set your name color in chat. Readers can disable custom colors.",
                    Example::Name(name, col),
                    |ui| {
                        egui::ComboBox::from_id_salt("name")
                            .selected_text(
                                self.draft
                                    .namecolor
                                    .map(|c| c.as_str())
                                    .unwrap_or("Default"),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.draft.namecolor, None, "Default");
                                for color in FPM_COLORS {
                                    ui.selectable_value(
                                        &mut self.draft.namecolor,
                                        Some(color),
                                        color.as_str(),
                                    );
                                }
                            });
                    },
                );
                let detected = self
                    .detected_timezone
                    .get_or_insert_with(detect_system_timezone)
                    .as_deref();
                let d = &mut self.draft;
                card(
                    ui,
                    p,
                    "Time zone",
                    "Share your local time. Your time zone can reveal your region.",
                    Example::Clock,
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.checkbox(&mut d.include_timezone, "Include").changed()
                                && d.include_timezone
                            {
                                if let Some(tz) = default_timezone_on_enable(&d.timezone, detected)
                                {
                                    d.timezone = tz;
                                }
                            }
                            ui.add_enabled(
                                d.include_timezone,
                                egui::TextEdit::singleline(&mut d.timezone)
                                    .desired_width(195.)
                                    .hint_text("America/New_York"),
                            );
                            if let Some(tz) = detected {
                                if ui.small_button(format!("Use {tz}")).clicked() {
                                    d.timezone = tz.into();
                                    d.include_timezone = true;
                                }
                            }
                        });
                        if d.include_timezone && !is_valid_iana_timezone(d.timezone.trim()) {
                            ui.colored_label(
                                p.warning,
                                "Enter a city name such as Europe/Paris or uncheck Include.",
                            );
                        }
                    },
                );
            }
            1 => {
                ui.label("Use tightly cropped images with transparent backgrounds. Leave a view empty for Feather’s default figure or 3D model.");
                for field in [ImageField::Height, ImageField::Front, ImageField::Side] {
                    self.image_field(ui, field, profile, images, p);
                }
            }
            _ => measurements(ui, &mut self.draft, p),
        }
    }

    fn image_field(
        &mut self,
        ui: &mut Ui,
        field: ImageField,
        profile: Option<&CharacterProfile>,
        images: &mut ImageCache,
        p: &ThemePalette,
    ) {
        let url = field.value(&mut self.draft);
        card(
            ui,
            p,
            field.title(),
            field.help(),
            Example::Image(field),
            |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.owner.is_some(),
                            egui::Button::new("Choose from gallery"),
                        )
                        .on_disabled_hover_text("Connect a character to browse their pictures")
                        .clicked()
                    {
                        self.gallery = Some(field);
                    }
                    let width = (ui.available_width() - 78.).max(80.);
                    ui.add(
                        egui::TextEdit::singleline(url)
                            .desired_width(width)
                            .hint_text("Or paste a direct HTTPS image URL"),
                    );
                    if !url.is_empty() && ui.button("Clear").clicked() {
                        url.clear();
                    }
                });
                if url.trim().is_empty() {
                    return;
                }
                match validate_fpm_image_input(url) {
                    Err(e) => {
                        ui.colored_label(p.warning, e);
                    }
                    Ok(link) => {
                        if let Some(pic) = profile.and_then(|prof| {
                            prof.images.iter().find(|img| {
                                fchat_protocol::gallery_image_url(img.id, &img.extension) == link
                            })
                        }) {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::Vec2::splat(42.),
                                    egui::Sense::hover(),
                                );
                                gallery::thumbnail(ui, images, pic, r, p);
                                ui.small(format!(
                                    "Selected gallery image  ·  {} × {}",
                                    pic.width, pic.height
                                ));
                            });
                        }
                    }
                }
            },
        );
    }
}

fn measurements(ui: &mut Ui, d: &mut FpmGeneratorInput, p: &ThemePalette) {
    ui.label(
        "These settings apply to Feather’s visualiser. Include only the details you want to share.",
    );
    card(
        ui,
        p,
        "Cum output",
        "Set the volume used in comparisons. This takes priority over the profile’s size category.",
        Example::Volume,
        |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut d.feather_cum_vol)
                    .hint_text("300ml, 2.5L or infinite"),
            );
            if !d.feather_cum_vol.trim().is_empty() {
                if let Err(err) = validate_fpm_volume_value(&d.feather_cum_vol) {
                    ui.colored_label(p.warning, err);
                }
            }
        },
    );
    card(
        ui,
        p,
        "Foot length",
        "Measure from heel to longest toe. Include a unit.",
        Example::Foot,
        |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut d.feather_foot_len)
                    .hint_text("28cm, 11.5in or 0.3m"),
            );
            if !d.feather_foot_len.trim().is_empty() {
                if let Err(err) = validate_fpm_length_value(&d.feather_foot_len) {
                    ui.colored_label(p.warning, err);
                }
            }
        },
    );
    card(
        ui,
        p,
        "Model skin color",
        "Override the skin tone detected from your profile for 3D models.",
        Example::Skin(d.feather_skin_color),
        |ui| {
            render_rgb_field_row(
                ui,
                &mut d.include_skin_color,
                &mut d.feather_skin_color,
                &crate::visualiser::model::SKIN_TONES,
                p,
            );
        },
    );
    card(
        ui,
        p,
        "Toenail color",
        "Set nail polish for the 3D foot. Click the square to mix a shade.",
        Example::Nails(d.feather_nail_color),
        |ui| {
            render_rgb_field_row(
                ui,
                &mut d.include_nail_color,
                &mut d.feather_nail_color,
                &NAIL_SWATCHES,
                p,
            );
        },
    );
}
