use super::{categories, reorder, ImageCache, ThemePalette};
use egui::{Color32, Vec2};
use fchat_protocol::eicon_url;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_eicon_tile(
    ui: &mut egui::Ui,
    name: &str,
    is_char_pinned: bool,
    is_global_pinned: bool,
    show_pin_border: bool,
    has_character: bool,
    animated: bool,
    palette: &ThemePalette,
    images: &mut ImageCache,
    drag: Option<(&mut reorder::DragTracker, reorder::ReorderScope)>,
    picked_eicon: &mut Option<(String, bool)>,
    category_item: &mut Option<categories::Item>,
    toggle_pin: &mut Option<(String, bool)>,
) {
    let url = eicon_url(name, animated);
    let badge_note = match (is_char_pinned, is_global_pinned) {
        (true, true) => " (Character & Global Pin)",
        (true, false) => " (Character Pin)",
        (false, true) => " (Global Pin)",
        (false, false) => "",
    };
    let tooltip = format!("{name}{badge_note}");

    // Fixed 50x50 cell (uniform size so the grid can be virtualized and only visible tiles load).
    let sense = if drag.is_some() {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(50.0), sense);
    let dragging = drag.as_ref().is_some_and(|(d, _)| d.active.is_some());
    let resp = if dragging {
        resp
    } else {
        resp.on_hover_text(&tooltip)
    };

    if let Some(tex) = images.get_or_load(ui.ctx(), &url) {
        egui::Image::new((tex.id(), Vec2::splat(50.0)))
            .corner_radius(0.0)
            .paint_at(ui, rect);
    } else {
        ui.painter().rect_filled(rect, 4.0, palette.sidebar_bg);
        ui.painter().rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0_f32, palette.border),
            egui::StrokeKind::Inside,
        );
    }

    if show_pin_border && (is_char_pinned || is_global_pinned) {
        let stroke_col = if is_char_pinned {
            palette.accent
        } else {
            Color32::from_rgb(235, 190, 75)
        };
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0_f32, stroke_col),
            egui::StrokeKind::Inside,
        );
    }

    if let Some((tracker, scope)) = drag {
        tracker.handle_tile(ui, rect, &resp, name, scope, palette);
    }

    if resp.clicked() && !dragging {
        let keep_open = ui.input(|i| i.modifiers.shift);
        *picked_eicon = Some((name.to_string(), keep_open));
    }

    resp.context_menu(|ui| {
        if ui.button("Pin to category...").clicked() {
            *category_item = Some(categories::Item::Eicon(name.to_owned()));
            ui.close_menu();
        }
        if has_character {
            let lbl = if is_char_pinned {
                format!("📌 Unpin {name} for this character")
            } else {
                format!("📌 Pin {name} for this character")
            };
            if ui.button(lbl).clicked() {
                *toggle_pin = Some((name.to_string(), false));
                ui.close_menu();
            }
        }
        let glbl = if is_global_pinned {
            format!("🌐 Unpin {name} for all characters")
        } else {
            format!("🌐 Pin {name} for all characters")
        };
        if ui.button(glbl).clicked() {
            *toggle_pin = Some((name.to_string(), true));
            ui.close_menu();
        }
    });
}
