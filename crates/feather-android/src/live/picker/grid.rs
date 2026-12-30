use super::*;
use crate::{
    chat::{NAVY, PANEL},
    rich::{bold, AMBER, TEXT},
};
use egui::{Align2, FontId, Rect, RichText, Sense};

fn chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).font(bold(14.)).color(if selected {
            NAVY
        } else {
            TEXT
        }))
        .min_size(vec2(52., 38.))
        .fill(if selected { SKY } else { PANEL })
        .corner_radius(10),
    )
    .clicked()
}

impl Picker {
    pub(super) fn browse(
        &mut self,
        ui: &mut Ui,
        media: &mut Media,
        ch: &CharacterSettings,
        settings: &GeneralSettings,
        index: &EIconIndex,
    ) {
        let count = self
            .search
            .pin_count(&ch.favorite_eicons, &settings.pinned_eicons);
        let searching = !self.query.trim().is_empty();
        let mosaics = self.tab == Tab::Mosaics;
        if self
            .category
            .as_ref()
            .is_some_and(|name| !settings.eicon_categories.iter().any(|c| &c.name == name))
        {
            self.category = None;
        }
        ScrollArea::horizontal()
            .id_salt("picker-tabs")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (Tab::All, "All".into()),
                        (Tab::Favorites, format!("Favorites {count}")),
                        (Tab::Recent, "Recent".into()),
                        (Tab::Mosaics, "Mosaics".into()),
                    ] {
                        if chip(
                            ui,
                            &label,
                            if searching && !mosaics {
                                tab == Tab::All
                            } else {
                                self.tab == tab && (self.category.is_none() || mosaics)
                            },
                        ) {
                            self.query.clear();
                            self.tab = tab;
                            self.category = None;
                            self.notice.clear();
                            self.confirm = false;
                        }
                    }
                })
            });
        let mosaics = self.tab == Tab::Mosaics;
        if mosaics || !settings.eicon_categories.is_empty() {
            ScrollArea::horizontal()
                .id_salt("picker-categories")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if mosaics && chip(ui, "+ Mosaic", false) {
                            let selected = &self.original[self.range.clone()];
                            let source = if selected.is_empty() {
                                &self.original
                            } else {
                                selected
                            };
                            self.text = Mosaic::parse(source)
                                .map(|m| m.bbcode())
                                .unwrap_or_default();
                            self.edit = Some(true);
                            self.notice.clear();
                        }
                        if !searching && self.category.is_some() && chip(ui, "Edit category", false)
                        {
                            self.organize = true;
                            self.confirm = false;
                        }
                        if !settings.eicon_categories.is_empty()
                            && chip(ui, "All", self.category.is_none() || searching)
                        {
                            self.query.clear();
                            self.category = None;
                            self.confirm = false;
                        }
                        for c in &settings.eicon_categories {
                            let n = if mosaics {
                                c.mosaics.len()
                            } else {
                                c.eicons.len()
                            };
                            if chip(
                                ui,
                                &format!("{} ({n})", c.name),
                                !searching && self.category.as_ref() == Some(&c.name),
                            ) {
                                self.query.clear();
                                self.category = Some(c.name.clone());
                                self.confirm = false;
                                if !mosaics {
                                    self.tab = Tab::All;
                                }
                            }
                        }
                    })
                });
        }
        let searching = !self.query.trim().is_empty();
        let category = self
            .category
            .as_ref()
            .filter(|_| !searching)
            .and_then(|name| settings.eicon_categories.iter().find(|c| c.name == *name));
        if mosaics {
            let codes = category.map_or(&settings.eicon_mosaics, |c| &c.mosaics);
            let found: Vec<_> = codes
                .iter()
                .filter(|code| search::matches_mosaic(code, &self.query))
                .collect();
            if found.is_empty() {
                ui.colored_label(
                    MUTED,
                    "No saved mosaics here. Use + Mosaic to save a selection or paste BBCode.",
                );
            }
            ScrollArea::vertical()
                .id_salt(("mosaics", &self.category, &self.query))
                .min_scrolled_height(1.)
                .show_rows(ui, 112., found.len(), |ui, range| {
                    for code in &found[range] {
                        let Some(m) = Mosaic::parse(code) else {
                            continue;
                        };
                        let (rect, response) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 112.), Sense::click());
                        ui.painter().rect_filled(rect, 12, PANEL);
                        let mut preview = rect.shrink(5.);
                        preview.max.x -= 62.;
                        crate::eicons::paint_mosaic(ui, media, &m, preview);
                        let item = Item::Mosaic((*code).clone());
                        if ui
                            .put(
                                Rect::from_center_size(
                                    rect.right_center() - vec2(31., 0.),
                                    vec2(56., 48.),
                                ),
                                egui::Button::new("Edit"),
                            )
                            .clicked()
                            || response.long_touched()
                        {
                            self.manage = Some(item);
                        } else if response.clicked() {
                            self.pending = Some(item);
                        }
                    }
                });
            return;
        }
        let pins = category.map(|c| c.eicons.as_slice());
        self.search.update(
            &self.query,
            &ch.favorite_eicons,
            &settings.pinned_eicons,
            index,
            pins,
        );
        let recent = self.tab == Tab::Recent && !searching;
        let starter = self.tab == Tab::All && !searching && pins.is_none();
        let fallback = starter && self.search.len() == 0 && index.is_empty();
        let len = if fallback {
            crate::eicons::STARTERS.len()
        } else if recent {
            ch.recent_eicons.len()
        } else if starter {
            self.search.len() + index.len()
        } else {
            self.search.len()
        };
        if len == 0 {
            ui.colored_label(
                MUTED,
                if self.tab == Tab::Recent {
                    "No recent eicons."
                } else {
                    "Search for an eicon to get started."
                },
            );
            return;
        }
        ui.colored_label(MUTED, "Tap to insert · Hold or tap ••• to manage");
        let gap = 6.;
        let cols = ((ui.available_width() / 84.) as usize).max(1);
        let w = (ui.available_width() - gap * cols.saturating_sub(1) as f32) / cols as f32;
        ScrollArea::vertical()
            .id_salt(("picker-grid", self.tab as u8, &self.category, &self.query))
            .min_scrolled_height(1.)
            .show_rows(ui, 106., len.div_ceil(cols), |ui, rows| {
                for row in rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for i in row * cols..((row + 1) * cols).min(len) {
                            let (name, local, global) = if fallback {
                                (crate::eicons::STARTERS[i], false, false)
                            } else if recent {
                                let name = &ch.recent_eicons[i];
                                (
                                    name.as_str(),
                                    ch.favorite_eicons.contains(name),
                                    settings.pinned_eicons.contains(name),
                                )
                            } else if i >= self.search.len() {
                                (index.name((i - self.search.len()) as u32), false, false)
                            } else {
                                self.search.item(i, index)
                            };
                            let (rect, _) = ui.allocate_exact_size(vec2(w, 106.), Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(rect, 10, PANEL);
                            let side = (w - 8.).min(64.);
                            let tile = Rect::from_center_size(
                                rect.center_top() + vec2(0., 36.),
                                vec2(side, side),
                            );
                            if !media.eicon(ui, name, tile) {
                                crate::eicons::placeholder(ui, tile, name);
                            }
                            if local || global {
                                p.circle_filled(
                                    rect.left_top() + vec2(9., 9.),
                                    5.,
                                    if local { AMBER } else { SKY },
                                );
                            }
                            let mut bottom = rect;
                            bottom.min.y = rect.bottom() - 36.;
                            let edit = Rect::from_center_size(
                                bottom.right_center() - vec2(16., 0.),
                                vec2(32., 36.),
                            );
                            p.text(edit.center(), Align2::CENTER_CENTER, "•••", bold(11.), SKY);
                            bottom.max.x = edit.left();
                            bottom.min.x += 4.;
                            widgets::line(ui, bottom, name, FontId::proportional(12.), TEXT);
                            let tile_hit = ui.interact(
                                Rect::from_min_max(
                                    rect.min,
                                    egui::pos2(rect.right(), bottom.top()),
                                ),
                                ui.id().with(("tile", i)),
                                Sense::click(),
                            );
                            let options = ui.interact(
                                Rect::from_min_max(egui::pos2(rect.left(), bottom.top()), rect.max),
                                ui.id().with(("edit", i)),
                                Sense::click(),
                            );
                            if options.clicked() || tile_hit.long_touched() {
                                self.manage = Some(Item::Icon(name.into()));
                            } else if tile_hit.clicked() {
                                self.pending = Some(Item::Icon(name.into()));
                            }
                        }
                    });
                }
            });
    }
}
