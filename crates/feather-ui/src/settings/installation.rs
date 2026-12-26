//! Windows-only Installation section inside Feather Settings.
//! Shows edition, install status, active file locations, Windows tidbits,
//! and lets users launch the setup flow if they previously dismissed it.

use crate::fonts::bold_font_family;
use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Stroke, Vec2};
use fchat_storage::GeneralSettings;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct WindowsInstallInfo {
    pub is_portable_build: bool,
    pub is_portable_folder_mode: bool,
    pub current_exe: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub custom_data_dir: Option<PathBuf>,
    pub installed_exe: Option<PathBuf>,
    pub is_running_installed: bool,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub ask_after_timestamp: Option<i64>,
    pub has_ffmpeg_sidecar: bool,
    pub has_ffmpeg_license: bool,
    pub launch_error: Option<String>,
}

impl WindowsInstallInfo {
    pub fn collect() -> Self {
        let current_exe = std::env::current_exe().ok();
        let has_ffmpeg_sidecar = current_exe
            .as_ref()
            .is_some_and(|p| p.with_file_name("feather-ffmpeg.exe").is_file());
        let has_ffmpeg_license = current_exe
            .as_ref()
            .is_some_and(|p| p.with_file_name("feather-ffmpeg-LICENSE.txt").is_file());

        #[cfg(not(feature = "portable"))]
        let snap = crate::windows_setup::snapshot();

        #[cfg(feature = "portable")]
        let (
            custom_data_dir,
            installed_exe,
            is_running_installed,
            start_menu_shortcut,
            desktop_shortcut,
            ask_after_timestamp,
        ) = (None, None, false, false, false, None);

        #[cfg(not(feature = "portable"))]
        let (
            custom_data_dir,
            installed_exe,
            is_running_installed,
            start_menu_shortcut,
            desktop_shortcut,
            ask_after_timestamp,
        ) = (
            snap.custom_data_dir,
            snap.installed_exe,
            snap.is_running_installed,
            snap.start_menu_shortcut,
            snap.desktop_shortcut,
            snap.ask_after_timestamp,
        );

        Self {
            is_portable_build: cfg!(feature = "portable"),
            is_portable_folder_mode: fchat_storage::existing_portable_dir().is_some(),
            current_exe,
            data_dir: fchat_storage::default_data_dir(),
            custom_data_dir,
            installed_exe,
            is_running_installed,
            start_menu_shortcut,
            desktop_shortcut,
            ask_after_timestamp,
            has_ffmpeg_sidecar,
            has_ffmpeg_license,
            launch_error: None,
        }
    }

    pub fn can_install_now(&self) -> bool {
        !self.is_portable_build
            && !self.is_portable_folder_mode
            && self.installed_exe.is_none()
    }
}

fn section_card(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .family(bold_font_family())
                    .size(13.5)
                    .color(palette.text_primary),
            );
            ui.add_space(6.0);
            body(ui);
        });
}

fn path_row(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    label: &str,
    subtitle: Option<&str>,
    display_path: &Path,
    open_target: PathBuf,
    actions: &mut Vec<ModalAction>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).strong().color(palette.text_primary));
        if let Some(sub) = subtitle {
            ui.label(RichText::new(format!("({sub})")).small().color(palette.text_muted));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Open Folder").clicked() {
                actions.push(ModalAction::OpenPath(open_target));
            }
        });
    });
    let text = display_path.display().to_string();
    ui.add(
        egui::Label::new(RichText::new(&text).monospace().small().color(palette.text_muted))
            .truncate(),
    )
    .on_hover_text(text);
}

fn format_reminder_date(ts: i64) -> Option<String> {
    let now = chrono::Utc::now().timestamp();
    if ts <= now {
        return None;
    }
    let dt = chrono::DateTime::from_timestamp(ts, 0)?;
    Some(dt.format("%Y-%m-%d").to_string())
}

