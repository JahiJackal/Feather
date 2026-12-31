use super::ProfileView;
use crate::fonts::bold_font_family;
use crate::modals::ModalAction;
use egui::{Color32, RichText};
use fchat_protocol::{Gender, MappingList};

impl ProfileView<'_> {
    pub(super) fn info(&mut self, ui: &mut egui::Ui, main_w: f32) {
        let prof = self.prof;
        let session = &mut self.session;
        let general = &mut *self.general;
        let palette = self.palette;
        let mappings = self.mappings;
        let actions = &mut *self.actions;
        if mappings.is_none() && !prof.infotags.is_empty() {
            ui.label("Loading profile fields…");
            return;
        }
        // Categorized multi-column Info layout (matching Horizon's infotags.vue)
        let mut grouped: std::collections::BTreeMap<u64, (String, Vec<(String, String)>)> =
            std::collections::BTreeMap::new();
        for (k, v) in &prof.infotags {
            let tag_id = k.parse::<u64>().ok();
            let meta = tag_id.and_then(|id| mappings.and_then(|m| m.infotags.get(&id)));
            let group_id = meta.map(|it| it.group_id).unwrap_or(u64::MAX);
            let group_name = mappings
                .and_then(|m| m.infotag_groups.get(&group_id))
                .cloned()
                .unwrap_or_else(|| "Other Details".to_string());
            let label = meta
                .map(|it| it.name.clone())
                .unwrap_or_else(|| tag_id.map_or_else(|| k.clone(), |_| "Unknown field".into()));
            let val = resolve_infotag_value(tag_id, v, mappings);
            if val.trim().is_empty() {
                continue;
            }
            grouped
                .entry(group_id)
                .or_insert_with(|| (group_name, Vec::new()))
                .1
                .push((label, val));
        }

        if grouped.is_empty() {
            ui.label(
                RichText::new("No profile info fields set.")
                    .family(crate::fonts::italic_font_family())
                    .color(palette.text_muted),
            );
        } else {
            let mut groups: Vec<(String, Vec<(String, String)>)> = grouped
                .into_values()
                .map(|(gname, mut items)| {
                    items.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                    (gname, items)
                })
                .collect();
            let cols_count = if main_w >= 860.0 {
                groups.len().clamp(1, 4)
            } else if main_w >= 540.0 {
                groups.len().clamp(1, 2)
            } else {
                1
            };

            // Check across all infotags for combined Penis Length + Girth/Diameter
            // and parse FPM metadata for custom Feather Visualiser images.
            let prof_fpm = fchat_protocol::parse_fpm_metadata(&prof.description);
            let all_info_items: Vec<(String, String)> = groups
                .iter()
                .flat_map(|(_, items)| items.iter().cloned())
                .collect();
            let combined_penis =
                crate::profile::measurements::extract_combined_penis_measurement(&all_info_items);

            // Distribute groups across discrete columns cleanly
            let mut col_buckets: Vec<Vec<(String, Vec<(String, String)>)>> =
                vec![Vec::new(); cols_count];
            for (idx, g) in groups.drain(..).enumerate() {
                col_buckets[idx % cols_count].push(g);
            }

            ui.columns(cols_count, |cols| {
                            for (c_idx, bucket) in col_buckets.into_iter().enumerate() {
                                let ui = &mut cols[c_idx];
                                for (group_name, items) in bucket {
                                    // Place the combined Penis Compare button immediately after the
                                    // last Penis Length/Girth/Diameter row in this group.
                                    let last_penis_field_idx = items
                                        .iter()
                                        .enumerate()
                                        .rev()
                                        .find(|(_, (l, _))| {
                                            crate::profile::measurements::classify_penis_field(l)
                                                .is_some()
                                        })
                                        .map(|(idx, _)| idx);
                                    let group_has_penis_len = items.iter().any(|(l, _)| {
                                        crate::profile::measurements::classify_penis_field(l)
                                            == Some(
                                                crate::profile::measurements::PenisFieldKind::Length,
                                            )
                                    });
                                    let prof_gender = session
                                        .as_deref()
                                        .and_then(|s| {
                                            s.with_character(&prof.name, |c| c.effective_gender())
                                        })
                                        .unwrap_or(Gender::None);
                                    let compact = general.is_compact_ui();
                                    egui::Frame::new()
                                        .fill(palette.panel_bg)
                                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                                        .corner_radius(if compact { 4.0 } else { 6.0 })
                                        .inner_margin(egui::Margin::same(if compact { 5 } else { 10 }))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new(&group_name)
                                                    .family(bold_font_family())
                                                    .size((general.font_size + 0.5).max(13.5))
                                                    .color(palette.accent_hover),
                                            );
                                            ui.separator();
                                            ui.add_space(if compact { 1.0 } else { 2.0 });
                                            for (item_idx, (label, val)) in items.iter().enumerate() {
                                                ui.label(
                                                    RichText::new(label)
                                                        .small()
                                                        .family(bold_font_family())
                                                        .color(palette.text_muted),
                                                );
                                                let bare_fallback = if crate::profile::measurements::classify_penis_field(label).is_some() {
                                                    crate::profile::measurements::parse_bare_inches_fallback(val)
                                                } else {
                                                    None
                                                };
                                                if let Some((lbl, cm)) =
                                                    crate::unit_convert::add_label_with_measurement_hover_and_fallback(
                                                        ui,
                                                        val,
                                                        RichText::new(val)
                                                            .color(palette.text_primary),
                                                        palette,
                                                        bare_fallback,
                                                    )
                                                {
                                                    let preferred_shape =
                                                        crate::visualize_modal::infer_profile_shape(
                                                            Some(label),
                                                            prof_gender,
                                                            cm,
                                                        );
                                                    let fpm_img = if crate::profile::measurements::is_height_field(label) {
                                                        prof_fpm.feather_height_img.clone()
                                                    } else if crate::profile::measurements::classify_penis_field(label)
                                                        == Some(crate::profile::measurements::PenisFieldKind::Length)
                                                    {
                                                        prof_fpm.feather_penis_img.clone()
                                                    } else {
                                                        None
                                                    };
                                                    actions.push(
                                                        ModalAction::VisualizeMeasurement {
                                                            label: lbl,
                                                            cm,
                                                            width_cm: None,
                                                            owner: Some(prof.name.clone()),
                                                            subject: Some(
                                                                crate::profile::measurements::format_profile_subject(
                                                                    &prof.name,
                                                                    label,
                                                                ),
                                                            ),
                                                            preferred_shape,
                                                            image_url: fpm_img,
                                                        },
                                                    );
                                                }

                                                // Compare button directly below Height
                                                if crate::profile::measurements::is_height_field(label) {
                                                    if let Some(m) = crate::unit_convert::find_measurements(val)
                                                        .into_iter()
                                                        .find(|m| m.length_cm.is_some_and(|c| c > 0.0))
                                                    {
                                                        if let Some(cm) = m.length_cm {
                                                            ui.add_space(2.0);
                                                            let btn_text = format!(
                                                                "📏 Compare Height ({})",
                                                                crate::visualiser::stage::format_short_imperial(cm),
                                                            );
                                                            if ui
                                                                .add(
                                                                    egui::Button::new(
                                                                        RichText::new(btn_text)
                                                                            .small()
                                                                            .family(bold_font_family())
                                                                            .color(Color32::WHITE),
                                                                    )
                                                                    .fill(palette.accent)
                                                                    .corner_radius(5.0),
                                                                )
                                                                .on_hover_text(format!(
                                                                    "Compare {}'s Height ({}) in the Visualiser",
                                                                    prof.name, m.original
                                                                ))
                                                                .clicked()
                                                            {
                                                                actions.push(
                                                                    ModalAction::OpenProfileCompare {
                                                                        character_name: prof.name.clone(),
                                                                        initial_mode: Some(
                                                                            crate::profile::measurements::ProfileCompareMode::Height,
                                                                        ),
                                                                    },
                                                                );
                                                            }
                                                        }
                                                    }
                                                }

                                                // Penis Compare button directly below the penis data point(s)
                                                if group_has_penis_len
                                                    && last_penis_field_idx == Some(item_idx)
                                                {
                                                    let single_penis = items.iter().find_map(|(l, v)| {
                                                        if crate::profile::measurements::classify_penis_field(l)
                                                            == Some(crate::profile::measurements::PenisFieldKind::Length)
                                                        {
                                                            crate::profile::measurements::extract_cm_or_bare_inches(v)
                                                        } else {
                                                            None
                                                        }
                                                    });
                                                    let penis_btn = if let Some(comb) = &combined_penis {
                                                        Some((
                                                            format!(
                                                                "📏 Compare ({} × {} dia)",
                                                                crate::visualiser::stage::format_short_imperial(comb.length_cm),
                                                                crate::visualiser::stage::format_short_imperial(comb.diameter_cm),
                                                            ),
                                                            format!(
                                                                "Compare {}'s Penis ({} long, {} girth/dia) in the Visualiser",
                                                                prof.name, comb.length_label, comb.girth_or_dia_label
                                                            ),
                                                        ))
                                                    } else {
                                                        single_penis.map(|(lbl, cm)| {
                                                            (
                                                                format!(
                                                                    "📏 Compare Penis ({})",
                                                                    crate::visualiser::stage::format_short_imperial(cm),
                                                                ),
                                                                format!(
                                                                    "Compare {}'s Penis ({lbl}) in the Visualiser",
                                                                    prof.name
                                                                ),
                                                            )
                                                        })
                                                    };
                                                    if let Some((btn_text, hover)) = penis_btn {
                                                        ui.add_space(2.0);
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(btn_text)
                                                                        .small()
                                                                        .family(bold_font_family())
                                                                        .color(Color32::WHITE),
                                                                )
                                                                .fill(palette.accent)
                                                                .corner_radius(5.0),
                                                            )
                                                            .on_hover_text(hover)
                                                            .clicked()
                                                        {
                                                            actions.push(
                                                                ModalAction::OpenProfileCompare {
                                                                    character_name: prof.name.clone(),
                                                                    initial_mode: Some(
                                                                        crate::profile::measurements::ProfileCompareMode::Penis,
                                                                    ),
                                                                },
                                                            );
                                                        }
                                                    }
                                                }
                                                // Volume Compare button directly below Cumshot size
                                                if crate::profile::measurements::is_cumshot_field(label) {
                                                    let vol_amt = prof_fpm
                                                        .feather_cum_vol
                                                        .as_deref()
                                                        .and_then(crate::visualiser::volume::parse_volume_string)
                                                        .or_else(|| {
                                                            crate::visualiser::volume::parse_cumshot_tier(val)
                                                                .map(|t| t.volume())
                                                        });
                                                    if let Some(amt) = vol_amt {
                                                        ui.add_space(2.0);
                                                        let btn_text = format!(
                                                            "💧 Compare Volume ({})",
                                                            crate::visualiser::volume::format_container_summary(amt),
                                                        );
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(btn_text)
                                                                        .small()
                                                                        .family(bold_font_family())
                                                                        .color(Color32::WHITE),
                                                                )
                                                                .fill(palette.accent)
                                                                .corner_radius(5.0),
                                                            )
                                                            .on_hover_text(format!(
                                                                "Compare {}'s Cumshot Volume in the Visualiser",
                                                                prof.name
                                                            ))
                                                            .clicked()
                                                        {
                                                            actions.push(
                                                                ModalAction::OpenProfileCompare {
                                                                    character_name: prof.name.clone(),
                                                                    initial_mode: Some(
                                                                        crate::profile::measurements::ProfileCompareMode::Volume,
                                                                    ),
                                                                },
                                                            );
                                                        }
                                                    }
                                                }
                                                ui.add_space(if compact { 2.0 } else { 5.0 });
                                            }
                                        });
                                    ui.add_space(if compact { 4.0 } else { 8.0 });
                                }
                            }
                        });
        }
    }
}

