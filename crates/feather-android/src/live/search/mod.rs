mod criteria;
use super::{widgets::*, *};
use crate::{
    chat::MUTED,
    client::button,
    rich::{SKY, TEXT},
};
use egui::{ScrollArea, Ui};
use fchat_protocol::{MappingList, Status};
use fchat_storage::SavedSearch;

#[derive(Default)]
pub(super) struct Search {
    pub(super) queries: [String; 8],
    form: SavedSearch,
    submitted: Option<(SavedSearch, Instant)>,
    results: bool,
    history: bool,
    category: Option<usize>,
    looking: bool,
    anchor: Option<Anchor>,
    selected: Option<String>,
    last_map: Option<Arc<MappingList>>,
    options: Option<(usize, String, Vec<(u64, String)>)>,
    notice: String,
    unsaved: Option<HistoryEdit>,
}

struct Anchor {
    filter: String,
    looking: bool,
    name: String,
    index: usize,
    inset: f32,
}

enum HistoryEdit {
    Save(SavedSearch),
    Delete(SavedSearch),
}

impl HistoryEdit {
    fn apply(&self, history: &mut Vec<SavedSearch>) {
        match self {
            Self::Save(s) if !s.is_empty() => {
                history.retain(|h| h != s);
                history.insert(0, s.clone());
                history.truncate(20);
            }
            Self::Delete(s) => history.retain(|h| h != s),
            _ => {}
        }
    }
}

impl Live {
    fn edit_history(&mut self, settings: &mut GeneralSettings, edit: HistoryEdit) {
        if !self
            .library
            .edit(settings, |s| edit.apply(&mut s.search_history))
        {
            self.search.unsaved = Some(edit);
        }
    }

