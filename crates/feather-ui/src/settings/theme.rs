//! Live theme editor. The first edit of a built-in creates a selectable copy.
use crate::modals::ModalAction;
use crate::theme::{
    custom::{active_name, hex, Field, GROUPS},
    ThemePalette,
};
use egui::{Color32, RichText, Ui};
use fchat_storage::{CustomTheme, GeneralSettings, ThemeKind};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct ThemeEditor {
    busy: bool,
    status: Option<Result<String, String>>,
    rename: Option<String>,
    deleting: bool,
    edits: BTreeMap<&'static str, String>,
    dragging: bool,
}

impl ThemeEditor {
    pub fn dragging_color(&mut self, ctx: &egui::Context) -> bool {
        self.dragging &= ctx.input(|i| i.pointer.primary_down());
        self.dragging
    }

    pub fn finished(&mut self, result: Option<Result<String, String>>) {
        self.busy = false;
        self.status = result;
    }

    pub fn imported(
        &mut self,
        settings: &mut GeneralSettings,
        result: Option<Result<CustomTheme, String>>,
    ) {
        let status = result.map(|res| {
            res.map(|theme| {
                self.clear_edits();
                let added = settings.add_theme(theme);
                format!("Imported and selected “{}”.", added.name)
            })
        });
        self.finished(status);
    }

    pub(super) fn clear_edits(&mut self) {
        self.edits.clear();
        self.rename = None;
        self.deleting = false;
        self.status = None;
    }

    fn selector(
        &mut self,
        ui: &mut Ui,
        settings: &mut GeneralSettings,
        actions: &mut Vec<ModalAction>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            egui::ComboBox::from_id_salt("theme_selector")
                .selected_text(active_name(settings))
                .width((ui.available_width() - 220.).clamp(160., 315.))
                .truncate()
                .show_ui(ui, |ui| {
                    for kind in ThemeKind::ALL {
                        let selected = settings.custom_theme().is_none() && kind == settings.theme;
                        if ui.selectable_label(selected, kind.label()).clicked() {
                            settings.select_builtin_theme(kind);
                            self.clear_edits();
                        }
                    }
                    if !settings.custom_themes.is_empty() {
                        ui.separator();
                        ui.small("My themes");
                        for i in 0..settings.custom_themes.len() {
                            if ui
                                .selectable_label(
                                    settings.active_custom_theme == Some(i),
                                    &settings.custom_themes[i].name,
                                )
                                .clicked()
                            {
                                settings.select_custom_theme(i);
                                self.clear_edits();
                            }
                        }
                    }
                });
            ui.add_enabled_ui(!self.busy, |ui| {
                if ui.button("Import JSON…").clicked() {
                    self.busy = true;
                    self.clear_edits();
                    actions.push(ModalAction::ImportTheme);
                }
                if ui
                    .button("Export JSON…")
                    .on_hover_text("Save only the selected theme and its colors")
                    .clicked()
                {
                    self.busy = true;
                    self.status = None;
                    actions.push(ModalAction::ExportTheme);
                }
            });
            if self.busy {
                ui.spinner();
            }
        });
        self.manage_copy(ui, settings);
    }

    fn manage_copy(&mut self, ui: &mut Ui, settings: &mut GeneralSettings) {
        if settings.custom_theme().is_none() {
            ui.small("Choose a swatch or enter a hex code. Your first edit saves a custom copy.");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            if self.deleting {
                ui.label("Delete this theme and return to its original colors?");
                if ui.button("Delete").clicked() {
                    settings.remove_active_theme();
                    self.clear_edits();
                }
                if ui.button("Cancel").clicked() {
                    self.deleting = false;
                }
            } else if let Some(name) = &mut self.rename {
                let response = ui.add(
                    egui::TextEdit::singleline(name)
                        .char_limit(CustomTheme::MAX_NAME_LEN)
                        .desired_width(180.),
                );
                if ui.button("Save name").clicked()
                    || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    let name = name.trim();
                    if name.is_empty() || name.chars().any(char::is_control) {
                        self.status = Some(Err("Enter a theme name.".into()));
                    } else if active_name(settings) != name && settings.theme_name_taken(name) {
                        self.status = Some(Err("That theme name is already in use.".into()));
                    } else {
                        settings.edit_theme().name = name.to_owned();
                        self.clear_edits();
                    }
                }
                if ui.button("Cancel").clicked() {
                    self.clear_edits();
                }
            } else {
                ui.small(format!("Based on {}", settings.theme.label()));
                if ui.small_button("Rename").clicked() {
                    self.rename = Some(active_name(settings).to_owned());
                }
                // Keep a readable way back even if an import sets text and surfaces alike.
                if ui
                    .add(
                        egui::Button::new(RichText::new("Use original").color(Color32::WHITE))
                            .small()
                            .fill(Color32::from_rgb(38, 62, 97))
                            .stroke(egui::Stroke::new(1.0_f32, Color32::WHITE)),
                    )
                    .on_hover_text("Switch back to the built-in theme and keep this copy")
                    .clicked()
                {
                    settings.select_builtin_theme(settings.theme);
                    self.clear_edits();
                }
                if ui.small_button("Delete…").clicked() {
                    self.deleting = true;
                }
            }
        });
    }

    fn color_row(
        &mut self,
        ui: &mut Ui,
        settings: &mut GeneralSettings,
        palette: ThemePalette,
        field: &'static Field,
    ) {
        let mut rgba = field.rgba(settings, palette);
        let original = field.color(ThemePalette::for_theme(settings.theme));
        let changed = field.color(palette) != original;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            let picker = if field.alpha {
                ui.color_edit_button_srgba_unmultiplied(&mut rgba)
            } else {
                let mut rgb = [rgba[0], rgba[1], rgba[2]];
                let response = ui.color_edit_button_srgb(&mut rgb);
                rgba[..3].copy_from_slice(&rgb);
                response
            };
            if picker.changed() {
                self.dragging = true;
                self.edits.remove(field.key);
                settings
                    .edit_theme()
                    .colors
                    .insert(field.key.to_owned(), rgba);
            }
            ui.label(RichText::new(field.label).size(12.));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(changed, egui::Button::new("↺").small())
                    .on_hover_text(format!("Restore {}", hex(original.to_srgba_unmultiplied())))
                    .clicked()
                {
                    settings.edit_theme().colors.remove(field.key);
                    self.edits.remove(field.key);
                }
                let mut code = self.edits.remove(field.key).unwrap_or_else(|| hex(rgba));
                let edit = ui
                    .add(
                        egui::TextEdit::singleline(&mut code)
                            .desired_width(80.)
                            .font(egui::FontId::monospace(12.))
                            .horizontal_align(egui::Align::LEFT),
                    )
                    .on_hover_text(if field.alpha {
                        "#RRGGBB or #RRGGBBAA with opacity"
                    } else {
                        "#RRGGBB"
                    });
                if edit.has_focus() {
                    self.edits.insert(field.key, code);
                } else if edit.lost_focus() && code != hex(rgba) {
                    match field.parse(&code) {
                        Ok(value) => {
                            settings
                                .edit_theme()
                                .colors
                                .insert(field.key.to_owned(), value);
                            self.status = None;
                        }
                        Err(err) => self.status = Some(Err(err)),
                    }
                }
            });
        });
    }
}

