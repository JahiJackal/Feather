use super::{
    sel_state_id, serialize_all_atoms, serialize_atoms_range, GlobalBBCodeSelection, SelPoint,
    SelectableAtom,
};
use crate::theme::ThemePalette;
use egui::text::CCursor;
use egui::{Color32, Pos2, Rect, Stroke, Ui};

/// Map a screen pointer position to the nearest `(atom_idx, char_offset)` in `atoms`.
fn hit_test_atoms(atoms: &[SelectableAtom], pos: Pos2) -> Option<SelPoint> {
    let mut best: Option<(f32, SelPoint)> = None;

    for (idx, atom) in atoms.iter().enumerate() {
        match atom {
            SelectableAtom::Text {
                rect,
                galley_pos,
                galley,
                text,
                ..
            }
            | SelectableAtom::RichText {
                rect,
                galley_pos,
                galley,
                text,
                ..
            } => {
                let dx = if pos.x < rect.min.x {
                    rect.min.x - pos.x
                } else if pos.x > rect.max.x {
                    pos.x - rect.max.x
                } else {
                    0.0
                };
                let dy = if pos.y < rect.min.y {
                    rect.min.y - pos.y
                } else if pos.y > rect.max.y {
                    pos.y - rect.max.y
                } else {
                    0.0
                };
                // Weight vertical distance higher so dragging horizontally on a row stays on that row
                let dist = dy * 4.0 + dx;
                let char_idx = if pos.y < rect.min.y {
                    0
                } else if pos.y > rect.max.y {
                    text.chars().count()
                } else if let Some(g) = galley {
                    let local = pos - *galley_pos;
                    g.cursor_from_pos(local)
                        .ccursor
                        .index
                        .min(text.chars().count())
                } else {
                    0
                };
                let pt = SelPoint {
                    atom: idx,
                    offset: char_idx,
                };
                if best.is_none_or(|(bd, _)| dist < bd) {
                    best = Some((dist, pt));
                }
            }
            SelectableAtom::Atomic { rect, .. } => {
                let dx = if pos.x < rect.min.x {
                    rect.min.x - pos.x
                } else if pos.x > rect.max.x {
                    pos.x - rect.max.x
                } else {
                    0.0
                };
                let dy = if pos.y < rect.min.y {
                    rect.min.y - pos.y
                } else if pos.y > rect.max.y {
                    pos.y - rect.max.y
                } else {
                    0.0
                };
                let dist = dy * 4.0 + dx;
                let offset =
                    if pos.y > rect.max.y || (pos.y >= rect.min.y && pos.x >= rect.center().x) {
                        1
                    } else {
                        0
                    };
                let pt = SelPoint { atom: idx, offset };
                if best.is_none_or(|(bd, _)| dist < bd) {
                    best = Some((dist, pt));
                }
            }
            SelectableAtom::Newline => {}
        }
    }

    best.map(|(_, pt)| pt)
}

/// Paint selection highlight rectangles over selected text ranges and selected eicons/atoms.
fn paint_selection(
    ui: &Ui,
    atoms: &[SelectableAtom],
    a: SelPoint,
    b: SelPoint,
    palette: &ThemePalette,
) {
    let (start, end) = if a <= b { (a, b) } else { (b, a) };
    if start == end || atoms.is_empty() {
        return;
    }
    let painter = ui.painter();
    let sel_fill = Color32::from_rgba_unmultiplied(
        palette.accent.r(),
        palette.accent.g(),
        palette.accent.b(),
        if palette.dark { 105 } else { 78 },
    );
    let atomic_stroke = Stroke::new(1.5_f32, palette.accent_hover);

    let last_atom = end.atom.min(atoms.len().saturating_sub(1));
    for (idx, atom) in atoms
        .iter()
        .enumerate()
        .take(last_atom + 1)
        .skip(start.atom)
    {
        let local_start = if idx == start.atom { start.offset } else { 0 };
        let local_end = if idx == end.atom {
            end.offset.min(atom.char_len())
        } else {
            atom.char_len()
        };
        if local_start >= local_end {
            continue;
        }

        match atom {
            SelectableAtom::Text {
                galley_pos,
                galley: Some(galley),
                ..
            }
            | SelectableAtom::RichText {
                galley_pos,
                galley: Some(galley),
                ..
            } => {
                let min_c = galley.from_ccursor(CCursor::new(local_start));
                let max_c = galley.from_ccursor(CCursor::new(local_end));
                let r_start = min_c.rcursor.row.min(galley.rows.len().saturating_sub(1));
                let r_end = max_c.rcursor.row.min(galley.rows.len().saturating_sub(1));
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
                        let hl = Rect::from_min_max(
                            Pos2::new(galley_pos.x + x0, galley_pos.y + row.rect.min.y),
                            Pos2::new(galley_pos.x + x1, galley_pos.y + row.rect.max.y),
                        );
                        painter.rect_filled(hl, 2.0, sel_fill);
                    }
                }
            }
            SelectableAtom::Atomic { rect, .. } => {
                painter.rect_filled(*rect, 4.0, sel_fill);
                painter.rect_stroke(*rect, 4.0, atomic_stroke, egui::StrokeKind::Inside);
            }
            SelectableAtom::Text { galley: None, .. }
            | SelectableAtom::RichText { galley: None, .. }
            | SelectableAtom::Newline => {}
        }
    }
}

