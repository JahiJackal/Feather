use crate::theme::ThemePalette;
use egui::{Color32, Response, Sense, Stroke, Vec2};

/// Render a unified, self-contained single-line search/filter input at `rect` with an inline
/// `✕` clear button on the right when non-empty.
///
/// Draws its frame with `StrokeKind::Inside` so hover/focus outlines never expand past `rect`
/// and never clip against parent container bounds.
pub fn show_search_input(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    value: &mut String,
    hint: &str,
    palette: &ThemePalette,
) -> Response {
    let id = ui.make_persistent_id(("log_viewer_search_box", hint));
    let has_text = !value.is_empty();
    let clear_size = (rect.height() - 6.0).clamp(16.0, 20.0);
    let pad_x = 8.0_f32;
    let clear_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - pad_x * 0.5 - clear_size * 0.5 - 2.0, rect.center().y),
        Vec2::splat(clear_size),
    );
    let text_right = if has_text {
        (clear_rect.left() - 4.0).max(rect.left() + pad_x + 20.0)
    } else {
        (rect.right() - pad_x).max(rect.left() + pad_x + 20.0)
    };
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + pad_x, rect.top() + 2.0),
        egui::pos2(text_right, rect.bottom() - 2.0),
    );

    // Paint background first; stroke is painted after we know hover/focus state.
    let bg_shape_idx = ui.painter().add(egui::Shape::Noop);
    let box_hovered = ui.rect_contains_pointer(rect);

    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(text_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    text_ui.set_clip_rect(text_rect.intersect(ui.clip_rect()));
    let edit_resp = text_ui.add(
        egui::TextEdit::singleline(value)
            .frame(false)
            .hint_text(hint)
            .desired_width(text_rect.width().max(20.0)),
    );

    let mut clear_clicked = false;
    if has_text {
        let clear_resp = ui.interact(clear_rect, id.with("clear"), Sense::click());
        if clear_resp.hovered() {
            ui.painter()
                .rect_filled(clear_rect, clear_size * 0.5, palette.button_hover_bg());
        }
        let icon_col = if clear_resp.hovered() {
            palette.text_primary
        } else {
            palette.text_muted
        };
        let galley = ui.painter().layout_no_wrap(
            "✕".to_string(),
            egui::FontId::proportional(11.0),
            icon_col,
        );
        let pos = egui::pos2(
            clear_rect.center().x - galley.size().x * 0.5,
            clear_rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(pos, galley, icon_col);
        if clear_resp.on_hover_text("Clear").clicked() {
            clear_clicked = true;
        }
    }

    if clear_clicked {
        value.clear();
        edit_resp.request_focus();
    }

    let focused = edit_resp.has_focus();
    let border_col = if focused {
        palette.accent
    } else if box_hovered || edit_resp.hovered() {
        palette.accent_hover
    } else {
        palette.border
    };
    let border_w = if focused { 1.5_f32 } else { 1.0_f32 };
    let fill = if palette.dark {
        Color32::from_rgba_unmultiplied(
            palette.body_bg.r(),
            palette.body_bg.g(),
            palette.body_bg.b(),
            235,
        )
    } else {
        palette.body_bg
    };

    ui.painter().set(
        bg_shape_idx,
        egui::epaint::RectShape::new(
            rect,
            egui::CornerRadius::same(5),
            fill,
            Stroke::new(border_w, border_col),
            egui::StrokeKind::Inside,
        ),
    );

    // Clicking anywhere on the padding area of the search box focuses the text input.
    if !clear_clicked && box_hovered && ui.input(|i| i.pointer.primary_clicked()) && !focused {
        edit_resp.request_focus();
    }

    edit_resp
}

/// Recommended height for a single-line search input that adapts cleanly to the active font size.
pub fn search_input_height(ui: &egui::Ui) -> f32 {
    (ui.text_style_height(&egui::TextStyle::Body) + 10.0).max(26.0)
}
