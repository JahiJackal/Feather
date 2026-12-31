use super::ProfileView;
use crate::modals::ModalAction;
use crate::profile::kink_compare::{compare_kink_choice, kink_compare_color};
use crate::theme::ThemePalette;
use egui::{Color32, RichText};
use fchat_protocol::Gender;
use std::collections::HashSet;

impl ProfileView<'_> {
    pub(super) fn kinks(&mut self, ui: &mut egui::Ui, overview_width: f32) {
        let prof = self.prof;
        let actions = &mut *self.actions;
        let mappings = self.mappings;
        let missing_name = if mappings.is_none() {
            "Loading…"
        } else {
            "Unknown kink"
        };
        let own_prof = self.own_prof;
        let is_self_profile = self.is_self_profile;
        let modals = &mut *self.modals;
        let palette = self.palette;
        let complementary = self.general.matching.complementary;
        let own_choices = own_prof.and_then(|p| self.profiles.choices(&p.name));
        let my_preference = |id| {
            own_choices?
                .get(&fchat_core::matching::counterpart(id, complementary))
                .map(|choice| choice.key())
        };
        // Kinks directly below the profile description in 4 discrete columns
        if !prof.kinks.is_empty() || !prof.custom_kinks.is_empty() {
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading(format!(
                    "Kinks ({})",
                    prof.kinks.len() + prof.custom_kinks.len()
                ));
                if !prof.custom_kinks.is_empty() {
                    ui.add_space(8.0);
                    let toggle_label = if modals.expand_all_kinks {
                        "▲ Collapse Custom Kinks"
                    } else {
                        "▼ Expand Custom Kinks"
                    };
                    if ui.button(toggle_label).clicked() {
                        modals.expand_all_kinks = !modals.expand_all_kinks;
                        modals.expanded_kinks.retain(|k| !k.contains(":c:"));
                    }
                }
                if own_prof.is_some() && !is_self_profile {
                    ui.add_space(8.0);
                    let cmp_label = if modals.compare_kinks {
                        "★ Compare Kinks: On"
                    } else {
                        "★ Compare Kinks: Off"
                    };
                    let cmp_btn = egui::Button::new(RichText::new(cmp_label).strong().color(
                        if modals.compare_kinks {
                            Color32::WHITE
                        } else {
                            palette.text_primary
                        },
                    ))
                    .fill(if modals.compare_kinks {
                        palette.accent
                    } else {
                        palette.panel_bg
                    });
                    if ui
                        .add(cmp_btn)
                        .on_hover_text(
                            "Compare this character's stock kinks with yours.\n\
                                         Green = you both favorited it.\n\
                                         Red = you want it but they don't (or vice versa).",
                        )
                        .clicked()
                    {
                        modals.compare_kinks = !modals.compare_kinks;
                    }
                }
            });
            if modals.compare_kinks && own_prof.is_some() && !is_self_profile {
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("●").color(palette.success));
                    ui.label(
                        RichText::new("Both favorites")
                            .small()
                            .color(palette.text_muted),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("●").color(palette.danger));
                    ui.label(RichText::new("Mismatch").small().color(palette.text_muted));
                    if complementary {
                        ui.small("Complementary roles paired");
                    }
                });
            }
            ui.add_space(6.0);

            // Subkink child ids, to hide them from the flat stock columns and
            // render them nested inside their parent custom kink instead.
            let child_kink_ids: HashSet<u64> = prof
                .custom_kinks
                .iter()
                .flat_map(|k| k.children.iter().copied())
                .collect();

            let kink_cols = [
                ("fave", "★ Favorites", Color32::from_rgb(0x66, 0xcc, 0xff)),
                ("yes", "✓ Yes", palette.success),
                ("maybe", "? Maybe", palette.warning),
                ("no", "✗ No", palette.danger),
            ];

            crate::profile::kink_columns(ui, overview_width, |cols| {
                for (col_idx, (choice, title, color)) in kink_cols.iter().enumerate() {
                    let ui = &mut cols[col_idx];
                    let comparing = modals.compare_kinks && own_prof.is_some() && !is_self_profile;
                    let mut customs: Vec<(String, String, String, Vec<SubKinkRow>)> = prof
                        .custom_kinks
                        .iter()
                        .filter(|k| k.choice == *choice)
                        .map(|k| {
                            let key = format!("{}:c:{}", prof.id, k.id);
                            let children: Vec<SubKinkRow> = k
                                .children
                                .iter()
                                .filter_map(|cid| {
                                    let cid_str = cid.to_string();
                                    let mk = mappings
                                        .and_then(|m| m.kinks.iter().find(|kk| kk.id == *cid));
                                    let name = mk
                                        .map(|m| m.name.clone())
                                        .unwrap_or_else(|| missing_name.to_owned());
                                    let description =
                                        mk.map(|m| m.description.clone()).unwrap_or_default();
                                    // A subkink usually keeps its own choice in
                                    // `kinks`; when F-List omits it, inherit the
                                    // parent custom kink's choice.
                                    let their_choice = prof
                                        .kinks
                                        .get(&cid_str)
                                        .map(|s| s.as_str())
                                        .unwrap_or(&k.choice);
                                    let highlight = if comparing {
                                        let my_choice = my_preference(*cid);
                                        compare_kink_choice(my_choice, their_choice)
                                            .map(|c| kink_compare_color(c, palette))
                                    } else {
                                        None
                                    };
                                    Some(SubKinkRow {
                                        name,
                                        choice: their_choice.to_string(),
                                        description,
                                        highlight,
                                    })
                                })
                                .collect();
                            (key, k.name.clone(), k.description.clone(), children)
                        })
                        .collect();
                    customs.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));

                    let mut stocks: Vec<(String, String, String, Option<Color32>)> = prof
                        .kinks
                        .iter()
                        .filter(|(_, v)| v.as_str() == *choice)
                        .filter(|(kid, _)| {
                            !kid.parse::<u64>()
                                .map(|id| child_kink_ids.contains(&id))
                                .unwrap_or(false)
                        })
                        .map(|(kid, _)| {
                            let key = format!("{}:s:{kid}", prof.id);
                            let highlight = if comparing {
                                let my_choice = kid.parse().ok().and_then(my_preference);
                                compare_kink_choice(my_choice, *choice)
                                    .map(|c| kink_compare_color(c, palette))
                            } else {
                                None
                            };
                            if let Some(mk) = kid.parse::<u64>().ok().and_then(|id| {
                                mappings.and_then(|m| m.kinks.iter().find(|k| k.id == id))
                            }) {
                                (key, mk.name.clone(), mk.description.clone(), highlight)
                            } else {
                                (key, missing_name.to_owned(), String::new(), highlight)
                            }
                        })
                        .collect();
                    stocks.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));

                    let compact = crate::theme::is_compact(ui.ctx());
                    let count = customs.len() + stocks.len();
                    egui::Frame::new()
                        .fill(palette.sidebar_bg)
                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                        .corner_radius(if compact { 4.0 } else { 6.0 })
                        .inner_margin(egui::Margin::same(if compact { 4 } else { 8 }))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!("{title} ({count})"))
                                    .strong()
                                    .color(*color),
                            );
                            ui.separator();

                            for (key, name, desc, children) in customs {
                                render_kink_card(
                                    ui,
                                    &prof.name,
                                    &key,
                                    &name,
                                    &desc,
                                    true,
                                    modals.expand_all_kinks,
                                    &mut modals.expanded_kinks,
                                    palette,
                                    actions,
                                    None,
                                    &children,
                                );
                            }

                            for (key, name, desc, highlight) in stocks {
                                render_kink_card(
                                    ui,
                                    &prof.name,
                                    &key,
                                    &name,
                                    &desc,
                                    false,
                                    false,
                                    &mut modals.expanded_kinks,
                                    palette,
                                    actions,
                                    highlight,
                                    &[],
                                );
                            }

                            if count == 0 {
                                ui.label(RichText::new("(none)").small().color(palette.text_muted));
                            }
                        });
                }
            });
        }
    }
}
/// A resolved basic kink nested inside a custom kink (a "sub-fetish" / subkink).
struct SubKinkRow {
    name: String,
    choice: String,
    description: String,
    highlight: Option<Color32>,
}

