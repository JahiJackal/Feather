//! Imperial <-> Metric measurement detection and hover conversion tooltips
//! for chat messages, BBCode profiles, and profile Info fields.

use crate::theme::ThemePalette;
use egui::text::CCursor;
use egui::{Galley, Pos2, RichText, Stroke, Ui};
mod parser;
pub use parser::{find_measurements, MeasurementMatch};

/// Find the measurement covering `char_idx` inside `text`, if any.
pub fn find_measurement_at_char(text: &str, char_idx: usize) -> Option<MeasurementMatch> {
    find_measurements(text)
        .into_iter()
        .find(|m| char_idx >= m.char_start && char_idx <= m.char_end)
}

/// Paint a subtle accent underline under the hovered measurement inside `galley` and show a
/// conversion tooltip at the mouse pointer. Only parses when `resp.hovered()` is true.
pub fn show_measurement_hover_on_galley(
    ui: &Ui,
    resp: &egui::Response,
    galley_pos: Pos2,
    galley: &Galley,
    text: &str,
    palette: &ThemePalette,
) {
    if !resp.hovered() || !text.bytes().any(|b| b.is_ascii_digit()) {
        return;
    }
    let Some(hover_pos) = ui.ctx().input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let local = hover_pos - galley_pos;
    let char_idx = galley
        .cursor_from_pos(local)
        .ccursor
        .index
        .min(text.chars().count());
    let Some(m) = find_measurement_at_char(text, char_idx) else {
        return;
    };

    // Subtle underline on the hovered measurement span so it's clear what's being converted
    let min_c = galley.from_ccursor(CCursor::new(m.char_start));
    let max_c = galley.from_ccursor(CCursor::new(m.char_end));
    let r_start = min_c.rcursor.row.min(galley.rows.len().saturating_sub(1));
    let r_end = max_c.rcursor.row.min(galley.rows.len().saturating_sub(1));
    let stroke = Stroke::new(1.4_f32, palette.accent_hover);
    for r in r_start..=r_end {
        let row = &galley.rows[r];
        let x0 = if r == r_start {
            row.x_offset(min_c.rcursor.column)
        } else {
            row.rect.min.x
        };
        let x1 = if r == r_end {
            row.x_offset(max_c.rcursor.column)
        } else {
            row.rect.max.x
        };
        if x1 > x0 {
            let y = galley_pos.y + row.rect.max.y;
            ui.painter().line_segment(
                [
                    Pos2::new(galley_pos.x + x0, y),
                    Pos2::new(galley_pos.x + x1, y),
                ],
                stroke,
            );
        }
    }

    egui::show_tooltip_at_pointer(
        ui.ctx(),
        ui.layer_id(),
        egui::Id::new("fchat_rs_unit_convert_tooltip"),
        |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("📏").color(palette.accent_hover));
                ui.label(
                    RichText::new(&m.original)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.label(RichText::new("→").color(palette.text_muted));
                ui.label(
                    RichText::new(&m.converted)
                        .strong()
                        .color(palette.accent_hover),
                );
            });
        },
    );
}

/// Capture any length measurement right-clicked inside `galley` so the context menu can offer
/// a "Visualise" option even after the mouse moves into the popup menu.
pub fn capture_rclick_length_measurement(
    ui: &Ui,
    resp: &egui::Response,
    galley_pos: Pos2,
    galley: &Galley,
    text: &str,
) {
    if !resp.secondary_clicked() {
        return;
    }
    let key = resp.id.with("unit_rclick_len");
    let found = ui
        .ctx()
        .input(|i| i.pointer.interact_pos())
        .and_then(|pos| {
            let local = pos - galley_pos;
            let char_idx = galley
                .cursor_from_pos(local)
                .ccursor
                .index
                .min(text.chars().count());
            find_measurement_at_char(text, char_idx)
        })
        .and_then(|m| m.length_cm.map(|cm| (m.original, cm)));

    ui.ctx().data_mut(|d| {
        if let Some(pair) = found {
            d.insert_temp(key, pair);
        } else {
            d.remove_temp::<(String, f64)>(key);
        }
    });
}