pub(super) fn resolve_infotag_value(
    tag_id: Option<u64>,
    raw: &str,
    mappings: Option<&MappingList>,
) -> String {
    let (Some(tag_id), Ok(item_id)) = (tag_id, raw.trim().parse::<u64>()) else {
        return raw.to_owned();
    };
    // Age and species are free text even when the sidebar has no metadata yet.
    if matches!(tag_id, 1 | 9) {
        return raw.to_owned();
    }
    let Some(map) = mappings else {
        return "Loading…".into();
    };
    let Some(tag) = map.infotags.get(&tag_id) else {
        return "Unavailable".into();
    };
    if tag.kind != "list" {
        return raw.to_owned();
    }
    map.listitems
        .get(&item_id)
        .filter(|item| tag.list.as_ref() == Some(&item.name))
        .map(|item| item.value.clone())
        .unwrap_or_else(|| "Unavailable".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_protocol::{MappingInfotag, MappingListItem};

    #[test]
    fn profile_list_values_recover_without_refetching_the_profile() {
        let mut map = MappingList::default();
        for (id, list, label) in [
            (3, "gender", "Female"),
            (15, "subdom", "Switch"),
            (41, "position", "Top"),
        ] {
            let item_id = id + 100u64;
            let raw = item_id.to_string();
            let resolve = |map: Option<&MappingList>| resolve_infotag_value(Some(id), &raw, map);
            assert_eq!(resolve(None), "Loading…");
            assert_eq!(resolve(Some(&map)), "Unavailable");
            map.infotags.insert(
                id,
                MappingInfotag {
                    id,
                    kind: "list".into(),
                    list: Some(list.into()),
                    name: list.into(),
                    group_id: 1,
                },
            );
            assert_eq!(resolve(Some(&map)), "Unavailable");
            map.listitems.insert(
                item_id,
                MappingListItem {
                    id: item_id,
                    name: list.into(),
                    value: label.into(),
                },
            );
            assert_eq!(resolve(Some(&map)), label);
        }
        assert_eq!(
            resolve_infotag_value(Some(3), "141", Some(&map)),
            "Unavailable"
        );
    }

    #[test]
    fn numeric_text_and_already_readable_values_are_preserved() {
        let mut map = MappingList::default();
        map.infotags.insert(
            42,
            MappingInfotag {
                id: 42,
                name: "Height".into(),
                kind: "text".into(),
                list: None,
                group_id: 1,
            },
        );
        assert_eq!(resolve_infotag_value(Some(42), "180", Some(&map)), "180");
        assert_eq!(resolve_infotag_value(Some(1), "28", None), "28");
        assert_eq!(resolve_infotag_value(Some(9), "Wolf", None), "Wolf");
        assert_eq!(resolve_infotag_value(Some(3), "Female", None), "Female");
    }
}
