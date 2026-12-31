//! Dedicated Import, Export & Automated Backup modal (`ActiveModal::ImportBackup`).

use crate::modals::show_centered_modal_tabs;
use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use chrono::{Local, TimeZone};
use egui::{Color32, RichText, ScrollArea, Stroke, Vec2};
use fchat_storage::{default_data_dir, AutoBackupFrequency, BackupExportOptions, GeneralSettings};
use std::path::PathBuf;

mod automatic;
mod export;
mod horizon;
mod restore;
pub(crate) use horizon::HorizonImport;

pub(crate) const SYNC_TAB: usize = 4;

impl ModalStates {
    pub(crate) fn importing_data(&self) -> bool {
        self.backup_in_progress || self.horizon.running()
    }
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn format_unix_local(ts: i64) -> String {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%b %-d, %Y at %H:%M").to_string())
        .unwrap_or_else(|| "Unknown".to_string())
}

pub fn show_backup_center_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    if !modals.backup_inventory_loaded {
        modals.backup_inventory_loaded = true;
        if !modals.horizon.scanning && !modals.horizon.running() && modals.horizon.report.is_none()
        {
            actions.push(ModalAction::ScanHorizon);
        }
        actions.push(ModalAction::RefreshBackupInventory);
    }
    let mut open = true;
    let mut close = false;
    let mut tab = modals.backup_tab;
    let welcome = modals.horizon.welcome;
    let running = modals.horizon.running();
    let mut content = |ui: &mut egui::Ui, index: usize, changed: bool| {
        if changed && matches!(index, 2 | 3) {
            actions.push(ModalAction::RefreshBackupInventory);
        }
        modals.backup_tab = index;
        let height = ui.available_height();
        ScrollArea::vertical()
            .id_salt(("backup_content", index))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 15.).max(180.));
                ui.spacing_mut().item_spacing.y = 7.;
                ui.add_space(4.);
                match index {
                    0 => {
                        let busy = modals.backup_in_progress
                            || modals.export_in_progress
                            || modals.auto_backup_in_progress;
                        close = modals.horizon.show(ui, palette, actions, busy);
                    }
                    1 => restore::render_import_tab(ui, modals, palette, actions),
                    2 => export::render_export_tab(ui, modals, palette, actions),
                    SYNC_TAB => crate::syncing::tab(ui),
                    _ => automatic::render_auto_backup_tab(ui, modals, general, palette, actions),
                }
            });
    };
    if welcome || running {
        show_centered_modal(
            ctx,
            "horizon_welcome",
            if welcome {
                "Welcome to Feather"
            } else {
                "Import from Horizon"
            },
            [625., 430.],
            palette,
            &mut open,
            |ui| content(ui, 0, false),
        );
    } else {
        show_centered_modal_tabs(
            ctx,
            "backup_center_modal",
            &[
                "From Horizon",
                "Restore ZIP",
                "Export ZIP",
                "Automatic",
                "Syncing",
            ],
            &mut tab,
            [780., 540.],
            palette,
            &mut open,
            content,
        );
    }
    if !open || close {
        modals.horizon.dismiss();
        modals.active = ActiveModal::None;
    }
}

#[cfg(test)]
mod tests;