/// Process mouse drag-selection, highlight painting, and `Ctrl+C` BBCode copy for a rendered
/// `render_bbcode` block.
pub fn finish_bbcode_selection(
    ui: &mut Ui,
    scope_id: &str,
    block_rect: Rect,
    atoms: &[SelectableAtom],
    palette: &ThemePalette,
) {
    if atoms.is_empty() {
        return;
    }

    let ctx = ui.ctx().clone();
    let clip = ui.clip_rect();
    let visible_block = block_rect.intersect(clip);

    let (primary_pressed, primary_down, primary_released, interact_pos, hover_pos, copy_pressed) =
        ctx.input(|i| {
            let copy_ev = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.pointer.hover_pos(),
                copy_ev,
            )
        });

    let mut state: Option<GlobalBBCodeSelection> = ctx.data(|d| d.get_temp(sel_state_id()));

    // Start potential drag selection on primary press inside this block
    // Context menus occupy their own layer and are not always registered as popups.
    // A press on a menu item must not clear the selection before its click is released.
    let popup_open = ctx.memory(|m| m.any_popup_open())
        || (primary_pressed
            && interact_pos
                .and_then(|pos| ctx.layer_id_at(pos))
                .is_some_and(|layer| layer.order > ui.layer_id().order));
    if primary_pressed {
        if let Some(pos) = interact_pos {
            if visible_block.contains(pos) && !popup_open {
                if let Some(pt) = hit_test_atoms(atoms, pos) {
                    state = Some(GlobalBBCodeSelection {
                        scope_id: scope_id.to_string(),
                        anchor: pt,
                        focus: pt,
                        dragging: true,
                        press_pos: pos,
                        active: false,
                        cached_bbcode: String::new(),
                        cached_full_bbcode: serialize_all_atoms(atoms),
                    });
                }
            } else if let Some(ref st) = state {
                if st.scope_id == scope_id && !popup_open {
                    // Clicked outside this block -> clear our selection
                    state = None;
                }
            }
        }
    }

    // Update drag selection if this scope owns the active drag
    if let Some(ref mut st) = state {
        if st.scope_id == scope_id {
            if st.dragging && primary_down {
                if let Some(pos) = interact_pos.or(hover_pos) {
                    if pos.distance(st.press_pos) > 3.5 {
                        if !st.active {
                            // Surrender focus from any TextEdit so Ctrl+C copies this BBCode selection
                            if let Some(fid) = ctx.memory(|m| m.focused()) {
                                ctx.memory_mut(|m| m.surrender_focus(fid));
                            }
                        }
                        st.active = true;
                    }
                    if st.active {
                        if let Some(pt) = hit_test_atoms(atoms, pos) {
                            st.focus = pt;
                        }
                    }
                }
            }
            if st.dragging && primary_released {
                st.dragging = false;
                if !st.active || st.anchor == st.focus {
                    st.active = false;
                }
            }

            if st.active && st.anchor != st.focus {
                let bbcode = serialize_atoms_range(atoms, st.anchor, st.focus);
                st.cached_bbcode = bbcode;
                paint_selection(ui, atoms, st.anchor, st.focus, palette);

                // Support Ctrl+C / Cmd+C when no TextEdit has keyboard focus
                if copy_pressed
                    && ctx.memory(|m| m.focused().is_none())
                    && !st.cached_bbcode.is_empty()
                {
                    ctx.copy_text(st.cached_bbcode.clone());
                }
            }
        }
    }

    ctx.data_mut(|d| {
        if let Some(st) = state {
            d.insert_temp(sel_state_id(), st);
        } else {
            d.remove_temp::<GlobalBBCodeSelection>(sel_state_id());
        }
    });
}
