//! Searchable index and results view for Feather Settings.

mod catalog;
use crate::settings::SettingsTab;
pub use catalog::SettingEntry;

use crate::fonts::bold_font_family;
use crate::modals::ModalStates;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};

/// Search settings by space-separated case-insensitive tokens.
/// Returns matching entries sorted by relevance (best match first).
pub fn search_settings(query: &str) -> Vec<&'static SettingEntry> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let full_query = tokens.join(" ");

    let mut scored: Vec<(i32, usize, &'static SettingEntry)> = catalog::entries()
        .enumerate()
        .filter_map(|(idx, entry)| {
            let score = score_entry(entry, &tokens, &full_query)?;
            Some((score, idx, entry))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, entry)| entry).collect()
}

fn score_entry(entry: &SettingEntry, tokens: &[String], full_query: &str) -> Option<i32> {
    let title = entry.title.to_lowercase();
    let category = entry.tab.label().to_lowercase();
    let description = entry.description.to_lowercase();

    let mut total_score = 0_i32;

    if title.starts_with(full_query) {
        total_score += 120;
    } else if title.contains(full_query) {
        total_score += 80;
    } else if category.contains(full_query) {
        total_score += 35;
    }

    for token in tokens {
        let mut best_token_score = 0_i32;
        if title.starts_with(token.as_str()) {
            best_token_score = best_token_score.max(60);
        } else if title.contains(token.as_str()) {
            best_token_score = best_token_score.max(45);
        }
        if entry
            .keywords
            .iter()
            .any(|kw| kw.eq_ignore_ascii_case(token))
        {
            best_token_score = best_token_score.max(40);
        } else if entry
            .keywords
            .iter()
            .any(|kw| kw.to_lowercase().contains(token.as_str()))
        {
            best_token_score = best_token_score.max(25);
        }
        if category.contains(token.as_str()) {
            best_token_score = best_token_score.max(20);
        }
        if description.contains(token.as_str()) {
            best_token_score = best_token_score.max(15);
        }

        if best_token_score == 0 {
            return None;
        }
        total_score += best_token_score;
    }

    Some(total_score)
}

/// Count how many search results belong to `tab`.
pub fn count_matches_for_tab(results: &[&SettingEntry], tab: SettingsTab) -> usize {
    results.iter().filter(|entry| entry.tab == tab).count()
}

/// Navigate to the category containing `entry` and clear the search query.
pub fn navigate_to_entry(modals: &mut ModalStates, entry: &SettingEntry) {
    modals.settings_search.clear();
    modals.settings_tab = entry.tab;
    modals.settings_search_target = Some(entry.title);
}

/// Render clickable search results inside the right-hand Settings pane.
/// Returns the selected entry if the user clicked one.
pub fn render_search_results(
    ui: &mut Ui,
    results: &[&'static SettingEntry],
    query: &str,
    palette: &ThemePalette,
) -> Option<&'static SettingEntry> {
    if results.is_empty() {
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(format!("No settings matched \"{}\".", query.trim()))
                    .size(14.0)
                    .color(palette.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Try keywords like font, theme, spellcheck, sound, logs, backup, uploader, or matching.",
                )
                .small()
                .color(palette.text_muted),
            );
        });
        return None;
    }

    let mut chosen: Option<&'static SettingEntry> = None;
    for &entry in results {
        let card_resp = egui::Frame::new()
            .fill(palette.sidebar_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(7.0)
            .inner_margin(crate::theme::density_margin(
                ui.ctx(),
                egui::Margin::symmetric(10, 8),
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(entry.title)
                            .family(bold_font_family())
                            .size(13.5)
                            .color(palette.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(palette.panel_bg)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(entry.tab.label())
                                        .small()
                                        .color(palette.accent_hover),
                                );
                            });
                    });
                });
                ui.add_space(2.0);
                ui.label(
                    RichText::new(entry.description)
                        .small()
                        .color(palette.text_muted),
                );
            })
            .response;

        let click_resp = ui.interact(
            card_resp.rect,
            ui.id().with(("settings_search_item", entry.id)),
            Sense::click(),
        );
        if click_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().rect_stroke(
                card_resp.rect,
                7.0,
                Stroke::new(1.25_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        if click_resp.clicked() {
            chosen = Some(entry);
        }
        ui.add_space(2.0);
    }

    chosen
}

