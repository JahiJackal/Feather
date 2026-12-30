use super::*;

pub(super) fn render_auto_backup_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let default_dir = default_data_dir().join("backups");
    let effective_dir = general
        .auto_backup
        .backup_dir
        .clone()
        .unwrap_or_else(|| default_dir.clone());

    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(6.0)
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::same(10),
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Automated Backup Schedule")
                    .strong()
                    .color(palette.text_primary),
            );
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Backup frequency:");
                egui::ComboBox::from_id_salt("auto_backup_freq_combo")
                    .selected_text(general.auto_backup.frequency.label())
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        for &freq in AutoBackupFrequency::ALL {
                            ui.selectable_value(
                                &mut general.auto_backup.frequency,
                                freq,
                                freq.label(),
                            );
                        }
                    });
                ui.add_space(12.0);
                ui.label("Keep last:");
                ui.add(
                    egui::DragValue::new(&mut general.auto_backup.max_backups_to_keep)
                        .range(1..=50)
                        .suffix(" backups"),
                );
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Backup folder:");
                ui.label(
                    RichText::new(effective_dir.to_string_lossy().as_ref())
                        .small()
                        .color(palette.accent_hover),
                );
            });
            ui.horizontal(|ui| {
                if ui.small_button("📂 Choose Folder...").clicked() {
                    actions.push(ModalAction::PickAutoBackupDir);
                }
                if general.auto_backup.backup_dir.is_some()
                    && ui.small_button("Reset to Default").clicked()
                {
                    general.auto_backup.backup_dir = None;
                    actions.push(ModalAction::RefreshBackupInventory);
                }
                if ui.small_button("🗂 Open Folder").clicked() {
                    let _ = std::fs::create_dir_all(&effective_dir);
                    actions.push(ModalAction::OpenUrl(
                        effective_dir.to_string_lossy().into_owned(),
                    ));
                }
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Include:").small().color(palette.text_muted));
                ui.checkbox(
                    &mut general.auto_backup.include_general_settings,
                    "General Settings",
                );
                ui.checkbox(&mut general.auto_backup.include_logs, "Chat Logs");
                ui.checkbox(&mut general.auto_backup.include_drafts, "Unsent drafts");
                ui.checkbox(
                    &mut general.auto_backup.include_character_settings,
                    "Character Settings",
                );
            });
        });

    ui.add_space(6.0);

    // Status + Manual "Back Up Now" bar
    egui::Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(6.0)
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::symmetric(10, 8),
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let last_str = general
                        .auto_backup
                        .last_backup_unix
                        .map(format_unix_local)
                        .unwrap_or_else(|| "Never".to_string());
                    ui.label(
                        RichText::new(format!("Last automatic backup: {last_str}"))
                            .small()
                            .color(palette.text_primary),
                    );
                    let next_str = match (
                        general.auto_backup.frequency.interval_secs(),
                        general.auto_backup.last_backup_unix,
                    ) {
                        (None, _) => "Disabled".to_string(),
                        (Some(_), None) => "Will run shortly while app is open".to_string(),
                        (Some(secs), Some(last)) => {
                            let next_ts = last.saturating_add(secs);
                            if next_ts <= chrono::Utc::now().timestamp() {
                                "Due now".to_string()
                            } else {
                                format_unix_local(next_ts)
                            }
                        }
                    };
                    ui.label(
                        RichText::new(format!("Next scheduled backup: {next_str}"))
                            .small()
                            .color(palette.text_muted),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if modals.auto_backup_in_progress {
                        ui.spinner();
                        ui.label(RichText::new("Backing up...").small());
                    } else if ui
                        .add(
                            egui::Button::new(
                                RichText::new("⏱ Back Up Now")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.accent)
                            .min_size(Vec2::new(125.0, 28.0)),
                        )
                        .clicked()
                    {
                        actions.push(ModalAction::RunAutoBackupNow);
                    }
                });
            });

            if let Some((msg, is_err)) = &modals.auto_backup_status {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).small().color(if *is_err {
                    palette.danger
                } else {
                    palette.success
                }));
            }
        });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "Backups in Folder ({}):",
                modals.existing_backups.len()
            ))
            .strong(),
        );
        if ui.small_button("🔄 Refresh").clicked() {
            actions.push(ModalAction::RefreshBackupInventory);
        }
    });

    ScrollArea::vertical()
        .id_salt("auto_backup_list")
        .max_height(165.0)
        .show(ui, |ui| {
            if modals.existing_backups.is_empty() {
                ui.label(
                    RichText::new(
                        "No backups in this folder yet. Click 'Back Up Now' or enable a schedule above.",
                    )
                    .small()
                    .family(crate::fonts::italic_font_family())
                    .color(palette.text_muted),
                );
            }
            for entry in modals.existing_backups.clone() {
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(5.0)
                    .inner_margin(crate::theme::density_margin(
                        ui.ctx(),
                        egui::Margin::symmetric(8, 5),
                    ))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&entry.filename)
                                        .small()
                                        .strong()
                                        .color(palette.text_primary),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} • {}",
                                        format_unix_local(entry.modified_unix),
                                        format_bytes(entry.size_bytes)
                                    ))
                                    .small()
                                    .color(palette.text_muted),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("📥 Inspect & Restore").clicked() {
                                        modals.backup_tab = 1;
                                        modals.backup_path_input =
                                            entry.path.to_string_lossy().into_owned();
                                        modals.backup_report = None;
                                        modals.backup_error = None;
                                        actions.push(ModalAction::InspectBackup(entry.path));
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(3.0);
            }
        });
}