    pub(super) fn search_screen(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &mut GeneralSettings,
    ) -> Option<Field> {
        let map = self.profile.mappings.clone();
        let s = &mut self.search;
        if let Some(m) = &map {
            if !s.last_map.as_ref().is_some_and(|old| Arc::ptr_eq(old, m)) {
                if criteria::reconcile(&mut s.form, m) {
                    s.notice =
                        "Unavailable choices removed. Review filters before searching.".into();
                }
                s.last_map = map.clone();
                s.options = None;
            }
        }
        let title_text = s.category.map_or("Search online", |i| criteria::LABELS[i]);
        if title(ui, title_text, &chat.own_character, "Back") {
            if !s.back() {
                self.go_back(chat, ui.ctx());
            }
            return None;
        }
        if let Some(index) = s.category {
            return Some(s.options_view(ui, index, map.as_deref()));
        }
        ui.columns(2, |cols| {
            if tab(&mut cols[0], "Filters", !s.results) {
                s.results = false;
            }
            if tab(&mut cols[1], "Results", s.results) {
                s.results = true;
                s.history = false;
            }
        });
        if self.search.unsaved.is_some() && button(ui, "History not saved · Retry") {
            let edit = self.search.unsaved.take().unwrap();
            self.edit_history(settings, edit);
        }
        if self.search.results {
            return self.results_view(ui, chat, settings);
        }
        self.profile.label_notice(ui);
        let s = &mut self.search;
        if !s.notice.is_empty() {
            ui.colored_label(SKY, &s.notice);
        }
        let mut submit = false;
        ui.columns(3, |cols| {
            if tab(&mut cols[0], "History", s.history) {
                s.history = !s.history;
            }
            if tab(&mut cols[1], "Reset", false) {
                s.form = Default::default();
                s.queries[..7].fill(String::new());
                s.notice.clear();
                s.history = false;
            }
            submit = cols[2]
                .add_enabled_ui(!chat.search_in_progress && s.unsaved.is_none(), |ui| {
                    tab(ui, "Search", true)
                })
                .inner;
        });
        if submit {
            if s.form.kinks.len() > 5 || (map.is_none() && !s.form.kinks.is_empty()) {
                s.notice = "Review kink choices after labels load.".into();
            } else if chat.start_search(criteria::request(&mut s.form)) {
                let saved = s.form.clone();
                s.submitted = Some((saved.clone(), Instant::now()));
                s.queries[7].clear();
                s.anchor = None;
                s.selected = None;
                s.results = true;
                s.history = false;
                s.notice.clear();
                if !saved.is_empty() {
                    self.edit_history(settings, HistoryEdit::Save(saved));
                }
                return None;
            } else {
                s.notice = "Search not sent. Check your connection and retry.".into();
            }
        }
        let mut delete = None;
        ScrollArea::vertical()
            .id_salt(("criteria", s.history))
            .show(ui, |ui| {
                if s.history {
                    ui.colored_label(MUTED, "Recent filters are shared with paired devices.");
                    if settings.search_history.is_empty() {
                        ui.colored_label(TEXT, "No recent searches.");
                    }
                    for saved in settings.search_history.iter().take(20) {
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    s.unsaved.is_none(),
                                    egui::Button::new("Delete").min_size(egui::vec2(60., 44.)),
                                )
                                .clicked()
                            {
                                delete = Some(saved.clone());
                            }
                            if button(ui, criteria::summary(saved)) {
                                s.form = saved.clone();
                                s.last_map = None;
                                s.notice.clear();
                                s.history = false;
                            }
                        });
                    }
                } else {
                    for (index, label) in criteria::LABELS.iter().enumerate() {
                        let choices = criteria::selected(&mut s.form, index);
                        if button(ui, format!("{label}  ·  {}", choices.len())) {
                            s.category = Some(index);
                        }
                        ui.horizontal_wrapped(|ui| {
                            for item in choices {
                                if ui.button(format!("{}  ×", item.1)).clicked() {
                                    criteria::toggle(&mut s.form, index, item);
                                }
                            }
                        });
                    }
                }
            });
        if let Some(saved) = delete {
            self.edit_history(settings, HistoryEdit::Delete(saved));
        }
        None
    }

    fn results_view(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &GeneralSettings,
    ) -> Option<Field> {
        let s = &mut self.search;
        let Some((submitted, since)) = &s.submitted else {
            ui.colored_label(TEXT, "Choose filters and tap Search.");
            return None;
        };
        let summary = criteria::summary(submitted);
        if !summary.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(summary).color(MUTED)).truncate());
        }
        if chat.search_in_progress {
            ui.spinner();
            ui.colored_label(
                TEXT,
                if since.elapsed().as_secs() >= 12 {
                    "Still waiting. You can go back to chat."
                } else {
                    "Searching…"
                },
            );
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            return None;
        }
        if let Some(err) = &chat.search_error {
            ui.colored_label(SKY, err);
            if button(ui, "Review filters and retry") {
                s.form = submitted.clone();
                s.last_map = None;
                s.results = false;
            }
            return None;
        }
        if chat.search_results.is_empty() {
            ui.colored_label(TEXT, "No characters returned.");
            return None;
        }
        let field = Prompt::Search(7, s.queries[7].clone()).place(ui);
        let query = s.queries[7].trim().to_lowercase();
        ui.visuals_mut().override_text_color = Some(TEXT);
        ui.checkbox(&mut s.looking, "Looking only");
        let chars = chat.characters_read();
        let mut rows = Vec::new();
        for name in &chat.search_results {
            if settings.is_vanished(name) {
                continue;
            }
            let lower = name.to_lowercase();
            let ch = chars.get(&lower);
            let status = ch.map(|c| c.status);
            let looking = status == Some(Status::Looking);
            if s.looking && !looking {
                continue;
            }
            if !query.is_empty()
                && !lower.contains(&query)
                && !ch.is_some_and(|c| c.status_text.to_lowercase().contains(&query))
            {
                continue;
            }
            rows.push((!looking, lower, name, status));
        }
        rows.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let count = rows.partition_point(|r| !r.0);
        ui.colored_label(
            MUTED,
            format!(
                "{} results · {count} Looking · {} other",
                rows.len(),
                rows.len() - count
            ),
        );
        if rows.is_empty() {
            ui.colored_label(TEXT, "No matches for these local filters.");
        }
        let mut action = None;
        let height = ROW + ui.spacing().item_spacing.y;
        let mut scroll = ScrollArea::vertical()
            .id_salt(("online", &query, s.looking, since))
            .min_scrolled_height(1.);
        // Presence changes can move someone between groups while a profile is open.
        if let Some(a) = &s.anchor {
            if a.filter == query
                && a.looking == s.looking
                && a.index > 0
                && rows.get(a.index).is_none_or(|r| r.1 != a.name)
            {
                if let Some(index) = rows.iter().position(|r| r.1 == a.name) {
                    scroll = scroll.vertical_scroll_offset(index as f32 * height + a.inset);
                }
            }
        }
        let output = scroll.show_rows(ui, ROW, rows.len(), |ui, range| {
            for (_, lower, name, status) in &rows[range] {
                let mut detail = status
                    .map_or("Presence unavailable", |v| v.display_name())
                    .to_owned();
                if let Some(ch) = chars.get(lower) {
                    if ch.is_friend || ch.is_character_friend {
                        detail.push_str(" · Friend");
                    }
                    if ch.is_bookmarked {
                        detail.push_str(" · Bookmark");
                    }
                    if !ch.status_text.is_empty() {
                        detail.push_str(" · ");
                        detail.push_str(&ch.status_text);
                    }
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !name.eq_ignore_ascii_case(&chat.own_character),
                            egui::Button::new("PM").min_size(egui::vec2(46., 48.)),
                        )
                        .clicked()
                    {
                        action = Some(((*name).clone(), false));
                    }
                    if row(
                        ui,
                        status.map(|v| (&mut self.media, v)),
                        "?",
                        name,
                        &detail,
                        if s.selected.as_ref() == Some(*name) {
                            "• Profile"
                        } else {
                            "Profile"
                        },
                        if *status == Some(Status::Looking) {
                            MINT
                        } else {
                            SKY
                        },
                    ) {
                        action = Some(((*name).clone(), true));
                    }
                });
            }
        });
        let y = output.state.offset.y;
        let index = (y / height).floor() as usize;
        s.anchor = rows.get(index).map(|row| Anchor {
            filter: query,
            looking: s.looking,
            name: row.1.clone(),
            index,
            inset: y % height,
        });
        drop(chars);
        if let Some((name, profile)) = action {
            s.selected = Some(name.clone());
            if profile {
                self.open_profile(chat, &name, ui.ctx());
            } else {
                let key = chat.ensure_private_conversation(&name);
                self.select(chat, &key);
            }
            return None;
        }
        Some(field)
    }
}

