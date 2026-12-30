use super::*;

pub(super) fn render_export_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(
                "Create a compressed .zip backup of your settings, character data, and chat logs.",
            )
            .small()
            .color(palette.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("🔄 Refresh").clicked() {
                actions.push(ModalAction::RefreshBackupInventory);
            }
        });
    });
    ui.add_space(6.0);

    if modals.export_in_progress {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Exporting backup archive...");
        });
        return;
    }

    if let Some(err) = &modals.export_error {
        ui.colored_label(palette.danger, err);
        ui.add_space(4.0);
    }

    if let Some(rep) = &modals.export_report {
        egui::Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, palette.success))
            .inner_margin(crate::theme::density_margin(
                ui.ctx(),
                egui::Margin::same(10),
            ))
            .corner_radius(6.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("✓ Backup Export Complete!")
                        .strong()
                        .color(palette.success),
                );
                ui.label(
                    RichText::new(format!("Saved to: {}", rep.zip_path.display()))
                        .small()
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(format!(
                        "{} characters • {} log conversations • {} files ({})",
                        rep.characters_exported,
                        rep.log_files_exported,
                        rep.total_files,
                        format_bytes(rep.archive_bytes)
                    ))
                    .small()
                    .color(palette.text_muted),
                );
            });
        ui.add_space(6.0);
    }

    let Some(inv) = modals.local_backup_inventory.clone() else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Scanning local Feather data...");
        });
        return;
    };

    let opts = modals
        .export_options
        .get_or_insert_with(|| BackupExportOptions::all_from_inventory(&inv));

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
            ui.label(
                RichText::new(format!(
                    "Local Data Found: {} character(s) • {} log conversation(s) • {} total logs",
                    inv.characters.len(),
                    inv.total_log_files,
                    format_bytes(inv.total_log_bytes)
                ))
                .small()
                .strong()
                .color(palette.accent_hover),
            );
        });

    ui.add_space(6.0);
    ui.label(RichText::new("What to Include:").strong());
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut opts.include_general_settings, "General & App Settings");
        ui.checkbox(&mut opts.include_logs, "Chat Logs");
        ui.checkbox(&mut opts.include_drafts, "Unsent drafts");
        ui.checkbox(
            &mut opts.include_character_settings,
            "Character Settings (Pinned, Ads, EIcons, Groups)",
        );
    });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Characters ({}):", inv.characters.len())).strong());
        if ui.small_button("Select All").clicked() {
            opts.selected_characters = inv.characters.iter().map(|c| c.name.clone()).collect();
        }
        if ui.small_button("Select None").clicked() {
            opts.selected_characters.clear();
        }
    });

    ScrollArea::vertical()
        .id_salt("backup_export_chars")
        .max_height(190.0)
        .show(ui, |ui| {
            if inv.characters.is_empty() {
                ui.label(
                    RichText::new("No local character data found yet.")
                        .small()
                        .family(crate::fonts::italic_font_family())
                        .color(palette.text_muted),
                );
            }
            for ch in &inv.characters {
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
                    if ch.log_file_count > 0 {
                        badges.push(format!(
                            "{} logs ({})",
                            ch.log_file_count,
                            format_bytes(ch.log_bytes)
                        ));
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

    ui.add_space(6.0);
    ui.separator();
    let can_export = opts.include_general_settings
        || (!opts.selected_characters.is_empty()
            && (opts.include_logs || opts.include_drafts || opts.include_character_settings));
    if ui
        .add_enabled(
            can_export,
            egui::Button::new(
                RichText::new("📤 Export Backup (.zip)...")
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(palette.accent)
            .min_size(Vec2::new(190.0, 30.0)),
        )
        .clicked()
    {
        actions.push(ModalAction::PickExportBackupDest(opts.clone()));
    }
}
