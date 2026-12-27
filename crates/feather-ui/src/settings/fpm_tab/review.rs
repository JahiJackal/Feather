use super::*;

pub(super) fn edit_url(profile: Option<&CharacterProfile>) -> Option<String> {
    let id = profile?.id;
    (id != 0).then(|| {
        format!(
            "{}character_edit.php?id={id}",
            fchat_protocol::SITE_BASE_URL
        )
    })
}

impl FpmSettingsUiState {
    pub(super) fn review(
        &mut self,
        ui: &mut Ui,
        profile: Option<&CharacterProfile>,
        p: &ThemePalette,
        actions: &mut Vec<ModalAction>,
    ) {
        ui.label(
            RichText::new("Add the BBCode to your description")
                .size(18.)
                .strong()
                .color(p.text_primary),
        );
        self.summary(ui, p);
        ui.label(
            "1. Copy the code and open your character’s edit page. Sign in to F-List if prompted.",
        );
        ui.label("2. Paste it on a new line in your description. If you already have [i=fpm1://…][/i] tags, replace those tags only.");
        ui.label("3. Save on F-List, then return here and refresh your profile to check it.");
        ui.add_space(4.);
        match self.generated() {
            Ok(code) => {
                let mut text = code.as_str();
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(ui.available_width())
                        .desired_rows(2),
                );
                ui.horizontal_wrapped(|ui| {
                    if let Some(url) = edit_url(profile) {
                        if primary(ui, "Copy BBCode & open editor", p).clicked() {
                            ui.ctx().copy_text(code.clone());
                            self.copied = Some(code.clone());
                            actions.push(ModalAction::OpenUrl(url));
                        }
                    } else if profile.is_some() {
                        ui.colored_label(
                            p.warning,
                            "Missing character ID. Refresh your profile to open the editor.",
                        );
                    }
                    if ui.button("Copy BBCode").clicked() {
                        ui.ctx().copy_text(code.clone());
                        self.copied = Some(code.clone());
                    }
                    if self.copied.as_ref() == Some(&code) {
                        ui.colored_label(p.success, "Copied to clipboard");
                    }
                });
                ui.collapsing("Check generated fields", |ui| {
                    render_fpm_detection_report(ui, &parse_fpm_metadata(&code), p);
                });
            }
            Err(e) => {
                ui.colored_label(p.warning, e);
            }
        }
        ui.separator();
        if let Some(name) = &self.owner {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Live profile");
                if ui.button("Refresh my profile").clicked() {
                    actions.push(ModalAction::FetchProfile(name.clone()));
                }
            });
            if let Some(profile) = profile {
                let meta = parse_fpm_metadata(&profile.description);
                match meta.records_found {
                    0 => {
                        ui.small("No metadata record found on the loaded profile.");
                    }
                    1 if self.draft == self.source
                        && meta.diagnostics.iter().all(|d| d.accepted) =>
                    {
                        ui.colored_label(p.success, "The loaded profile matches your draft.");
                    }
                    1 if meta.diagnostics.iter().any(|d| !d.accepted) => {
                        ui.colored_label(p.warning,"Some profile values were skipped. Inspect them before replacing your old tag.");
                    }
                    1 => {
                        ui.small("The loaded profile has different values from your draft.");
                    }
                    n => {
                        ui.colored_label(p.warning,format!("Found {n} records. Replace them with a single record to avoid conflicting values."));
                    }
                }
                ui.collapsing("Inspect profile values", |ui| {
                    render_fpm_detection_report(ui, &meta, p);
                });
            }
        }
        ui.collapsing("Test other BBCode", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.test_snippet)
                    .hint_text("Paste a metadata record to inspect it")
                    .desired_rows(2)
                    .desired_width(ui.available_width()),
            );
            if !self.test_snippet.trim().is_empty() {
                render_fpm_detection_report(ui, &parse_fpm_metadata(&self.test_snippet), p);
            }
        });
    }
    fn summary(&mut self, ui: &mut Ui, p: &ThemePalette) {
        let d = &self.draft;
        let fields = [
            (0, "Portrait", !d.avatar_url.trim().is_empty()),
            (0, "Name color", d.namecolor.is_some()),
            (0, "Time zone", d.include_timezone),
            (1, "Height image", !d.feather_height_img.trim().is_empty()),
            (1, "Front view", !d.feather_penis_img.trim().is_empty()),
            (1, "Side view", !d.feather_penis_side_img.trim().is_empty()),
            (2, "Sizes", !d.feather_sizes.is_empty()),
            (2, "Volume", !d.feather_cum_vol.trim().is_empty()),
            (2, "Foot length", !d.feather_foot_len.trim().is_empty()),
            (2, "Skin color", d.include_skin_color),
            (2, "Toenail color", d.include_nail_color),
        ];
        if fields.iter().any(|f| f.2) {
            ui.horizontal_wrapped(|ui| {
                ui.small("Included fields");
                for (step, label, selected) in fields {
                    if selected
                        && ui
                            .add(egui::Button::new(label).fill(p.input_bg).corner_radius(8.))
                            .on_hover_text("Edit this section")
                            .clicked()
                    {
                        self.step = step;
                    }
                }
            });
        }
    }

    pub(super) fn generated(&self) -> Result<String, String> {
        if self.draft.include_timezone && self.draft.timezone.trim().is_empty() {
            return Err("Enter a time zone in Chat profile or uncheck Include.".into());
        }
        generate_fpm1_record(&self.draft)
    }
}
