use crate::modals::show_centered_modal;
use crate::theme::ThemePalette;
use egui::{Context, ScrollArea, Ui};
use fchat_storage::EiconCategory;

#[derive(Default)]
pub struct Categories {
    selected: Option<String>,
    dialog: Option<Dialog>,
    focus_name: bool,
}

struct DraggedCategory(String);

pub(super) struct TabCounts {
    pub total: usize,
    pub mosaics: bool,
    pub searching: bool,
    pub muted: egui::Color32,
}

impl TabCounts {
    fn label(&self, ui: &Ui, name: &str, count: usize) -> std::sync::Arc<egui::Galley> {
        let mut job = egui::text::LayoutJob::default();
        job.append(
            name,
            0.,
            egui::TextFormat {
                font_id: egui::TextStyle::Button.resolve(ui.style()),
                color: egui::Color32::PLACEHOLDER,
                ..Default::default()
            },
        );
        job.append(
            &format!(" {count}"),
            3.,
            egui::TextFormat {
                font_id: egui::TextStyle::Small.resolve(ui.style()),
                color: self.muted,
                ..Default::default()
            },
        );
        ui.fonts(|fonts| fonts.layout_job(job))
    }
}

enum Dialog {
    Pin(Item, String),
    Delete(String),
}

#[derive(Debug, Clone)]
pub(crate) enum Item {
    Eicon(String),
    Mosaic(String),
}

impl Item {
    pub(crate) fn toggle_saved(mut self, general: &mut fchat_storage::GeneralSettings, name: &str) {
        let Some(index) = general.eicon_categories.iter().position(|c| c.name == name) else {
            return;
        };
        if let Self::Mosaic(code) = &mut self {
            // Membership keys must match the saved spelling, even for a differently cased post.
            if let Some(saved) = general
                .eicon_mosaics
                .iter()
                .find(|s| s.eq_ignore_ascii_case(code))
            {
                code.clone_from(saved);
            } else {
                super::save_mosaic(general, code.clone());
            }
        }
        self.toggle(&mut general.eicon_categories[index]);
    }

    pub(crate) fn contains(&self, category: &EiconCategory) -> bool {
        match self {
            Self::Eicon(name) => category.eicons.iter().any(|e| e.eq_ignore_ascii_case(name)),
            Self::Mosaic(code) => category
                .mosaics
                .iter()
                .any(|s| s.eq_ignore_ascii_case(code)),
        }
    }

    fn toggle(&self, category: &mut EiconCategory) {
        match self {
            Self::Eicon(name) if self.contains(category) => {
                category.eicons.retain(|e| !e.eq_ignore_ascii_case(name));
            }
            Self::Eicon(name) => category.eicons.push(name.clone()),
            Self::Mosaic(code) if self.contains(category) => {
                category.mosaics.retain(|s| !s.eq_ignore_ascii_case(code));
            }
            Self::Mosaic(code) => category.mosaics.push(code.clone()),
        }
    }
}

impl Categories {
    pub(crate) fn close_dialog(&mut self) -> bool {
        self.dialog.take().is_some()
    }

    pub(super) fn pin(&mut self, item: Item) {
        self.focus_name = true;
        self.dialog = Some(Dialog::Pin(item, String::new()));
    }

