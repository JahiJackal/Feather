use super::{
    icons::chevron,
    viewer::{ImageViewer, ViewerItem},
};
use crate::{
    chat::{MUTED, NAVY, PANEL},
    live::widgets,
    rich::{bold, AMBER, CORAL, SKY, TEXT},
};
use egui::{pos2, vec2, Align2, FontId, Frame, Pos2, Rect, RichText, ScrollArea, Sense, Ui};
use fchat_protocol::{gallery_image_url, gallery_thumb_url, CharacterProfile, MappingList};
use std::collections::{BTreeMap, HashMap};

pub(super) const KINK_LEVELS: [(&str, egui::Color32); 4] = [
    ("Fave", SKY),
    ("Yes", widgets::MINT),
    ("Maybe", AMBER),
    ("No", CORAL),
];

pub(super) fn render_details(
    ui: &mut Ui,
    profile: &CharacterProfile,
    mappings: Option<&MappingList>,
) {
    let mut grouped: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (id_str, raw_val) in &profile.infotags {
        let trimmed = raw_val.trim();
        if trimmed.is_empty() {
            continue;
        }
        let id = id_str.parse::<u64>().ok();
        let (group_name, tag_name, display_val) = match (id, mappings) {
            (Some(id), Some(map)) => match map.infotags.get(&id) {
                Some(tag) => {
                    let group = map
                        .infotag_groups
                        .get(&tag.group_id)
                        .cloned()
                        .unwrap_or_else(|| "Details".into());
                    let val = if tag.kind == "list" {
                        trimmed
                            .parse::<u64>()
                            .ok()
                            .and_then(|item_id| map.listitems.get(&item_id))
                            .map(|item| item.value.clone())
                            .unwrap_or_else(|| trimmed.to_owned())
                    } else {
                        trimmed.to_owned()
                    };
                    (group, tag.name.clone(), val)
                }
                None => ("Details".into(), format!("Field #{id}"), trimmed.to_owned()),
            },
            _ => (
                "Details".into(),
                format!("Field #{id_str}"),
                trimmed.to_owned(),
            ),
        };
        grouped
            .entry(group_name)
            .or_default()
            .push((tag_name, display_val));
    }
    if grouped.is_empty() {
        ui.colored_label(MUTED, "No profile details listed.");
        return;
    }
    for (group, mut rows) in grouped {
        rows.sort_by_cached_key(|a| a.0.to_lowercase());
        ui.add_space(6.0);
        ui.label(RichText::new(group).font(bold(15.0)).color(SKY));
        Frame::new()
            .fill(PANEL)
            .corner_radius(12)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (label, value) in rows {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{label}:"))
                                .font(bold(13.0))
                                .color(MUTED),
                        );
                        ui.label(RichText::new(value).size(14.0).color(TEXT));
                    });
                }
            });
    }
}

pub(super) fn render_kinks_area(
    ui: &mut Ui,
    profile: &CharacterProfile,
    mappings: Option<&MappingList>,
    level: &mut usize,
    swipe_start: &mut Option<Pos2>,
    key: &str,
) {
    *level = (*level).min(KINK_LEVELS.len() - 1);
    let buckets = collect_kink_buckets(profile, mappings);
    let (title, color) = KINK_LEVELS[*level];
    let items = &buckets[*level];

    // Top level switcher card with left/right arrows and page dots
    let (_, card_rect) = ui.allocate_space(vec2(ui.available_width(), 56.0));
    ui.painter().rect_filled(card_rect, 14, PANEL);
    let left_rect = Rect::from_center_size(
        pos2(card_rect.left() + 26.0, card_rect.center().y),
        vec2(44.0, 44.0),
    );
    let right_rect = Rect::from_center_size(
        pos2(card_rect.right() - 26.0, card_rect.center().y),
        vec2(44.0, 44.0),
    );
    if chevron(ui, left_rect, "kink-prev", false, *level > 0) {
        *level -= 1;
    }
    if chevron(
        ui,
        right_rect,
        "kink-next",
        true,
        *level + 1 < KINK_LEVELS.len(),
    ) {
        *level += 1;
    }
    ui.painter().text(
        pos2(card_rect.center().x, card_rect.center().y - 8.0),
        Align2::CENTER_CENTER,
        format!("{title} ({})", items.len()),
        bold(17.0),
        color,
    );
    for (i, (_, dot_color)) in KINK_LEVELS.iter().enumerate() {
        let x = card_rect.center().x + (i as f32 - 1.5) * 14.0;
        let y = card_rect.center().y + 13.0;
        let active = i == *level;
        ui.painter().circle_filled(
            pos2(x, y),
            if active { 4.0 } else { 2.8 },
            if active {
                *dot_color
            } else {
                MUTED.gamma_multiply(0.4)
            },
        );
    }

    // Track discrete horizontal swipe gesture across the kinks viewport
    let area = ui.available_rect_before_wrap();
    detect_kink_swipe(ui, area, level, swipe_start);

    let (title, color) = KINK_LEVELS[*level];
    let items = &buckets[*level];
    ScrollArea::vertical()
        .id_salt(("profile-kinks", key, *level))
        .min_scrolled_height(1.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if items.is_empty() {
                ui.add_space(12.0);
                ui.colored_label(MUTED, format!("No {title} kinks listed."));
                return;
            }
            for (name, detail) in items {
                Frame::new()
                    .fill(PANEL)
                    .corner_radius(10)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .outer_margin(egui::Margin {
                        bottom: 5,
                        ..Default::default()
                    })
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 2.0).max(1.0));
                        ui.label(RichText::new(name).font(bold(14.0)).color(color));
                        if !detail.is_empty() {
                            ui.label(
                                RichText::new(detail)
                                    .font(FontId::proportional(13.0))
                                    .color(TEXT),
                            );
                        }
                    });
            }
        });
}