pub fn render_installation_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    general: &GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    if modals.windows_install_info.is_none() {
        modals.windows_install_info = Some(WindowsInstallInfo::collect());
    }
    let backup_busy =
        modals.backup_in_progress || modals.export_in_progress || modals.auto_backup_in_progress;

    let mut refresh_requested = false;
    let info = modals.windows_install_info.as_ref().unwrap().clone();

    // ─── Status & Installation Card ────────────────────────────────────────
    section_card(ui, palette, "Installation Status", |ui| {
        let (status_label, status_color) = if info.is_portable_build {
            ("Feather Portable (standalone)", palette.accent)
        } else if info.is_running_installed {
            ("Installed for this Windows account", palette.success)
        } else if info.installed_exe.is_some() {
            ("Installed in another folder", palette.warning)
        } else if info.is_portable_folder_mode {
            ("Portable folder mode (feather-data)", palette.accent)
        } else {
            ("Not installed (running directly)", palette.text_muted)
        };

        ui.horizontal(|ui| {
            ui.label(RichText::new("Status:").color(palette.text_muted));
            ui.label(
                RichText::new(status_label)
                    .family(bold_font_family())
                    .color(status_color),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Refresh").clicked() {
                    refresh_requested = true;
                }
            });
        });

        ui.add_space(4.0);

        if info.is_portable_build {
            ui.label(
                RichText::new(
                    "This is the standalone portable build. It never prompts to install and keeps all data in a sibling feather-data folder.",
                )
                .small()
                .color(palette.text_muted),
            );
        } else if info.is_running_installed {
            let sm = if info.start_menu_shortcut {
                "Present"
            } else {
                "Missing"
            };
            let dt = if info.desktop_shortcut {
                "Present"
            } else {
                "Not created"
            };
            ui.label(
                RichText::new(format!("Start menu shortcut: {sm}  •  Desktop shortcut: {dt}"))
                    .small()
                    .color(palette.text_muted),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(
                    "To uninstall Feather, open Windows Settings → Installed apps. Your settings, chat logs, drafts, and backups will be kept.",
                )
                .small()
                .color(palette.text_muted),
            );
        } else if let Some(inst_exe) = &info.installed_exe {
            let inst_dir = inst_exe
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| inst_exe.clone());
            ui.label(
                RichText::new(
                    "Feather is already registered in Windows Installed apps at another location. Open it from the Start menu or uninstall the previous copy first.",
                )
                .small()
                .color(palette.text_muted),
            );
            ui.add_space(4.0);
            path_row(
                ui,
                palette,
                "Registered install folder",
                None,
                &inst_dir,
                inst_dir.clone(),
                actions,
            );
        } else if info.is_portable_folder_mode {
            ui.label(
                RichText::new(
                    "A feather-data folder was found beside Feather.exe, so Feather is running in portable mode and skips installation.",
                )
                .small()
                .color(palette.text_muted),
            );
        } else if info.can_install_now() {
            ui.label(
                RichText::new(
                    "Install Feather to add it to your Start menu and Windows Installed apps, with options for a custom install drive, custom data folder, and desktop shortcut.",
                )
                .small()
                .color(palette.text_muted),
            );
            if let Some(date) = info.ask_after_timestamp.and_then(format_reminder_date) {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "Install prompt was dismissed — next automatic reminder on {date}."
                    ))
                    .small()
                    .color(palette.text_muted),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let btn = egui::Button::new(
                    RichText::new("Install Feather…")
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(palette.accent)
                .min_size(Vec2::new(144.0, 30.0));
                if ui.add_enabled(!backup_busy, btn).clicked() {
                    actions.push(ModalAction::LaunchWindowsInstaller);
                }
                if backup_busy {
                    ui.label(
                        RichText::new("Wait for the active backup to finish first.")
                            .small()
                            .color(palette.warning),
                    );
                } else {
                    ui.label(
                        RichText::new("Saves settings, disconnects, and opens the setup window.")
                            .small()
                            .color(palette.text_muted),
                    );
                }
            });
            if let Some(err) = &info.launch_error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).small().color(palette.danger));
            }
        }
    });

    ui.add_space(8.0);

    // ─── Storage & File Locations Card ─────────────────────────────────────
    section_card(ui, palette, "File Locations", |ui| {
        if let Some(exe) = &info.current_exe {
            let parent = exe
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| exe.clone());
            path_row(
                ui,
                palette,
                "Program executable",
                None,
                exe,
                parent,
                actions,
            );
            ui.add_space(6.0);
        }

        let data_origin = if info.is_portable_build || info.is_portable_folder_mode {
            "Portable feather-data"
        } else if info.custom_data_dir.is_some() {
            "Custom setup folder"
        } else {
            "Default Windows AppData"
        };
        path_row(
            ui,
            palette,
            "Data folder",
            Some(data_origin),
            &info.data_dir,
            info.data_dir.clone(),
            actions,
        );

        ui.add_space(6.0);

        let (logs_path, logs_origin) = match &general.custom_log_dir {
            Some(custom) => (custom.clone(), "Custom log folder"),
            None => (info.data_dir.join("logs"), "Inside data folder"),
        };
        let logs_open = if logs_path.exists() {
            logs_path.clone()
        } else {
            info.data_dir.clone()
        };
        path_row(
            ui,
            palette,
            "Chat logs",
            Some(logs_origin),
            &logs_path,
            logs_open,
            actions,
        );
    });

    ui.add_space(8.0);

    // ─── Windows Tidbits Card ──────────────────────────────────────────────
    section_card(ui, palette, "Windows Details", |ui| {
        let (ffmpeg_text, ffmpeg_color) = if info.is_portable_build {
            (
                "Embedded inside Feather-Portable.exe (extracted temporarily on playback).",
                palette.text_primary,
            )
        } else if info.has_ffmpeg_sidecar && info.has_ffmpeg_license {
            (
                "Bundled beside Feather.exe (video playback ready).",
                palette.text_primary,
            )
        } else {
            (
                "FFmpeg helper or license missing beside Feather.exe — extract the full Windows ZIP for video playback.",
                palette.warning,
            )
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Video helper (FFmpeg):").strong());
            ui.label(RichText::new(ffmpeg_text).color(ffmpeg_color));
        });

        let update_text = if info.is_portable_build {
            "Updates stay on the standalone Portable EXE channel."
        } else {
            "Updates download the standard Windows ZIP release."
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Update channel:").strong());
            ui.label(RichText::new(update_text).color(palette.text_muted));
        });

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Saved passwords:").strong());
            ui.label(
                RichText::new(
                    "Stored in Windows Credential Manager for your current Windows account.",
                )
                .color(palette.text_muted),
            );
        });
    });

    if refresh_requested {
        modals.windows_install_info = Some(WindowsInstallInfo::collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_install_only_for_uninstalled_regular_build() {
        let mut info = WindowsInstallInfo {
            is_portable_build: false,
            is_portable_folder_mode: false,
            current_exe: Some(PathBuf::from(r"C:\Downloads\Feather.exe")),
            data_dir: PathBuf::from(r"C:\Users\Test\AppData\Roaming\feather"),
            custom_data_dir: None,
            installed_exe: None,
            is_running_installed: false,
            start_menu_shortcut: false,
            desktop_shortcut: false,
            ask_after_timestamp: None,
            has_ffmpeg_sidecar: true,
            has_ffmpeg_license: true,
            launch_error: None,
        };
        assert!(info.can_install_now());

        info.is_portable_build = true;
        assert!(!info.can_install_now());

        info.is_portable_build = false;
        info.is_portable_folder_mode = true;
        assert!(!info.can_install_now());

        info.is_portable_folder_mode = false;
        info.installed_exe = Some(PathBuf::from(
            r"C:\Users\Test\AppData\Local\Programs\Feather\Feather.exe",
        ));
        assert!(!info.can_install_now());
    }

    #[test]
    fn formats_future_reminder_dates_only() {
        let past = chrono::Utc::now().timestamp() - 60;
        assert!(format_reminder_date(past).is_none());
        let future = chrono::Utc::now().timestamp() + 86_400 * 10;
        let formatted = format_reminder_date(future).unwrap();
        assert_eq!(formatted.len(), 10);
        assert_eq!(&formatted[4..5], "-");
        assert_eq!(&formatted[7..8], "-");
    }
}
