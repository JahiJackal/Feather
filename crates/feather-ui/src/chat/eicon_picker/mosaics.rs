use crate::media::ImageCache;
use crate::theme::ThemePalette;
use egui::{vec2, Rect, ScrollArea, Sense, Ui, Vec2};
use fchat_bbcode::mosaic::Mosaic;
use fchat_protocol::eicon_url;
use fchat_storage::GeneralSettings;

pub(crate) fn save_mosaic_button(ui: &mut Ui, text: &str) -> Option<String> {
    let mosaic = Mosaic::parse(text)?;
    if ui
        .button("Save as mosaic")
        .on_hover_text("Save to Eicon Picker → Mosaics for all characters")
        .clicked()
    {
        ui.close_menu();
        return Some(mosaic.bbcode());
    }
    None
}

pub(crate) fn save_mosaic(general: &mut GeneralSettings, code: String) {
    if !general
        .eicon_mosaics
        .iter()
        .any(|saved| saved.eq_ignore_ascii_case(&code))
    {
        general.eicon_mosaics.insert(0, code);
    }
}

pub(super) enum Action {
    Insert(usize),
    Remove(usize),
}

pub(super) fn show(
    ui: &mut Ui,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
) -> Option<Action> {
    let saved = &general.eicon_mosaics;
    if saved.is_empty() {
        ui.add_space(24.);
        ui.vertical_centered(|ui| {
            ui.heading("No saved mosaics");
            ui.add_space(6.);
            ui.label("Select two or more eicons in a message or draft, then right-click and choose “Save as mosaic”.");
        });
        return None;
    }
    ui.label("Click to append to your message • Right-click to remove");
    ui.add_space(6.);
    let mut action = None;
    let scroll = ui.spacing().scroll;
    let width = ui.available_width() - scroll.allocated_width().max(scroll.bar_width + 2.);
    let gap = 8.;
    let cols = ((width + gap) / 130.).floor().max(1.) as usize;
    let card_size = vec2(((width + gap) / cols as f32 - gap).floor(), 132.);
    ui.spacing_mut().item_spacing = Vec2::splat(gap);
    ScrollArea::vertical().id_salt("mosaic_grid").show_rows(
        ui,
        card_size.y,
        saved.len().div_ceil(cols),
        |ui, rows| {
            for row in rows {
                ui.horizontal(|ui| {
                    for idx in row * cols..((row + 1) * cols).min(saved.len()) {
                        let (rect, response) = ui.allocate_exact_size(card_size, Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let border = if response.hovered() {
                            palette.accent
                        } else {
                            palette.border
                        };
                        ui.painter().rect(
                            rect,
                            6.,
                            palette.sidebar_bg,
                            (1., border),
                            egui::StrokeKind::Inside,
                        );
                        if let Some(mosaic) = Mosaic::parse(&saved[idx]) {
                            preview(
                                ui,
                                rect.shrink(8.),
                                &mosaic,
                                general.animated_eicons,
                                palette,
                                images,
                            );
                            if response.clicked() {
                                action = Some(Action::Insert(idx));
                            }
                        }
                        response.context_menu(|ui| {
                            if ui.button("Remove mosaic").clicked() {
                                action = Some(Action::Remove(idx));
                                ui.close_menu();
                            }
                        });
                        response.on_hover_ui(|ui| {
                            ui.set_max_width(320.);
                            ui.label(&saved[idx]);
                        });
                    }
                });
            }
        },
    );
    action
}

fn preview(
    ui: &Ui,
    bounds: Rect,
    mosaic: &Mosaic<'_>,
    animated: bool,
    palette: &ThemePalette,
    images: &mut ImageCache,
) {
    let width = mosaic.rows.iter().map(Vec::len).max().unwrap_or(1) as f32;
    let height = mosaic.rows.len() as f32;
    let side = (bounds.width() / width)
        .min(bounds.height() / height)
        .min(super::EICON_TILE_SIZE);
    let origin = bounds.center() - vec2(width, height) * (side / 2.);
    for (y, row) in mosaic.rows.iter().enumerate() {
        for (x, name) in row.iter().enumerate() {
            let tile =
                Rect::from_min_size(origin + vec2(x as f32, y as f32) * side, Vec2::splat(side));
            if let Some(tex) = images.get_or_load(ui.ctx(), &eicon_url(name, animated)) {
                egui::Image::new((tex.id(), tile.size())).paint_at(ui, tile);
            } else {
                ui.painter().rect_filled(tile, 0., palette.panel_bg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_again_deduplicates_without_losing_orientation() {
        let mut settings = GeneralSettings::default();
        let row = "[eicon]a[/eicon][eicon]b[/eicon]";
        save_mosaic(&mut settings, row.into());
        save_mosaic(&mut settings, row.to_uppercase());
        save_mosaic(&mut settings, row.replace("][", "]\n["));
        assert_eq!(settings.eicon_mosaics.len(), 2);
    }
}
