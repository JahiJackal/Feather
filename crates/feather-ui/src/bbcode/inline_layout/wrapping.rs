use egui::{text::LayoutJob, Align, Galley, Pos2, Response, Sense, Ui};

/// Like egui's wrapped Label, reserve preceding widgets on the first row only.
pub(super) fn indent_first_row(ui: &Ui, job: &mut LayoutJob) -> bool {
    if job.halign != Align::Min || !ui.layout().main_wrap() {
        return false;
    }
    let indent = ui.cursor().left() - ui.max_rect().left();
    if indent <= 0. {
        return false;
    }
    if let Some(first) = job.sections.first_mut() {
        first.leading_space = indent;
        job.first_row_min_height = ui.cursor().height();
    }
    true
}

pub(super) fn allocate(ui: &mut Ui, galley: &Galley, allocate_rows: bool) -> (Pos2, Response) {
    let sense = Sense::click();
    let halign = galley.job.halign;
    if allocate_rows && halign == Align::Min && !galley.rows.is_empty() {
        // Leave the cursor after the last word, so a following icon can share that row.
        let pos = egui::pos2(ui.max_rect().left(), ui.cursor().top());
        let mut response = ui.allocate_rect(galley.rows[0].rect.translate(pos.to_vec2()), sense);
        for row in &galley.rows[1..] {
            response |= ui.allocate_rect(row.rect.translate(pos.to_vec2()), sense);
        }
        return (pos, response);
    }
    let mut size = galley.size();
    if halign != Align::Min {
        size.x = size.x.max(galley.job.wrap.max_width);
    }
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let pos = match halign {
        Align::Center => rect.center_top(),
        Align::Max => rect.right_top(),
        Align::Min => rect.min,
    };
    (pos, response)
}

/// Reserve the base font height for script-only rows. Center the resulting
/// text within the icon height when an icon fits after the last word.
pub(super) fn normalize_rows(
    galley: &mut std::sync::Arc<egui::Galley>,
    base_row_h: f32,
    section_is_sub: &[bool],
    section_is_sup: &[bool],
    last_height: f32,
) {
    let row_flags = |row: &egui::epaint::text::Row| -> (bool, bool) {
        let mut has_sub = false;
        let mut has_sup = false;
        for g in &row.glyphs {
            let idx = g.section_index as usize;
            if *section_is_sub.get(idx).unwrap_or(&false) {
                has_sub = true;
            }
            if *section_is_sup.get(idx).unwrap_or(&false) {
                has_sup = true;
            }
        }
        if row.glyphs.is_empty() {
            let idx = row.section_index_at_start as usize;
            has_sub = *section_is_sub.get(idx).unwrap_or(&false);
            has_sup = *section_is_sup.get(idx).unwrap_or(&false);
        }
        (has_sub, has_sup)
    };

    let needs_adjust = galley.rows.iter().any(|row| {
        let (has_sub, has_sup) = row_flags(row);
        (has_sub || has_sup) && row.rect.height() < base_row_h - 0.5
    });
    if !needs_adjust
        && galley
            .rows
            .last()
            .is_none_or(|row| row.rect.height() >= last_height)
    {
        return;
    }

    let g = std::sync::Arc::make_mut(galley);
    let mut cursor_y = g.rows.first().map(|r| r.rect.min.y).unwrap_or(0.0);
    let mut mesh_bounds = egui::Rect::NOTHING;

    let count = g.rows.len();
    for (index, row) in g.rows.iter_mut().enumerate() {
        let (has_sub, has_sup) = row_flags(row);
        let old_top = row.rect.min.y;
        let old_h = row.rect.height();
        let script_h = if has_sub || has_sup {
            old_h.max(base_row_h)
        } else {
            old_h
        };
        let target_h = if index + 1 == count {
            script_h.max(last_height)
        } else {
            script_h
        };
        let extra_h = script_h - old_h;
        // Subscript sits at the bottom of the full-height row; superscript stays at the top.
        let inner_dy = if has_sub && !has_sup { extra_h } else { 0.0 };
        let total_dy = (cursor_y - old_top) + inner_dy + (target_h - script_h) * 0.5;

        if total_dy.abs() > 1e-4 {
            for glyph in &mut row.glyphs {
                glyph.pos.y += total_dy;
            }
            row.visuals.mesh.translate(egui::Vec2::new(0.0, total_dy));
            if row.visuals.mesh_bounds.is_positive() {
                row.visuals.mesh_bounds = row
                    .visuals
                    .mesh_bounds
                    .translate(egui::Vec2::new(0.0, total_dy));
            }
        }
        row.rect.min.y = cursor_y;
        row.rect.max.y = cursor_y + target_h;
        if row.visuals.mesh_bounds.is_positive() {
            mesh_bounds = mesh_bounds.union(row.visuals.mesh_bounds);
        }
        cursor_y += target_h;
    }

    g.rect.max.y = cursor_y;
    if mesh_bounds.is_positive() {
        g.mesh_bounds = mesh_bounds;
    }
}
