use super::*;
use crate::icons::{paint_icon, IconKind};
use egui::{vec2, Ui};
use fchat_storage::{BackupImportReport, HorizonSource};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct HorizonImport {
    pub sources: Vec<Arc<HorizonSource>>,
    pub selected: usize,
    pub scanning: bool,
    pub welcome: bool,
    pub progress: Option<usize>,
    pub error: Option<String>,
    pub report: Option<BackupImportReport>,
}

impl HorizonImport {
    pub fn dismiss(&mut self) {
        self.welcome = false;
        if !self.running() && !self.scanning {
            *self = Self::default();
        }
    }

    pub fn running(&self) -> bool {
        self.progress.is_some()
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        p: &ThemePalette,
        actions: &mut Vec<ModalAction>,
        busy: bool,
    ) -> bool {
        ui.spacing_mut().button_padding = vec2(12., 7.);
        ui.spacing_mut().item_spacing.y = 9.;
        if self.scanning {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Looking for Horizon data on this computer…");
            });
            return false;
        }
        if let Some(report) = &self.report {
            let complete = report.warnings.is_empty();
            title(
                ui,
                if complete {
                    "Import complete"
                } else {
                    "Import finished with warnings"
                },
            );
            stats(
                ui,
                p,
                report.characters_imported,
                report.log_conversations_imported,
                &report.log_messages_imported.to_string(),
                "New messages",
            );
            if report.drafts_imported > 0 {
                ui.label(format!(
                    "Recovered {} unsent drafts. Open the matching chats to continue writing.",
                    report.drafts_imported
                ));
            }
            if report.settings_updated > 0 {
                ui.label(format!(
                    "Copied {} character settings and draft files.",
                    report.settings_updated
                ));
            }
            if report.general_settings_imported {
                ui.label("Your supported Horizon preferences are now in use.");
            }
            if self.welcome {
                ui.label("Sign in with your F-List password to continue. You can also open Logs before signing in.");
            } else {
                ui.label("Open Logs to browse your history, or sign in to see your characters’ settings.");
            }
            if !complete {
                ui.colored_label(
                    p.warning,
                    "Some items need attention. You can fix the issues below and import again.",
                );
                ScrollArea::vertical()
                    .id_salt("import_warnings")
                    .max_height(85.)
                    .show(ui, |ui| {
                        for message in &report.warnings {
                            ui.small(message);
                        }
                    });
            }
            let mut close = false;
            ui.horizontal_wrapped(|ui| {
                close = primary(
                    ui,
                    p,
                    if self.welcome {
                        "Continue to sign in"
                    } else {
                        "Done"
                    },
                    true,
                );
                if ui.button("Scan again").clicked() {
                    actions.push(ModalAction::ScanHorizon);
                }
            });
            return close;
        }
        if let Some(done) = self.progress {
            title(ui, "Copying your Horizon data");
            let total = self.sources[self.selected].file_count().max(1);
            ui.add(
                egui::ProgressBar::new(done as f32 / total as f32)
                    .show_percentage()
                    .animate(true),
            );
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("{done} of {total} files checked"));
            });
            ui.label("Large histories may take a few minutes. Keep Feather open until the import finishes.");
            return false;
        }
        if let Some(err) = &self.error {
            ui.colored_label(p.danger, err);
        }
        let mut close = false;
        if self.sources.is_empty() {
            title(ui, "Bring your Horizon data into Feather");
            ui.label("We couldn’t find Horizon data in the usual folders. If you use a portable copy or moved your chats, you can point Feather to them.");
            ui.group(|ui|{
                ui.strong("Choose the folder that contains your characters");
                ui.label("Horizon  →  data  →  Your character  →  logs");
                ui.small("Choose data, one level above your character folders. For a portable install you can also choose horizon-data.");
            });
            ui.horizontal_wrapped(|ui| {
                if primary(ui, p, "Choose Horizon folder", true) {
                    actions.push(ModalAction::PickHorizonFolder);
                }
                if ui.button("Scan again").clicked() {
                    actions.push(ModalAction::ScanHorizon);
                }
            });
            ui.small("Already exported your data? Open Restore ZIP in Manage Data.");
            return self.welcome && ui.button("Not now").clicked();
        }
        title(ui, "We found your Horizon data");
        if self.sources.len() > 1 {
            let selected = &mut self.selected;
            egui::ComboBox::from_label("Horizon folder")
                .selected_text(self.sources[*selected].data_dir.display().to_string())
                .show_ui(ui, |ui| {
                    for (i, s) in self.sources.iter().enumerate() {
                        if ui
                            .selectable_value(selected, i, s.data_dir.display().to_string())
                            .changed()
                        {
                            self.error = None;
                        }
                    }
                });
        }
        let src = &self.sources[self.selected];
        stats(
            ui,
            p,
            src.characters.len(),
            src.conversations(),
            &format_bytes(src.log_bytes),
            "Chat history",
        );
        if !src.characters.is_empty() {
            let names = src
                .characters
                .iter()
                .take(3)
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let extra = src.characters.len().saturating_sub(3);
            ui.collapsing(
                if extra > 0 {
                    format!("{names} and {extra} more")
                } else {
                    names
                },
                |ui| {
                    for c in &src.characters {
                        ui.label(&c.name);
                    }
                },
            );
        }
        if src.characters.is_empty() {
            ui.colored_label(p.warning, "Only preferences were found. If you expected chats here, choose the folder containing your characters below.");
        } else {
            ui.label("Feather will copy chat history, drafts, pins, eicons, ads and supported preferences for every character listed. Existing chats will be merged.");
        }
        ui.label("Close Horizon first. Your original files stay in place. You’ll enter your F-List password when you sign in.");
        for warning in &src.warnings {
            ui.colored_label(p.warning, warning);
        }
        if busy {
            ui.small("Please wait for the current backup to finish.");
        }
        ui.horizontal_wrapped(|ui| {
            if primary(ui, p, "Import from Horizon", !busy) {
                actions.push(ModalAction::ImportHorizon);
            }
            if self.welcome && ui.button("Not now").clicked() {
                close = true;
            }
        });
        if self.welcome {
            ui.small("You can always import later from Manage Data → From Horizon.");
        }
        ui.horizontal_wrapped(|ui| {
            if ui.link("Choose another folder").clicked() {
                actions.push(ModalAction::PickHorizonFolder);
            }
            if ui.link("Scan again").clicked() {
                actions.push(ModalAction::ScanHorizon);
            }
        });
        ui.small(src.data_dir.display().to_string());
        close
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(21.).strong());
}

fn primary(ui: &mut Ui, p: &ThemePalette, text: &str, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
            .fill(p.accent)
            .min_size(vec2(165., 34.))
            .corner_radius(6.),
    )
    .clicked()
}

fn stats(ui: &mut Ui, p: &ThemePalette, chars: usize, logs: usize, last: &str, caption: &str) {
    let items = [
        (IconKind::User, chars.to_string(), "Characters"),
        (IconKind::ScrollLogs, logs.to_string(), "Conversations"),
        (IconKind::ImportBox, last.to_owned(), caption),
    ];
    ui.columns(3, |cols| {
        for (col, (icon, value, label)) in cols.iter_mut().zip(items) {
            egui::Frame::new()
                .fill(p.sidebar_bg)
                .corner_radius(7.)
                .inner_margin(9.)
                .show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.;
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(19., 19.), egui::Sense::hover());
                        paint_icon(ui.painter(), rect.center(), 18., icon, p.accent_hover);
                        ui.label(RichText::new(value).strong().size(17.));
                    });
                    ui.small(label);
                });
        }
    });
}
