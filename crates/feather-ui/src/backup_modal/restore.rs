use super::*;

pub(super) fn render_import_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    ui.label(
        RichText::new(
            "Choose a Feather, Horizon or F-Chat RS backup ZIP. Logs go to your current log folder. Log out of the characters whose history you’re restoring.",
        )
        .small()
        .color(palette.text_muted),
    );
    ui.add_space(6.0);

    // Size the buttons first so the path uses exactly the remaining width.
    crate::modals::surface::right_to_left_row(ui, |ui| {
        if ui
            .add_enabled(
                !modals.backup_in_progress && !modals.backup_path_input.trim().is_empty(),
                egui::Button::new("Inspect"),
            )
            .clicked()
        {
            let p = PathBuf::from(modals.backup_path_input.trim());
            actions.push(ModalAction::InspectBackup(p));
        }
        if ui
            .add_enabled(
                !modals.backup_in_progress,
                egui::Button::new("📂 Browse..."),
            )
            .clicked()
        {
            actions.push(ModalAction::PickBackupFile);
        }
        ui.add_enabled(
            !modals.backup_in_progress,
            egui::TextEdit::singleline(&mut modals.backup_path_input)
                .hint_text("/path/to/feather-backup.zip or horizon-export.zip")
                .desired_width(f32::INFINITY),
        );
    });

    if let Some(err) = &modals.backup_error {
        ui.add_space(6.0);
        ui.colored_label(palette.danger, err);
    }

    if modals.backup_in_progress {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Importing backup archive...");
        });
        return;
    }

    if let Some(rep) = &modals.backup_report {
        ui.add_space(8.0);
        let (title, color) = if rep.warnings.is_empty() {
            ("✓ Backup Import Complete!", palette.success)
        } else {
            ("Import finished with warnings", palette.warning)
        };
        egui::Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, color))
            .inner_margin(crate::theme::density_margin(
                ui.ctx(),
                egui::Margin::same(10),
            ))
            .corner_radius(6.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(title).strong().color(color));
                ui.label(format!("Characters imported: {}", rep.characters_imported));
                ui.label(format!(
                    "Log conversations imported: {} ({} total messages)",
                    rep.log_conversations_imported, rep.log_messages_imported
                ));
                ui.label(format!(
                    "Character settings files imported: {}",
                    rep.settings_updated
                ));
                if rep.drafts_imported > 0 {
                    ui.label(format!("Recovered {} unsent drafts.", rep.drafts_imported));
                }
                if rep.general_settings_imported {
                    ui.label("General / global settings updated.");
                }
                if !rep.warnings.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Warnings ({}):", rep.warnings.len()))
                            .small()
                            .color(palette.warning),
                    );
                    for w in rep.warnings.iter().take(5) {
                        ui.label(RichText::new(w).small().color(palette.text_muted));
                    }
                    if rep.warnings.len() > 5 {
                        ui.collapsing("Show remaining warnings", |ui| {
                            for w in &rep.warnings[5..] {
                                ui.label(RichText::new(w).small().color(palette.text_muted));
                            }
                        });
                    }
                }
                ui.add_space(6.0);
                if ui.button("📜 Open Log Viewer").clicked() {
                    modals.character.log_viewer.reset_selection();
                    modals.character.active = ActiveModal::LogViewer;
                }
            });
    }

    if let (Some(insp), Some(opts)) = (&modals.backup_inspection, &mut modals.backup_options) {
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(6.0)
            .inner_margin(crate::theme::density_margin(
                ui.ctx(),
                egui::Margin::symmetric(10, 8),
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let summary = if let Some(m) = &insp.manifest {
                    let source = if m.app == "feather" || m.app == "fchat-rs" {
                        "Feather Backup"
                    } else {
                        "Horizon Backup"
                    };
                    format!(
                        "{source} v{} • Created {} • {} files in archive",
                        m.version, m.created_at, insp.total_entries
                    )
                } else {
                    format!(
                        "Legacy Horizon Backup (no manifest) • {} files in archive",
                        insp.total_entries
                    )
                };
                ui.label(
                    RichText::new(summary)
                        .small()
                        .strong()
                        .color(palette.accent_hover),
                );
            });

        ui.add_space(6.0);
        ui.label(RichText::new("Data Categories to Import:").strong());
        ui.horizontal_wrapped(|ui| {
            if insp.has_general_settings || insp.has_global_char_settings {
                ui.checkbox(
                    &mut opts.include_general_settings,
                    "General / Global Settings",
                );
            }
            if insp.characters.iter().any(|c| c.has_drafts) {
                ui.checkbox(&mut opts.include_drafts, "Unsent drafts")
                    .on_hover_text(
                        "Existing drafts take priority. Imported text will be waiting in its chat.",
                    );
            }
            if insp.characters.iter().any(|c| c.has_logs) {
                ui.checkbox(&mut opts.include_logs, "Chat Logs");
            }
            if insp.characters.iter().any(|c| c.has_pinned) {
                ui.checkbox(&mut opts.include_pinned, "Pinned Channels & PMs");
            }
            if insp.characters.iter().any(|c| c.has_ads) {
                ui.checkbox(&mut opts.include_ads, "Ads and saved campaigns");
            }
            if insp.characters.iter().any(|c| c.has_eicons) {
                ui.checkbox(&mut opts.include_eicons, "Favorite EIcons");
            }
            if insp.characters.iter().any(|c| c.has_recents) {
                ui.checkbox(&mut opts.include_recents, "Recent Conversations");
            }
            if insp.characters.iter().any(|c| c.has_hidden) {
                ui.checkbox(&mut opts.include_hidden, "Hidden Users");
            }
            if insp.characters.iter().any(|c| c.has_settings) {
                ui.checkbox(
                    &mut opts.include_character_settings,
                    "Character Settings & Groups",
                );
            }
        });

        if opts.include_logs {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Existing logs:")
                        .small()
                        .color(palette.text_muted),
                );
                ui.radio_value(
                    &mut opts.merge_logs,
                    true,
                    "Merge & deduplicate chronologically (Recommended)",
                );
                ui.radio_value(&mut opts.merge_logs, false, "Overwrite existing");
            });
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Characters ({}):", insp.characters.len())).strong());
            if ui.small_button("Select All").clicked() {
                opts.selected_characters = insp.characters.iter().map(|c| c.name.clone()).collect();
            }
            if ui.small_button("Select None").clicked() {
                opts.selected_characters.clear();
            }
        });

        ScrollArea::vertical()
            .id_salt("backup_import_chars")
            .max_height(165.0)
            .show(ui, |ui| {
                for ch in &insp.characters {
                    let mut sel = opts.selected_characters.contains(&ch.name);
                    ui.horizontal(|ui| {
                        if ui
                            .checkbox(&mut sel, RichText::new(&ch.name).strong())
                            .changed()
                        {
                            if sel {
                                opts.selected_characters.insert(ch.name.clone());
                            } else {
                                opts.selected_characters.remove(&ch.name);
                            }
                        }
                        let mut badges = Vec::new();
                        if ch.has_logs {
                            badges.push(format!("Logs ({})", ch.log_file_count));
                        }
                        if ch.has_pinned {
                            badges.push("Pinned".into());
                        }
                        if ch.has_ads {
                            badges.push("Ads".into());
                        }
                        if ch.has_eicons {
                            badges.push("EIcons".into());
                        }
                        if ch.has_drafts {
                            badges.push("Drafts".into());
                        }
                        if ch.has_settings {
                            badges.push("Settings".into());
                        }
                        ui.label(
                            RichText::new(badges.join(" • "))
                                .small()
                                .color(palette.text_muted),
                        );
                    });
                }
            });

        ui.add_space(4.0);
        ui.separator();
        let can_run = !opts.selected_characters.is_empty() || opts.include_general_settings;
        if ui
            .add_enabled(
                can_run,
                egui::Button::new(
                    RichText::new("📥 Start Import")
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(palette.accent)
                .min_size(Vec2::new(140.0, 30.0)),
            )
            .clicked()
        {
            actions.push(ModalAction::RunBackupImport {
                path: insp.zip_path.clone(),
                options: opts.clone(),
            });
        }
    }
}