    pub(super) fn selected<'a>(
        &self,
        categories: &'a [EiconCategory],
    ) -> Option<&'a EiconCategory> {
        let name = self.selected.as_ref()?;
        categories.iter().find(|c| &c.name == name)
    }

    pub(super) fn tabs(
        &mut self,
        ui: &mut Ui,
        categories: &[EiconCategory],
        clicked: &mut bool,
        counts: TabCounts,
    ) -> Option<(usize, usize)> {
        if self.selected.is_some() && self.selected(categories).is_none() {
            self.selected = None;
        }
        if categories.is_empty() {
            return None;
        }
        let all = counts.label(ui, "All", counts.total);
        let labels: Vec<_> = categories
            .iter()
            .map(|c| {
                let n = if counts.mosaics {
                    c.mosaics.len()
                } else {
                    c.eicons.len()
                };
                counts.label(ui, &c.name, n)
            })
            .collect();
        let padding = 2. * ui.spacing().button_padding.x;
        let width = all.size().x
            + padding
            + labels
                .iter()
                .map(|label| label.size().x + padding + ui.spacing().item_spacing.x)
                .sum::<f32>();
        let inset = ((ui.available_width() - width) * 0.5).max(0.);
        let mut reorder = None;
        ScrollArea::horizontal()
            .id_salt("picker_categories")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(inset);
                    if ui
                        .selectable_label(counts.searching || self.selected.is_none(), all)
                        .clicked()
                    {
                        self.selected = None;
                        *clicked = true;
                    }
                    for (to, category) in categories.iter().enumerate() {
                        let selected =
                            !counts.searching && self.selected.as_ref() == Some(&category.name);
                        let tab = ui
                            .selectable_label(selected, labels[to].clone())
                            .interact(egui::Sense::drag())
                            .on_hover_text("Drag to reorder • Right-click to delete");
                        if tab.drag_started_by(egui::PointerButton::Primary) {
                            tab.dnd_set_drag_payload(DraggedCategory(category.name.clone()));
                        }
                        if let Some(source) = tab.dnd_hover_payload::<DraggedCategory>() {
                            if let Some(from) = categories
                                .iter()
                                .position(|c| c.name == source.0 && c.name != category.name)
                            {
                                let x = if from < to {
                                    tab.rect.right()
                                } else {
                                    tab.rect.left()
                                };
                                ui.painter().vline(
                                    x,
                                    tab.rect.y_range(),
                                    (2., ui.visuals().selection.bg_fill),
                                );
                                if tab.dnd_release_payload::<DraggedCategory>().is_some() {
                                    reorder = Some((from, to));
                                }
                            }
                        }
                        if tab.clicked() {
                            self.selected = Some(category.name.clone());
                            *clicked = true;
                        }
                        tab.context_menu(|ui| {
                            if ui.button("Delete category...").clicked() {
                                self.dialog = Some(Dialog::Delete(category.name.clone()));
                                ui.close_menu();
                            }
                        });
                    }
                });
            });
        reorder
    }

    pub(super) fn show_dialog(
        &mut self,
        ctx: &Context,
        categories: &mut Vec<EiconCategory>,
        palette: &ThemePalette,
        focus_pending: &mut bool,
    ) -> bool {
        let Some(dialog) = &mut self.dialog else {
            return false;
        };
        let mut open = true;
        let mut changed = false;
        let mut done = false;
        match dialog {
            Dialog::Pin(item, draft) => {
                show_centered_modal(
                    ctx,
                    "pin_category",
                    "Pin to category",
                    [500., 420.],
                    palette,
                    &mut open,
                    |ui| {
                        ui.label("Select one or more categories. Pins apply to all characters.");
                        ui.add_space(6.);
                        let name_id = ui.id().with("category_name");
                        ui.horizontal(|ui| {
                            let label = egui::WidgetText::from("Create & pin").into_galley(
                                ui,
                                None,
                                f32::INFINITY,
                                egui::TextStyle::Button,
                            );
                            let reserved = label.size().x
                                + 2. * ui.spacing().button_padding.x
                                + ui.spacing().item_spacing.x;
                            let field = ui.add_sized(
                                [ui.available_width() - reserved, 28.],
                                egui::TextEdit::singleline(draft)
                                    .id(name_id)
                                    .char_limit(40)
                                    .hint_text("New category name"),
                            );
                            if std::mem::take(&mut self.focus_name) {
                                field.request_focus();
                            }
                            let name = draft.trim();
                            let enter =
                                field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let valid = valid_name(categories, name);
                            let create = ui
                                .add_enabled(
                                    valid,
                                    egui::Button::new(label).min_size(egui::vec2(0., 28.)),
                                )
                                .clicked();
                            if create || (enter && valid) {
                                let mut category = EiconCategory {
                                    name: name.into(),
                                    ..Default::default()
                                };
                                item.toggle(&mut category);
                                categories.push(category);
                                draft.clear();
                                changed = true;
                            }
                        });
                        if !draft.trim().is_empty() && !valid_name(categories, draft.trim()) {
                            ui.label("That category name is already in use.");
                        }
                        ui.separator();
                        ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height((ui.available_height() - 36.).max(30.))
                            .show(ui, |ui| {
                                let width =
                                    ui.available_width() - ui.spacing().scroll.bar_width - 4.;
                                for category in categories.iter_mut() {
                                    let button = egui::Button::new(&category.name)
                                        .selected(item.contains(category))
                                        .corner_radius(6.)
                                        .min_size(egui::vec2(width, 32.))
                                        .wrap();
                                    if ui.add(button).clicked() {
                                        item.toggle(category);
                                        changed = true;
                                    }
                                }
                            });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            done = ui.button("Done").clicked();
                        });
                    },
                );
            }
            Dialog::Delete(name) => {
                show_centered_modal(
                    ctx,
                    "delete_category",
                    "Delete category?",
                    [380., 190.],
                    palette,
                    &mut open,
                    |ui| {
                        ui.label(format!("Delete “{name}” for all characters? This removes its category pins. Saved mosaics and other pins are kept."));
                        ui.horizontal(|ui| {
                            if ui.button("Delete").clicked() {
                                categories.retain(|c| c.name != *name);
                                changed = true;
                                done = true;
                            }
                            done |= ui.button("Cancel").clicked();
                        });
                    },
                );
            }
        }
        if done || !open {
            self.close_dialog();
            *focus_pending = true;
        }
        changed
    }
}