impl Search {
    pub(super) fn back(&mut self) -> bool {
        self.category.take().is_some() || std::mem::take(&mut self.history)
    }

    fn options_view(&mut self, ui: &mut Ui, index: usize, map: Option<&MappingList>) -> Field {
        let field = Prompt::Search(index, self.queries[index].clone()).place(ui);
        let query = self.queries[index].trim().to_lowercase();
        if !self
            .options
            .as_ref()
            .is_some_and(|(i, q, _)| *i == index && *q == query)
        {
            let mut options = criteria::options(map, index);
            options.retain(|(_, name)| name.to_lowercase().contains(&query));
            self.options = Some((index, query.clone(), options));
        }
        let options = &self.options.as_ref().unwrap().2;
        let selected = criteria::selected(&mut self.form, index);
        let full = index == 0 && selected.len() >= 5;
        if full {
            ui.colored_label(SKY, "Five selected. Remove one to add another.");
        }
        if options.is_empty() {
            ui.colored_label(
                TEXT,
                if map.is_none() {
                    "Labels unavailable."
                } else {
                    "No matching options."
                },
            );
        }
        ScrollArea::vertical()
            .id_salt(("options", index, &query))
            .show_rows(ui, 44., options.len(), |ui, range| {
                for item in &options[range] {
                    let active = selected.contains(item);
                    if ui
                        .add_enabled_ui(active || !full, |ui| tab(ui, &item.1, active))
                        .inner
                    {
                        criteria::toggle(&mut self.form, index, item.clone());
                    }
                }
            });
        field
    }
}

#[cfg(test)]
mod tests;
