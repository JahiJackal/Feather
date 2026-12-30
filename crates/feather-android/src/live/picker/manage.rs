use super::*;
use fchat_storage::EiconCategory;

fn contains(list: &[String], value: &str) -> bool {
    list.iter().any(|n| n.eq_ignore_ascii_case(value))
}
fn toggle(list: &mut Vec<String>, value: &str) {
    if contains(list, value) {
        list.retain(|n| !n.eq_ignore_ascii_case(value));
    } else {
        list.insert(0, value.to_owned());
    }
}
fn members<'a>(cat: &'a mut EiconCategory, item: &Item) -> &'a mut Vec<String> {
    if item.mosaic() {
        &mut cat.mosaics
    } else {
        &mut cat.eicons
    }
}
fn move_item(list: &mut [String], value: &str, step: isize) {
    if let Some(i) = list.iter().position(|n| n.eq_ignore_ascii_case(value)) {
        if let Some(j) = i.checked_add_signed(step).filter(|j| *j < list.len()) {
            list.swap(i, j);
        }
    }
}
fn move_buttons(ui: &mut Ui) -> isize {
    let mut step = 0;
    ui.columns(2, |col| {
        if widgets::tab(&mut col[0], "Earlier", false) {
            step = -1;
        }
        if widgets::tab(&mut col[1], "Later", false) {
            step = 1;
        }
    });
    step
}

impl Picker {
    fn save(
        &mut self,
        library: &mut Library,
        general: &mut GeneralSettings,
        f: impl FnOnce(&mut GeneralSettings),
    ) -> bool {
        self.notice.clear();
        if !library.edit(general, f) {
            self.notice = "Could not save changes.".into();
            return false;
        }
        true
    }

    pub(super) fn save_text(&mut self, library: &mut Library, general: &mut GeneralSettings) {
        let value = self.text.trim().to_owned();
        if self.edit == Some(true) {
            let Some(mosaic) = Mosaic::parse(&value) else {
                self.notice = "Use two or more complete eicon tags.".into();
                return;
            };
            let code = mosaic.bbcode();
            if !self.save(library, general, |s| {
                if !contains(&s.eicon_mosaics, &code) {
                    s.eicon_mosaics.insert(0, code.clone());
                }
            }) {
                return;
            }
            self.manage = Some(Item::Mosaic(code));
            self.tab = Tab::Mosaics;
            self.category = None;
            self.query.clear();
        } else {
            if value.is_empty()
                || value.chars().count() > 40
                || value.chars().any(char::is_control)
                || value.eq_ignore_ascii_case("All")
                || general.eicon_categories.iter().any(|c| {
                    c.name.eq_ignore_ascii_case(&value)
                        && !(self.organize && self.category.as_ref() == Some(&c.name))
                })
            {
                self.notice = "Choose a unique category name of 1–40 characters.".into();
                return;
            }
            if self.organize {
                let previous = self.category.clone();
                if !self.save(library, general, |s| {
                    if let Some(cat) = s
                        .eicon_categories
                        .iter_mut()
                        .find(|c| Some(&c.name) == previous.as_ref())
                    {
                        cat.name = value.clone();
                    }
                }) {
                    return;
                }
                self.category = Some(value);
            } else if let Some(item) = self.manage.clone() {
                if !self.save(library, general, |s| {
                    let mut cat = EiconCategory {
                        name: value,
                        ..Default::default()
                    };
                    members(&mut cat, &item).push(item.value().into());
                    s.eicon_categories.push(cat);
                }) {
                    return;
                }
            }
        }
        self.edit = None;
        self.text.clear();
    }

    pub(super) fn manage_category(
        &mut self,
        ui: &mut Ui,
        general: &mut GeneralSettings,
        library: &mut Library,
    ) {
        let Some(category) = self
            .category
            .clone()
            .filter(|name| general.eicon_categories.iter().any(|c| c.name == *name))
        else {
            self.organize = false;
            ui.ctx().request_repaint();
            return;
        };
        if widgets::title(ui, "Category", &category, "Done") {
            self.organize = false;
            self.confirm = false;
            self.notice.clear();
            ui.ctx().request_repaint();
            return;
        }
        if !self.notice.is_empty() {
            ui.colored_label(CORAL, &self.notice);
        }
        if widgets::tab(ui, "Rename", false) {
            self.text = category.clone();
            self.edit = Some(false);
            self.confirm = false;
            ui.ctx().request_repaint();
        }
        ui.colored_label(MUTED, "Category order");
        let step = move_buttons(ui);
        if step != 0 {
            self.save(library, general, |s| {
                let cats = &mut s.eicon_categories;
                if let Some(i) = cats.iter().position(|c| c.name == category) {
                    if let Some(j) = i.checked_add_signed(step).filter(|j| *j < cats.len()) {
                        cats.swap(i, j);
                    }
                }
            });
        }
        if widgets::tab(
            ui,
            if self.confirm {
                "Confirm delete category"
            } else {
                "Delete category"
            },
            false,
        ) {
            if self.confirm {
                if self.save(library, general, |s| {
                    s.eicon_categories.retain(|c| c.name != category)
                }) {
                    self.category = None;
                    self.organize = false;
                    ui.ctx().request_repaint();
                }
                self.confirm = false;
            } else {
                self.confirm = true;
            }
        }
    }