/// Read the length measurement `(label, cm)` captured when `resp` was right-clicked.
pub fn get_rclick_length_measurement(ctx: &egui::Context, id: egui::Id) -> Option<(String, f64)> {
    ctx.data(|d| d.get_temp::<(String, f64)>(id.with("unit_rclick_len")))
}

/// Render a wrapped label (used in Profile Info tab & expanded Kinks) that shows Imperial <-> Metric
/// hover tooltips AND a right-click context menu with "Visualise" when a length measurement is clicked.
/// Returns `Some((label, cm))` if the user clicked "Visualise".
pub fn add_label_with_measurement_hover(
    ui: &mut Ui,
    text: &str,
    rt: RichText,
    palette: &ThemePalette,
) -> Option<(String, f64)> {
    add_label_with_measurement_hover_and_fallback(ui, text, rt, palette, None)
}

/// Same as `add_label_with_measurement_hover`, plus an optional fallback `(label, cm)` offered
/// on right-click when no explicit unit is detected (e.g. assuming inches for bare numbers in
/// Penis Length / Girth / Diameter profile fields).
pub fn add_label_with_measurement_hover_and_fallback(
    ui: &mut Ui,
    text: &str,
    rt: RichText,
    palette: &ThemePalette,
    bare_inches_fallback: Option<(String, f64)>,
) -> Option<(String, f64)> {
    let wrap_w = ui.available_width().max(24.0);
    let galley = egui::WidgetText::from(rt).into_galley(
        ui,
        Some(egui::TextWrapMode::Wrap),
        wrap_w,
        egui::TextStyle::Body,
    );
    let (rect, resp) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
    ui.painter()
        .galley(rect.min, galley.clone(), palette.text_primary);
    show_measurement_hover_on_galley(ui, &resp, rect.min, &galley, text, palette);
    capture_rclick_length_measurement(ui, &resp, rect.min, &galley, text);

    let mut visualize_req: Option<(String, f64)> = None;
    let resp_id = resp.id;
    let text_owned = text.to_string();
    resp.context_menu(|ui| {
        if let Some((lbl, cm)) = get_rclick_length_measurement(ui.ctx(), resp_id) {
            if ui.button(format!("📏 Visualise \"{lbl}\"")).clicked() {
                visualize_req = Some((lbl, cm));
                ui.close_menu();
            }
            ui.separator();
        } else if let Some((lbl, cm)) = bare_inches_fallback.clone() {
            if ui
                .button(format!("📏 Visualise \"{lbl}\" (assume inches)"))
                .clicked()
            {
                visualize_req = Some((lbl, cm));
                ui.close_menu();
            }
            ui.separator();
        }
        if ui.button("📋 Copy").clicked() {
            ui.ctx().copy_text(text_owned.clone());
            ui.close_menu();
        }
    });
    visualize_req
}

#[cfg(test)]
mod tests;

/// Parse a BBCode URL label of the form `"Visualiser: <size>"` (or `"Visualizer: <size>"`,
/// case-insensitive). Returns `(measurement_label, length_cm, converted_tooltip)` when valid.
pub fn parse_visualiser_link_label(label: &str) -> Option<(String, f64, String)> {
    let trimmed = label.trim();
    let low = trimmed.to_ascii_lowercase();
    let rest = if low.starts_with("visualiser:") {
        trimmed["visualiser:".len()..].trim()
    } else if low.starts_with("visualizer:") {
        trimmed["visualizer:".len()..].trim()
    } else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    let m = find_measurements(rest)
        .into_iter()
        .find(|m| m.length_cm.is_some())?;
    let cm = m.length_cm?;
    Some((rest.to_string(), cm, m.converted))
}
