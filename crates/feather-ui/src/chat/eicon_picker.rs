//! Unified EIcon Picker modal:
//! - Single search bar (no separate "by name" box or redundant tabs)
//! - Shows per-character pinned eicons (`favorite_eicons`, matching Horizon) + global pins
//!   (`general.pinned_eicons`) by default when the search bar is empty
//! - Searches immediately as you type (exact match first, including unindexed names)
//! - Left-click inserts and closes; Shift+Left-click inserts and keeps the picker open
//! - Right-click opens menu: "Pin/Unpin for this character" & "Pin/Unpin for all characters"

use crate::media::ImageCache;
use crate::modals::{show_centered_modal_tabs, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, ScrollArea, Vec2};
use fchat_core::ChatSession;
use fchat_protocol::eicon_url;
use fchat_storage::GeneralSettings;
#[cfg(test)]
mod focus_tests;
mod mosaics;
pub(crate) use mosaics::{save_mosaic, save_mosaic_button};
mod reorder;
mod search;
pub use search::Search;

const EICON_TILE_SIZE: f32 = 50.0;
const EICON_TILE_GAP: f32 = 6.0;

#[allow(clippy::too_many_arguments)]
fn render_eicon_tile(
    ui: &mut egui::Ui,
    name: &str,
    is_char_pinned: bool,
    is_global_pinned: bool,
    show_pin_border: bool,
    has_character: bool,
    animated: bool,
    palette: &ThemePalette,
    images: &mut ImageCache,
    mut drag: Option<&mut reorder::DragTracker>,
    picked_eicon: &mut Option<(String, bool)>,
    toggle_pin: &mut Option<(String, bool)>,
) {
    let url = eicon_url(name, animated);
    let badge_note = match (is_char_pinned, is_global_pinned) {
        (true, true) => " (Character & Global Pin)",
        (true, false) => " (Character Pin)",
        (false, true) => " (Global Pin)",
        (false, false) => "",
    };
    let tooltip = if drag.is_some() {
        format!(
            "{name}{badge_note}\nClick: Insert • Shift+Click: Keep open • Drag: Reorder • Right-click: Pin"
        )
    } else {
        format!(
            "{name}{badge_note}\nClick: Insert • Shift+Click: Keep open • Right-click: Pin options"
        )
    };

    // Fixed 50x50 cell (uniform size so the grid can be virtualized and only visible tiles load).
    let sense = if drag.is_some() {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(50.0), sense);
    let dragging = drag.as_ref().is_some_and(|d| d.active.is_some());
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

    if let Some(tracker) = drag.as_deref_mut() {
        tracker.handle_tile(ui, rect, &resp, name, is_char_pinned, palette);
    }

    if resp.clicked() && !dragging {
        let keep_open = ui.input(|i| i.modifiers.shift);
        *picked_eicon = Some((name.to_string(), keep_open));
    }

    resp.context_menu(|ui| {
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

fn grid_columns(width: f32) -> (usize, f32) {
    const MIN_GAP: f32 = 4.0;
    let cols = ((width + MIN_GAP) / (EICON_TILE_SIZE + MIN_GAP))
        .floor()
        .max(1.0);
    let gap = (width - cols * EICON_TILE_SIZE) / (cols - 1.0).max(1.0);
    (cols as usize, gap.max(0.0))
}

/// Render a virtualized grid of eicon tiles so only the visible rows are laid out and their
/// textures loaded. This keeps RAM bounded even when a character has thousands of pinned eicons.
fn render_eicon_grid(
    ui: &mut egui::Ui,
    count: usize,
    offset: Option<f32>,
    mut tile: impl FnMut(&mut egui::Ui, usize),
) {
    // Reserve the expanded scrollbar width even while it is hidden so columns stay put.
    let scroll = ui.spacing().scroll;
    let width = ui.available_width() - scroll.allocated_width().max(scroll.bar_width + 2.0);
    let (cols, gap) = grid_columns(width);
    let rows = count.div_ceil(cols);
    ui.spacing_mut().item_spacing = Vec2::new(gap, EICON_TILE_GAP);
    let mut area = ScrollArea::vertical().id_salt("eicon_picker_grid");
    if let Some(y) = offset {
        area = area.vertical_scroll_offset(y);
    }
    area.show_rows(ui, EICON_TILE_SIZE, rows, |ui, row_range| {
        for row in row_range {
            ui.horizontal(|ui| {
                let start = row * cols;
                let end = ((row + 1) * cols).min(count);
                for idx in start..end {
                    tile(ui, idx);
                }
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn show_eicon_picker(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    mut session: Option<&mut ChatSession>,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    eicon_index: &fchat_protocol::EIconIndex,
    eicon_syncing: bool,
    actions: &mut Vec<ModalAction>,
) {
    let mut mosaic_action = None;
    let mut just_opened = std::mem::take(&mut modals.eicon_focus_pending);
    let chat_input = if general.keep_chat_focus_in_eicon_picker && modals.return_to_modal.is_none()
    {
        session
            .as_deref()
            .map(|sess| crate::bbcode::editor::eicon::chat_id(modals, &sess.selected_key))
    } else {
        None
    };

    let mut open = true;
    let mut picked_eicon: Option<(String, bool)> = None;
    let mut toggle_pin: Option<(String, bool)> = None;
    let mut pin_reorder: Option<reorder::PinReorder> = None;

    let has_character = session.is_some();
    let char_pins = session
        .as_deref()
        .map(|s| s.char_settings.favorite_eicons.as_slice())
        .unwrap_or_default();
    let global_pins = &general.pinned_eicons;

    let mut active_tab = usize::from(modals.eicon_mosaics_tab);
    show_centered_modal_tabs(
        ctx,
        "eicon_picker",
        &["Eicons", "Mosaics"],
        &mut active_tab,
        [580.0, 500.0],
        palette,
        &mut open,
        |ui, tab_idx, tab_changed| {
            modals.eicon_mosaics_tab = tab_idx == 1;
            if tab_changed {
                just_opened = true;
            }
            ui.add_space(4.);
            if modals.eicon_mosaics_tab {
                mosaic_action = mosaics::show(
                    ui,
                    &mut modals.mosaic_query,
                    just_opened,
                    chat_input,
                    general,
                    palette,
                    images,
                );
                return;
            }
            // Single unified search bar
            let mut enter_pressed = false;
            let mut shift_held_on_enter = false;
            ui.horizontal(|ui| {
                let search_w = (ui.available_width() - 150.0).max(200.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut modals.eicon_query)
                        .hint_text("Search eicons by name...")
                        .desired_width(search_w),
                );
                if just_opened {
                    ctx.memory_mut(|memory| memory.request_focus(chat_input.unwrap_or(resp.id)));
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    enter_pressed = true;
                    shift_held_on_enter = ui.input(|i| i.modifiers.shift);
                }
                if !modals.eicon_query.is_empty()
                    && ui.small_button("×").on_hover_text("Clear search").clicked()
                {
                    modals.eicon_query.clear();
                    resp.request_focus();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if eicon_syncing && eicon_index.is_empty() {
                        ui.label(
                            RichText::new("Downloading index...")
                                .small()
                                .color(palette.text_muted),
                        );
                        ui.spinner();
                    } else if eicon_syncing {
                        ui.label(
                            RichText::new(format!("{} eicons", eicon_index.len()))
                                .small()
                                .color(palette.text_muted),
                        );
                        ui.spinner();
                    } else if !eicon_index.is_empty() {
                        ui.label(
                            RichText::new(format!("{} eicons", eicon_index.len()))
                                .small()
                                .color(palette.text_muted),
                        );
                    } else {
                        ui.label(RichText::new("Offline").small().color(palette.text_muted));
                    }
                });
            });

            ui.add_space(4.0);
            let is_searching = !modals.eicon_query.trim().is_empty();
            let list = &mut modals.character.eicon_search;
            let reset = list.update(
                &modals.character.eicon_query,
                char_pins,
                global_pins,
                eicon_index,
            );
            if enter_pressed && list.len() > 0 {
                picked_eicon = Some((list.item(0, eicon_index).0.to_owned(), shift_held_on_enter));
            }

            // Context header + interaction hint
            ui.horizontal(|ui| {
                let section_lbl = if is_searching {
                    format!("🔍 Search Results ({})", list.len())
                } else {
                    format!("📌 Pinned ({})", list.len())
                };
                ui.label(
                    RichText::new(section_lbl)
                        .small()
                        .strong()
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let hint = if is_searching {
                        "Click: Insert • Shift+Click: Keep open • Right-click: Pin"
                    } else {
                        "Click: Insert • Drag: Reorder • Right-click: Pin"
                    };
                    ui.label(RichText::new(hint).small().color(palette.text_muted));
                });
            });
            ui.separator();

            let mut drag = reorder::DragTracker::begin(ctx, !is_searching);
            if list.len() == 0 {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(
                        "No pinned eicons yet. Type in the search bar above to find eicons, then right-click any eicon to pin it for this character or for all characters.",
                    )
                    .color(palette.text_muted),
                );
            } else {
                let offset = (reset || just_opened).then_some(0.0);
                render_eicon_grid(ui, list.len(), offset, |ui, idx| {
                    let (name, local, global) = list.item(idx, eicon_index);
                    render_eicon_tile(
                        ui,
                        name,
                        local,
                        global,
                        is_searching,
                        has_character,
                        general.animated_eicons,
                        palette,
                        images,
                        (!is_searching).then_some(&mut drag),
                        &mut picked_eicon,
                        &mut toggle_pin,
                    );
                });
            }
            pin_reorder = drag.finish(ctx, general.animated_eicons, palette, images);
        },
    );

    match mosaic_action {
        Some(mosaics::Action::Insert(index)) => {
            crate::bbcode::editor::eicon::append_mosaic(
                ctx,
                modals,
                session.as_deref_mut(),
                &general.eicon_mosaics[index],
            );
            open = false;
        }
        Some(mosaics::Action::Remove(index)) => {
            general.eicon_mosaics.remove(index);
            actions.push(ModalAction::SaveGeneralSettings);
        }
        Some(mosaics::Action::Reorder {
            from,
            to,
            insert_after,
        }) => {
            if mosaics::reorder_mosaic(&mut general.eicon_mosaics, from, to, insert_after) {
                actions.push(ModalAction::SaveGeneralSettings);
            }
        }
        None => {}
    }

    if let Some(move_pin) = pin_reorder {
        if move_pin.is_char_pin {
            if let Some(sess) = session.as_deref_mut() {
                if reorder::reorder_pin(
                    &mut sess.char_settings.favorite_eicons,
                    &move_pin.from,
                    &move_pin.to,
                    move_pin.insert_after,
                ) {
                    sess.save_char_settings();
                }
            }
        } else if reorder::reorder_pin(
            &mut general.pinned_eicons,
            &move_pin.from,
            &move_pin.to,
            move_pin.insert_after,
        ) {
            actions.push(ModalAction::SaveGeneralSettings);
        }
    }

    if let Some((name, global)) = toggle_pin {
        if global {
            if let Some(pos) = general
                .pinned_eicons
                .iter()
                .position(|p| p.eq_ignore_ascii_case(&name))
            {
                general.pinned_eicons.remove(pos);
            } else {
                general.pinned_eicons.push(name);
            }
            actions.push(ModalAction::SaveGeneralSettings);
        } else if let Some(sess) = session.as_deref_mut() {
            if let Some(pos) = sess
                .char_settings
                .favorite_eicons
                .iter()
                .position(|p| p.eq_ignore_ascii_case(&name))
            {
                sess.char_settings.favorite_eicons.remove(pos);
            } else {
                sess.char_settings.favorite_eicons.push(name);
            }
            sess.save_char_settings();
        }
    }

    if let Some((name, keep_open)) = picked_eicon {
        crate::bbcode::editor::eicon::pick(ctx, modals, session.as_deref_mut(), &name, keep_open);
        if let Some(sess) = session.as_deref_mut() {
            sess.char_settings.recent_eicons.retain(|e| e != &name);
            sess.char_settings.recent_eicons.insert(0, name);
            sess.char_settings.recent_eicons.truncate(30);
            sess.save_char_settings();
        }
        if keep_open {
            if let Some(id) = chat_input {
                ctx.memory_mut(|memory| memory.request_focus(id));
            }
        }
        open = keep_open;
    }

    if !open {
        modals.dismiss();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_rows_fill_the_grid_without_shrinking_tiles() {
        for (width, expected) in [(540.0, 10), (536.0, 10), (535.0, 9), (240.0, 4)] {
            let (cols, gap) = grid_columns(width);
            assert_eq!(cols, expected);
            assert!(gap >= 4.0);
            let used = cols as f32 * EICON_TILE_SIZE + (cols - 1) as f32 * gap;
            assert!((used - width).abs() < 0.001);
        }
        assert_eq!(grid_columns(40.0), (1, 0.0));
    }

    #[test]
    fn large_grid_only_visits_viewport_and_resets_to_top() {
        let ctx = egui::Context::default();
        let frame = |offset| {
            let mut visited = Vec::new();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(580., 500.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    visited.clear();
                    render_eicon_grid(ui, 100_000, Some(offset), |ui, idx| {
                        visited.push(idx);
                        ui.allocate_space(Vec2::splat(EICON_TILE_SIZE));
                    });
                });
            });
            assert!(visited.len() < 128);
            visited[0]
        };
        assert_eq!(frame(0.), 0);
        assert!(frame(56_000.) > 9_000);
        assert_eq!(frame(0.), 0);
    }
}