fn valid_name(categories: &[EiconCategory], name: &str) -> bool {
    !name.is_empty()
        && !name.eq_ignore_ascii_case("all")
        && !categories
            .iter()
            .any(|c| c.name.to_lowercase() == name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(output: &egui::FullOutput, name: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == name => {
                    let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                    assert!(
                        shape.clip_rect.contains_rect(rect),
                        "{name} clipped at {rect:?}"
                    );
                    Some(rect.center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {name}"))
    }

    fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Default::default(),
        }
    }

    fn examples() -> Vec<EiconCategory> {
        ["Pets", "Reactions", "Favorites"]
            .map(|name| EiconCategory {
                name: name.into(),
                ..Default::default()
            })
            .into()
    }

    #[test]
    fn narrow_dialog_buttons_fit_and_toggle_independently() {
        let ctx = Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let mut picker = Categories::default();
        picker.pin(Item::Eicon("cat".into()));
        let mut categories = examples();
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(360., 420.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    picker.show_dialog(ctx, &mut categories, &palette, &mut false);
                },
            )
        };
        frame(vec![]);
        let output = frame(vec![]);
        label(&output, "Create & pin");
        label(&output, "Done");
        for name in ["Pets", "Reactions", "Favorites", "Reactions"] {
            let pos = label(&output, name);
            frame(vec![
                egui::Event::PointerMoved(pos),
                pointer(pos, true),
                pointer(pos, false),
            ]);
        }
        assert_eq!(categories[0].eicons, ["cat"]);
        assert!(categories[1].eicons.is_empty());
        assert_eq!(categories[2].eicons, ["cat"]);
    }

    #[test]
    fn dragging_a_category_targets_the_destination_without_selecting_it() {
        let ctx = Context::default();
        let categories = examples();
        let mut picker = Categories {
            selected: Some("Reactions".into()),
            ..Default::default()
        };
        let mut reorder = None;
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if let Some(order) = picker.tabs(
                            ui,
                            &categories,
                            &mut false,
                            TabCounts {
                                total: 0,
                                mosaics: false,
                                searching: false,
                                muted: egui::Color32::GRAY,
                            },
                        ) {
                            reorder = Some(order);
                        }
                    });
                },
            )
        };
        let output = frame(vec![]);
        let from = label(&output, "Pets 0");
        let to = label(&output, "Favorites 0");
        frame(vec![egui::Event::PointerMoved(from), pointer(from, true)]);
        frame(vec![egui::Event::PointerMoved(to)]);
        frame(vec![pointer(to, false)]);
        assert_eq!(reorder, Some((0, 2)));
        assert_eq!(picker.selected.as_deref(), Some("Reactions"));
    }

    #[test]
    fn category_pins_are_independent_and_names_are_unique() {
        let mut pets = EiconCategory {
            name: "Pets".into(),
            ..Default::default()
        };
        let cat = Item::Eicon("Cat".into());
        let mosaic = Item::Mosaic("[eicon]cat[/eicon][eicon]dog[/eicon]".into());
        cat.toggle(&mut pets);
        mosaic.toggle(&mut pets);
        assert!(cat.contains(&pets));
        Item::Eicon("cat".into()).toggle(&mut pets);
        assert!(pets.eicons.is_empty());
        assert!(mosaic.contains(&pets));
        mosaic.toggle(&mut pets);
        assert!(pets.mosaics.is_empty());
        let categories = [pets];
        for name in ["", "ALL", "pets"] {
            assert!(!valid_name(&categories, name));
        }
        assert!(valid_name(&categories, "Reactions"));
    }
}