    pub(super) fn manage_item(
        &mut self,
        ui: &mut Ui,
        media: &mut Media,
        chat: &mut ChatSession,
        general: &mut GeneralSettings,
        library: &mut Library,
        item: &Item,
    ) {
        let name = item.value();
        if widgets::title(
            ui,
            if item.mosaic() { "Mosaic" } else { "Eicon" },
            if item.mosaic() {
                "Shared across characters"
            } else {
                name
            },
            "Done",
        ) {
            self.manage = None;
            self.confirm = false;
            self.notice.clear();
            ui.ctx().request_repaint();
            return;
        }
        if !self.notice.is_empty() {
            ui.colored_label(CORAL, &self.notice);
        }
        ScrollArea::vertical()
            .min_scrolled_height(1.)
            .id_salt(("manage", name))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(code) = Mosaic::parse(name) {
                    crate::eicons::preview(ui, media, &code, 122.);
                } else {
                    let (area, _) = ui
                        .allocate_exact_size(vec2(ui.available_width(), 88.), egui::Sense::hover());
                    let rect = egui::Rect::from_center_size(area.center(), vec2(80., 80.));
                    if !media.eicon(ui, name, rect) {
                        crate::eicons::placeholder(ui, rect, name);
                    }
                }
                if widgets::tab(ui, "Insert", true) {
                    self.pending = Some(item.clone());
                }
                if item.mosaic() && !contains(&general.eicon_mosaics, name) {
                    if widgets::tab(ui, "Save mosaic", false) {
                        self.save(library, general, |s| {
                            if !contains(&s.eicon_mosaics, name) {
                                s.eicon_mosaics.insert(0, name.into());
                            }
                        });
                    }
                    return;
                }
                if !item.mosaic() {
                    let favorite = contains(&chat.char_settings.favorite_eicons, name);
                    if widgets::tab(
                        ui,
                        &format!("Favorite for {}", chat.own_character),
                        favorite,
                    ) {
                        toggle(&mut chat.char_settings.favorite_eicons, name);
                        chat.save_char_settings();
                    }
                    if widgets::tab(
                        ui,
                        "Pin for all characters",
                        contains(&general.pinned_eicons, name),
                    ) {
                        self.save(library, general, |s| toggle(&mut s.pinned_eicons, name));
                    }
                }
                let selected = self.category.clone().filter(|_| self.query.is_empty());
                let local = !item.mosaic() && contains(&chat.char_settings.favorite_eicons, name);
                if item.mosaic()
                    || local
                    || contains(&general.pinned_eicons, name)
                    || selected.is_some()
                {
                    ui.colored_label(
                        MUTED,
                        format!("Order in {}", selected.as_deref().unwrap_or("All")),
                    );
                    let step = move_buttons(ui);
                    if step != 0 {
                        if selected.is_none() && local {
                            move_item(&mut chat.char_settings.favorite_eicons, name, step);
                            chat.save_char_settings();
                        } else {
                            self.save(library, general, |s| {
                                if let Some(cat) = selected.as_ref() {
                                    if let Some(cat) =
                                        s.eicon_categories.iter_mut().find(|c| c.name == *cat)
                                    {
                                        move_item(members(cat, item), name, step);
                                    }
                                } else if item.mosaic() {
                                    move_item(&mut s.eicon_mosaics, name, step);
                                } else {
                                    move_item(&mut s.pinned_eicons, name, step);
                                }
                            });
                        }
                    }
                }
                ui.add_space(5.);
                ui.colored_label(SKY, "Categories");
                let mut change = None;
                for cat in &general.eicon_categories {
                    let pinned = contains(
                        if item.mosaic() {
                            &cat.mosaics
                        } else {
                            &cat.eicons
                        },
                        name,
                    );
                    if widgets::tab(ui, &cat.name, pinned) {
                        change = Some(cat.name.clone());
                    }
                }
                if let Some(category) = change {
                    self.save(library, general, |s| {
                        if let Some(cat) =
                            s.eicon_categories.iter_mut().find(|c| c.name == category)
                        {
                            toggle(members(cat, item), name);
                        }
                    });
                }
                if widgets::tab(ui, "+ Create category and pin", false) {
                    self.notice.clear();
                    self.text.clear();
                    self.edit = Some(false);
                    ui.ctx().request_repaint();
                }
                if item.mosaic()
                    && widgets::tab(
                        ui,
                        if self.confirm {
                            "Confirm remove mosaic"
                        } else {
                            "Remove mosaic"
                        },
                        false,
                    )
                {
                    if self.confirm {
                        if self.save(library, general, |s| {
                            s.eicon_mosaics.retain(|code| code != name);
                            for cat in &mut s.eicon_categories {
                                cat.mosaics.retain(|code| code != name);
                            }
                        }) {
                            self.manage = None;
                        }
                        self.confirm = false;
                    } else {
                        self.confirm = true;
                    }
                }
            });
    }
}