fn detect_kink_swipe(ui: &Ui, area: Rect, level: &mut usize, swipe_start: &mut Option<Pos2>) {
    let (pressed, released, pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.interact_pos(),
        )
    });
    if pressed {
        *swipe_start = pos.filter(|p| area.contains(*p));
    }
    if released {
        if let (Some(start), Some(end)) = (swipe_start.take(), pos) {
            let delta = end - start;
            if delta.x.abs() >= 56.0 && delta.x.abs() > delta.y.abs() * 1.4 {
                if delta.x < 0.0 && *level + 1 < KINK_LEVELS.len() {
                    *level += 1;
                } else if delta.x > 0.0 && *level > 0 {
                    *level -= 1;
                }
            }
        }
    }
}

fn collect_kink_buckets(
    profile: &CharacterProfile,
    mappings: Option<&MappingList>,
) -> [Vec<(String, String)>; 4] {
    let kink_names: HashMap<u64, &str> = mappings
        .map(|m| m.kinks.iter().map(|k| (k.id, k.name.as_str())).collect())
        .unwrap_or_default();
    let mut buckets: [Vec<(String, String)>; 4] = Default::default();
    let slot = |choice: &str| match choice {
        "fave" => Some(0),
        "yes" => Some(1),
        "maybe" => Some(2),
        "no" => Some(3),
        _ => None,
    };
    for (id_str, choice) in &profile.kinks {
        if let Some(idx) = slot(choice) {
            let name = id_str
                .parse::<u64>()
                .ok()
                .and_then(|id| kink_names.get(&id).copied())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Kink #{id_str}"));
            buckets[idx].push((name, String::new()));
        }
    }
    for custom in &profile.custom_kinks {
        if let Some(idx) = slot(&custom.choice) {
            let mut detail = custom.description.trim().to_owned();
            if !custom.children.is_empty() {
                let subs: Vec<_> = custom
                    .children
                    .iter()
                    .filter_map(|id| kink_names.get(id).copied())
                    .collect();
                if !subs.is_empty() {
                    if !detail.is_empty() {
                        detail.push_str(" · ");
                    }
                    detail.push_str(&subs.join(", "));
                }
            }
            buckets[idx].push((custom.name.clone(), detail));
        }
    }
    for bucket in &mut buckets {
        bucket.sort_by_cached_key(|a| a.0.to_lowercase());
    }
    buckets
}

pub(super) fn render_images(
    ui: &mut Ui,
    profile: &CharacterProfile,
    media: &mut crate::media::Media,
) -> Option<ImageViewer> {
    if profile.images.is_empty() {
        ui.colored_label(MUTED, "No gallery images.");
        return None;
    }
    let mut picked = None;
    let width = ui.available_width();
    let cols = if width >= 540.0 { 3 } else { 2 };
    let gap = 8.0;
    let cell_w = ((width - gap * (cols as f32 - 1.0)) / cols as f32).max(96.0);
    for (row_idx, chunk) in profile.images.chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (col_idx, img) in chunk.iter().enumerate() {
                let index = row_idx * cols + col_idx;
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(cell_w, cell_w + 26.0), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                ui.painter().rect_filled(rect, 12, PANEL);
                let thumb_rect = Rect::from_min_size(
                    rect.min + vec2(6.0, 6.0),
                    vec2(cell_w - 12.0, cell_w - 12.0),
                );
                let thumb = gallery_thumb_url(img.id, &img.extension);
                if !media.paint_url(ui, &thumb, thumb_rect, 8) {
                    ui.painter().rect_filled(thumb_rect, 8, NAVY);
                    ui.painter().text(
                        thumb_rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{}×{}", img.width, img.height),
                        FontId::proportional(13.0),
                        MUTED,
                    );
                }
                let caption = if img.description.trim().is_empty() {
                    format!("{}×{}", img.width, img.height)
                } else {
                    img.description.trim().to_owned()
                };
                widgets::line(
                    ui,
                    Rect::from_min_max(
                        pos2(rect.left() + 8.0, thumb_rect.bottom() + 2.0),
                        rect.right_bottom() - vec2(8.0, 2.0),
                    ),
                    &caption,
                    FontId::proportional(12.0),
                    TEXT,
                );
                if resp.clicked() {
                    picked = Some(index);
                }
            }
        });
        ui.add_space(gap);
    }
    picked.map(|index| {
        let items = profile
            .images
            .iter()
            .map(|img| ViewerItem {
                url: gallery_image_url(img.id, &img.extension),
                caption: img.description.trim().to_owned(),
                dims: (img.width > 0 && img.height > 0).then_some((img.width, img.height)),
            })
            .collect();
        ImageViewer::gallery(items, index)
    })
}