fn kink_choice_color(choice: &str, palette: &ThemePalette) -> Color32 {
    match choice {
        "fave" => Color32::from_rgb(0x66, 0xcc, 0xff),
        "yes" => palette.success,
        "maybe" => palette.warning,
        "no" => palette.danger,
        _ => palette.text_muted,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_kink_card(
    ui: &mut egui::Ui,
    owner: &str,
    key: &str,
    name: &str,
    desc: &str,
    is_custom: bool,
    expand_all: bool,
    toggled_set: &mut HashSet<String>,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
    highlight: Option<Color32>,
    children: &[SubKinkRow],
) {
    // When expand_all is false, toggled_set holds expanded keys.
    // When expand_all is true, toggled_set holds individually collapsed keys.
    let is_expanded = if expand_all {
        !toggled_set.contains(key)
    } else {
        toggled_set.contains(key)
    };
    let has_desc = !desc.trim().is_empty();
    let has_children = !children.is_empty();
    let expandable = has_desc || has_children;

    let (border_col, name_col, fill) = if let Some(hl) = highlight {
        (
            hl,
            hl,
            Color32::from_rgba_unmultiplied(hl.r(), hl.g(), hl.b(), 26),
        )
    } else if is_custom {
        (
            Color32::from_rgba_unmultiplied(0xf2, 0xcd, 0x00, 0x77),
            Color32::from_rgb(0xf2, 0xcd, 0x00),
            palette.panel_bg,
        )
    } else {
        (palette.border, palette.text_primary, palette.panel_bg)
    };

    let compact = crate::theme::is_compact(ui.ctx());
    let resp = egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, border_col))
        .corner_radius(if compact { 3.5 } else { 5.0 })
        .inner_margin(if compact {
            egui::Margin::symmetric(5, 2)
        } else {
            egui::Margin::symmetric(8, 5)
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let arrow = if !expandable {
                ""
            } else if is_expanded {
                "▾ "
            } else {
                "▸ "
            };
            let star = if is_custom { "★ " } else { "" };
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{arrow}{star}{name}"))
                        .strong()
                        .color(name_col),
                )
                .selectable(false)
                .wrap(),
            );
            if is_expanded && has_desc {
                ui.add_space(3.0);
                ui.separator();
                ui.add_space(2.0);
                if let Some((lbl, cm)) = crate::unit_convert::add_label_with_measurement_hover(
                    ui,
                    desc,
                    RichText::new(desc).small().color(palette.text_muted),
                    palette,
                ) {
                    actions.push(ModalAction::VisualizeMeasurement {
                        label: lbl,
                        cm,
                        width_cm: None,
                        owner: Some(owner.to_owned()),
                        subject: Some(name.to_string()),
                        preferred_shape: crate::visualize_modal::infer_profile_shape(
                            Some(name),
                            Gender::None,
                            cm,
                        ),
                        image_url: None,
                    });
                }
            }
            if is_expanded && has_children {
                ui.add_space(2.0);
                for child in children {
                    let child_col = child.highlight.unwrap_or(palette.text_primary);
                    let bullet = kink_choice_color(&child.choice, palette);
                    let row = ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(RichText::new("•").color(bullet));
                        ui.add(
                            egui::Label::new(RichText::new(&child.name).small().color(child_col))
                                .wrap(),
                        );
                    });
                    if !child.description.is_empty() {
                        row.response.on_hover_text(&child.description);
                    }
                }
            }
        })
        .response
        .interact(egui::Sense::click());

    if !is_expanded && expandable {
        resp.clone().on_hover_ui(|ui| {
            ui.set_max_width(360.0);
            ui.label(RichText::new(name).strong().color(name_col));
            ui.separator();
            if has_desc {
                ui.add(egui::Label::new(RichText::new(desc).color(palette.text_primary)).wrap());
            }
            if has_children {
                let names = children
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                ui.label(
                    RichText::new(format!("Sub-kinks: {names}"))
                        .small()
                        .color(palette.text_muted),
                );
            }
        });
    }

    if expandable && resp.clicked() {
        if toggled_set.contains(key) {
            toggled_set.remove(key);
        } else {
            toggled_set.insert(key.to_string());
        }
    }
    ui.add_space(if compact { 1.5 } else { 4.0 });
}
