//! Profile Gallery category tabs (F-List's multi-gallery feature).

use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Stroke};
use fchat_protocol::{CharacterGallery, CharacterImage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectedGallery {
    All,
    Gallery(u64),
}

/// Resolves which gallery tab should be active for a character.
///
/// - When the character has 0 or 1 gallery, returns `SelectedGallery::All` (flat view, no tab bar).
/// - When the character has multiple galleries, keeps the user's current selection if still valid,
///   otherwise defaults to the first gallery (matching F-List's web UI).
pub fn resolve_selected_gallery(
    galleries: &[CharacterGallery],
    current: Option<SelectedGallery>,
) -> SelectedGallery {
    if galleries.len() <= 1 {
        return SelectedGallery::All;
    }
    match current {
        Some(SelectedGallery::All) => SelectedGallery::All,
        Some(SelectedGallery::Gallery(gid)) if galleries.iter().any(|g| g.id == gid) => {
            SelectedGallery::Gallery(gid)
        }
        _ => SelectedGallery::Gallery(galleries[0].id),
    }
}

/// Filters `images` to only those belonging to `selected` gallery (or all images if `All`).
pub fn filter_gallery_images(
    images: &[CharacterImage],
    selected: SelectedGallery,
) -> Vec<CharacterImage> {
    match selected {
        SelectedGallery::All => images.to_vec(),
        SelectedGallery::Gallery(gid) => images
            .iter()
            .filter(|img| img.gallery_id == Some(gid))
            .cloned()
            .collect(),
    }
}

/// Renders the gallery category tab pills when a character has more than one gallery.
/// Returns `true` if the active gallery selection changed.
pub fn render_gallery_tabs_bar(
    ui: &mut egui::Ui,
    max_content_w: f32,
    galleries: &[CharacterGallery],
    total_images: usize,
    selected: &mut SelectedGallery,
    palette: &ThemePalette,
) -> bool {
    if galleries.len() <= 1 {
        return false;
    }

    let scroll_reserve = ui.spacing().scroll.bar_width
        + ui.spacing().scroll.bar_inner_margin
        + ui.spacing().scroll.bar_outer_margin
        + 10.0;
    let usable_w = (max_content_w - scroll_reserve).max(180.0).floor();
    let mut changed = false;

    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let bar_inner_w = (usable_w - 18.0).max(160.0);
            ui.set_width(bar_inner_w);
            ui.set_max_width(bar_inner_w);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
                for g in galleries {
                    let is_active = *selected == SelectedGallery::Gallery(g.id);
                    let label = format!("{} ({})", g.name, g.count);
                    if gallery_tab_pill(ui, &label, is_active, palette).clicked() && !is_active {
                        *selected = SelectedGallery::Gallery(g.id);
                        changed = true;
                    }
                }
                let all_active = *selected == SelectedGallery::All;
                let all_label = format!("All ({total_images})");
                if gallery_tab_pill(ui, &all_label, all_active, palette).clicked() && !all_active {
                    *selected = SelectedGallery::All;
                    changed = true;
                }
            });
        });

    ui.add_space(6.0);
    changed
}

fn gallery_tab_pill(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    palette: &ThemePalette,
) -> egui::Response {
    let text = if active {
        RichText::new(label)
            .small()
            .family(bold_font_family())
            .color(Color32::WHITE)
    } else {
        RichText::new(label).small().color(palette.text_primary)
    };
    ui.add(
        egui::Button::new(text)
            .fill(if active {
                palette.accent
            } else {
                palette.panel_bg
            })
            .stroke(Stroke::new(
                1.0_f32,
                if active {
                    palette.accent_hover
                } else {
                    palette.border
                },
            ))
            .corner_radius(12.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_gallery(id: u64, name: &str, count: usize) -> CharacterGallery {
        CharacterGallery {
            id,
            name: name.to_string(),
            count,
        }
    }

    fn mk_img(id: u64, gallery_id: Option<u64>) -> CharacterImage {
        CharacterImage {
            id,
            extension: "png".to_string(),
            description: String::new(),
            width: 100,
            height: 100,
            sort_order: 0,
            gallery_id,
        }
    }

    #[test]
    fn resolve_selected_gallery_defaults_to_first_when_multiple() {
        let one = vec![mk_gallery(1, "Main", 3)];
        assert_eq!(resolve_selected_gallery(&one, None), SelectedGallery::All);

        let many = vec![mk_gallery(6070, "Default Size", 51), mk_gallery(6071, "XXL", 16)];
        assert_eq!(
            resolve_selected_gallery(&many, None),
            SelectedGallery::Gallery(6070)
        );
        assert_eq!(
            resolve_selected_gallery(&many, Some(SelectedGallery::Gallery(6071))),
            SelectedGallery::Gallery(6071)
        );
        assert_eq!(
            resolve_selected_gallery(&many, Some(SelectedGallery::All)),
            SelectedGallery::All
        );
        // Invalid stale gallery ID falls back to first gallery
        assert_eq!(
            resolve_selected_gallery(&many, Some(SelectedGallery::Gallery(9999))),
            SelectedGallery::Gallery(6070)
        );
    }

    #[test]
    fn filter_gallery_images_splits_by_gallery_id() {
        let imgs = vec![
            mk_img(1, Some(6070)),
            mk_img(2, Some(6071)),
            mk_img(3, Some(6070)),
        ];
        let g1 = filter_gallery_images(&imgs, SelectedGallery::Gallery(6070));
        assert_eq!(g1.iter().map(|i| i.id).collect::<Vec<_>>(), vec![1, 3]);
        let g2 = filter_gallery_images(&imgs, SelectedGallery::Gallery(6071));
        assert_eq!(g2.iter().map(|i| i.id).collect::<Vec<_>>(), vec![2]);
        let all = filter_gallery_images(&imgs, SelectedGallery::All);
        assert_eq!(all.len(), 3);
    }
}