/// Render a subtle contextual badge when the user jumped to a setting via search.
pub fn render_jump_banner(ui: &mut Ui, modals: &mut ModalStates, palette: &ThemePalette) {
    let Some(target) = modals.settings_search_target else {
        return;
    };
    let mut dismiss = false;
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.accent))
        .corner_radius(6.0)
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::symmetric(10, 5),
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("From search:")
                        .small()
                        .color(palette.text_muted),
                );
                ui.label(
                    RichText::new(target)
                        .small()
                        .family(bold_font_family())
                        .color(palette.accent_hover),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("✕").small().color(palette.text_muted))
                                .fill(Color32::TRANSPARENT)
                                .min_size(Vec2::new(18.0, 18.0)),
                        )
                        .on_hover_text("Dismiss")
                        .clicked()
                    {
                        dismiss = true;
                    }
                });
            });
        });
    ui.add_space(6.0);
    if dismiss {
        modals.settings_search_target = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn empty_and_whitespace_queries_return_no_results() {
        assert!(search_settings("").is_empty());
        assert!(search_settings("   \t  ").is_empty());
    }

    #[test]
    fn matches_titles_keywords_and_multi_token_queries() {
        let font_results = search_settings("font size");
        assert_eq!(font_results.first().map(|e| e.id), Some("font_size"));

        let spell = search_settings("hunspell");
        assert_eq!(spell.first().map(|e| e.id), Some("spellcheck"));

        let afk = search_settings("afk");
        assert_eq!(afk.first().map(|e| e.id), Some("idle_timer"));

        let dark = search_settings("dark theme");
        assert!(dark.iter().any(|e| e.id == "theme_selector"));

        let catbox = search_settings("catbox");
        assert!(catbox.iter().any(|e| e.id == "catbox_userhash"));
        assert!(catbox.iter().any(|e| e.id == "uploader_provider"));

        let backup = search_settings("horizon zip");
        assert_eq!(backup.first().map(|e| e.id), Some("import_export_backups"));

        let density = search_settings("ui density");
        assert_eq!(density.first().map(|e| e.id), Some("ui_density"));
        assert!(search_settings("compact")
            .iter()
            .any(|e| e.id == "ui_density"));

        let picture_only = search_settings("picture only");
        assert_eq!(picture_only.first().map(|e| e.id), Some("top_tab_display"));
    }

    #[test]
    fn message_dividers_are_searchable_in_chat_display() {
        for query in ["dividers", "message dividers", "dividing lines"] {
            let entry = search_settings(query)[0];
            assert_eq!(entry.id, "user_message_dividers");
            assert_eq!(entry.tab, SettingsTab::ChatDisplay);
        }
    }

    #[test]
    fn title_prefix_outranks_keyword_or_description_match() {
        let results = search_settings("emoji");
        assert_eq!(results.first().map(|e| e.id), Some("emoji_style"));
    }

    #[test]
    fn all_entries_have_unique_ids_and_valid_categories() {
        let mut seen_ids = HashSet::new();
        let mut indexed_tabs = HashSet::new();
        for entry in catalog::entries() {
            assert!(seen_ids.insert(entry.id), "duplicate setting {}", entry.id);
            indexed_tabs.insert(entry.tab);
        }
        assert_eq!(indexed_tabs.len(), SettingsTab::ALL.len());
        assert_eq!(indexed_tabs, SettingsTab::ALL.iter().copied().collect());
    }

    #[test]
    fn category_match_counts_sum_to_total_results() {
        let results = search_settings("color");
        assert!(!results.is_empty());
        let sum: usize = SettingsTab::ALL
            .iter()
            .map(|tab| count_matches_for_tab(&results, *tab))
            .sum();
        assert_eq!(sum, results.len());
    }

    #[test]
    fn search_routes_to_the_sidebar_section_containing_each_control() {
        use SettingsTab::*;
        let mut modals = ModalStates::default();
        for (query, tab) in [
            ("startup", General),
            ("afk", General),
            ("font size", Appearance),
            ("picture only", Appearance),
            ("message layout", ChatDisplay),
            ("compact chat line", ChatDisplay),
            ("12-hour", ChatDisplay),
            ("join/leave", ChatDisplay),
            ("awaiting reply", ChatDisplay),
            ("spellcheck", Chat),
            ("inline media", Chat),
            ("log directory", Data),
            ("backup", Data),
            ("sync", Data),
        ] {
            modals.settings_search = query.into();
            let entry = search_settings(query)[0];
            navigate_to_entry(&mut modals, entry);
            assert!(modals.settings_search.is_empty());
            assert_eq!(modals.settings_tab, tab, "{query}");
            assert_eq!(modals.settings_search_target, Some(entry.title));
        }
        assert!(search_settings("fpm").is_empty());
        assert!(search_settings("profile metadata").is_empty());
    }
}