pub fn render(
    ui: &mut Ui,
    editor: &mut ThemeEditor,
    settings: &mut GeneralSettings,
    actions: &mut Vec<ModalAction>,
) {
    editor.selector(ui, settings, actions);
    let palette = ThemePalette::for_settings(settings);
    if let Some(status) = &editor.status {
        match status {
            Ok(message) => ui.colored_label(palette.success, message),
            Err(message) => ui.colored_label(palette.danger, message),
        };
    }
    preview(ui, palette);
    let column_count = if ui.available_width() >= 518. { 2 } else { 1 };
    ui.columns(column_count, |columns| {
        for (i, (title, fields)) in GROUPS.iter().enumerate() {
            let column = &mut columns[i % column_count];
            column.add_space(5.);
            column.label(RichText::new(*title).strong().size(13.));
            column.separator();
            for field in *fields {
                column.push_id(field.key, |ui| {
                    editor.color_row(ui, settings, palette, field)
                });
            }
        }
    });
}

fn preview(ui: &mut Ui, p: ThemePalette) {
    egui::Frame::new()
        .fill(p.body_bg)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(7.)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                ui.label(
                    RichText::new("12:04")
                        .small()
                        .background_color(p.timestamp_bg)
                        .color(p.timestamp_fg),
                );
                ui.label(RichText::new("Robin").strong().color(p.bookmark));
                ui.colored_label(p.text_primary, "How does this look?");
                ui.label(
                    RichText::new("Mention")
                        .background_color(p.highlight_bg)
                        .color(p.text_primary),
                );
            });
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 70.).max(40.);
                egui::Frame::new()
                    .fill(p.input_bg)
                    .corner_radius(4.)
                    .inner_margin(5)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.label(
                            RichText::new("Write a message…")
                                .small()
                                .color(p.text_muted),
                        );
                    });
                ui.label(
                    RichText::new(" Send ")
                        .color(Color32::WHITE)
                        .background_color(p.accent),
                );
            });
        });
}

#[cfg(test)]
mod tests;
