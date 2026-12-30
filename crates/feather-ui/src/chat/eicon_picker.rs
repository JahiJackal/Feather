//! Unified EIcon Picker modal:
//! - Single search bar (no separate "by name" box or redundant tabs)
//! - Shows per-character pinned eicons (`favorite_eicons`, matching Horizon) + global pins
//!   (`general.pinned_eicons`) by default when the search bar is empty
//! - Searches immediately as you type (exact match first, including unindexed names)
//! - Left-click inserts and closes; Shift+Left-click inserts and keeps the picker open
//! - Right-click manages character, global and category pins.

use crate::media::ImageCache;
use crate::modals::{show_centered_modal_tabs, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{RichText, ScrollArea, Vec2};
use fchat_core::ChatSession;
use fchat_storage::GeneralSettings;
mod categories;
pub use categories::Categories;
pub(crate) use categories::Item as CategoryItem;
#[cfg(test)]
mod category_reorder_tests;
#[cfg(test)]
mod focus_tests;
mod mosaics;
pub(crate) use mosaics::{save_mosaic, save_mosaic_button};
mod reorder;
mod search;
pub use search::Search;

const EICON_TILE_SIZE: f32 = 50.0;
const EICON_TILE_GAP: f32 = 6.0;

mod tile;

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
    let compact = crate::theme::is_compact(ui.ctx());
    let row_gap = if compact { 3.0 } else { EICON_TILE_GAP };
    ui.spacing_mut().item_spacing = Vec2::new(gap, row_gap);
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
    let mut category_reorder = None;
    let mut category_item = None;
    let mut mosaic_action = None;
    let mut focus_pending = std::mem::take(&mut modals.eicon_focus_pending);
    let mut reset_scroll = std::mem::take(&mut modals.eicon_scroll_reset_pending);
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
        [725.0, 700.0],
        palette,
        &mut open,
        |ui, tab_idx, tab_changed| {
            modals.eicon_mosaics_tab = tab_idx == 1;
            if tab_changed {
                focus_pending = true;
                reset_scroll = true;
            }
            let dialogs = &mut modals.character;
            let mosaics_tab = dialogs.eicon_mosaics_tab;
            let query = if mosaics_tab {
                &mut dialogs.mosaic_query
            } else {
                &mut dialogs.eicon_query
            };
            ui.add_space(6.);
            let mut enter_pressed = false;
            let mut reset_grid = reset_scroll;
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 96.).clamp(100., 420.);
                ui.add_space((ui.available_width() - width) * 0.5);
                let resp = ui.add_sized(
                    [width, 30.],
                    egui::TextEdit::singleline(query)
                        .id_salt(("picker_search", mosaics_tab))
                        .horizontal_align(egui::Align::Center)
                        .vertical_align(egui::Align::Center)
                        .hint_text("Search"),
                );
                if focus_pending {
                    ctx.memory_mut(|memory| memory.request_focus(chat_input.unwrap_or(resp.id)));
                }
                enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                reset_grid |= resp.changed();
                if !query.is_empty() && ui.small_button("×").on_hover_text("Clear search").clicked()
                {
                    query.clear();
                    reset_grid = true;
                    resp.request_focus();
                }
                if !mosaics_tab && eicon_syncing {
                    ui.spinner().on_hover_text("Updating eicon index");
                }
            });
            ui.add_space(6.);
            if !general.eicon_categories.is_empty() {
                let total = if mosaics_tab {
                    general.eicon_mosaics.len()
                } else {
                    dialogs.eicon_search.pin_count(char_pins, global_pins)
                };
                let mut tab_clicked = false;
                category_reorder = dialogs.eicon_categories.tabs(
                    ui,
                    &general.eicon_categories,
                    &mut tab_clicked,
                    categories::TabCounts {
                        total,
                        mosaics: mosaics_tab,
                        searching: !query.trim().is_empty(),
                        muted: palette.text_muted,
                    },
                );
                if tab_clicked {
                    query.clear();
                    reset_grid = true;
                    dialogs.eicon_focus_pending = true;
                }
                ui.add_space(6.);
            }
            let category = dialogs.eicon_categories.selected(&general.eicon_categories);
            if mosaics_tab {
                mosaic_action = mosaics::show(
                    ui,
                    query,
                    reset_grid,
                    enter_pressed,
                    general,
                    category,
                    palette,
                    images,
                );
                return;
            }
            let is_searching = !query.trim().is_empty();
            let shift_held_on_enter = ui.input(|i| i.modifiers.shift);
            let list = &mut dialogs.eicon_search;
            let reset = list.update(
                query,
                char_pins,
                global_pins,
                eicon_index,
                category.map(|c| c.eicons.as_slice()),
            );
            if enter_pressed && list.len() > 0 {
                picked_eicon = Some((list.item(0, eicon_index).0.to_owned(), shift_held_on_enter));
            }

            let can_reorder = !is_searching;
            let active_category = category.filter(|_| !is_searching).map(|c| c.name.as_str());
            let mut drag = reorder::DragTracker::begin(ctx, can_reorder, active_category);
            if list.len() == 0 {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(if category.is_some() {
                        "No eicons in this category."
                    } else {
                        "No pinned eicons yet."
                    })
                    .color(palette.text_muted),
                );
            } else {
                let offset = (reset || reset_grid).then_some(0.0);
                render_eicon_grid(ui, list.len(), offset, |ui, idx| {
                    let (name, local, global) = list.item(idx, eicon_index);
                    let drag_tile = can_reorder.then(|| {
                        let scope = match active_category {
                            Some(cat) => reorder::ReorderScope::Category(cat.to_owned()),
                            None if local => reorder::ReorderScope::CharPins,
                            None => reorder::ReorderScope::GlobalPins,
                        };
                        (&mut drag, scope)
                    });
                    tile::render_eicon_tile(
                        ui,
                        name,
                        local,
                        global,
                        is_searching,
                        has_character,
                        general.animated_eicons,
                        palette,
                        images,
                        drag_tile,
                        &mut picked_eicon,
                        &mut category_item,
                        &mut toggle_pin,
                    );
                });
            }
            pin_reorder = drag.finish(ctx, general.animated_eicons, palette, images);
        },
    );

    if let Some((from, to)) = category_reorder {
        let category = general.eicon_categories.remove(from);
        general.eicon_categories.insert(to, category);
        actions.push(ModalAction::SaveGeneralSettings);
    }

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
        Some(mosaics::Action::Pin(index)) => {
            category_item = Some(categories::Item::Mosaic(
                general.eicon_mosaics[index].clone(),
            ));
        }
        Some(mosaics::Action::Remove(index)) => {
            let code = general.eicon_mosaics.remove(index);
            for category in &mut general.eicon_categories {
                category
                    .mosaics
                    .retain(|saved| !saved.eq_ignore_ascii_case(&code));
            }
            actions.push(ModalAction::SaveGeneralSettings);
        }
        Some(mosaics::Action::Reorder {
            category,
            from,
            to,
            insert_after,
        }) => {
            let target = match category {
                Some(name) => general
                    .eicon_categories
                    .iter_mut()
                    .find(|c| c.name == name)
                    .map(|c| &mut c.mosaics),
                None => Some(&mut general.eicon_mosaics),
            };
            if let Some(list) = target {
                if mosaics::reorder_mosaic(list, from, to, insert_after) {
                    actions.push(ModalAction::SaveGeneralSettings);
                }
            }
        }
        None => {}
    }

    if let Some(move_pin) = pin_reorder {
        match move_pin.scope {
            reorder::ReorderScope::CharPins => {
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
            }
            reorder::ReorderScope::GlobalPins => {
                if reorder::reorder_pin(
                    &mut general.pinned_eicons,
                    &move_pin.from,
                    &move_pin.to,
                    move_pin.insert_after,
                ) {
                    actions.push(ModalAction::SaveGeneralSettings);
                }
            }
            reorder::ReorderScope::Category(name) => {
                if let Some(category) = general
                    .eicon_categories
                    .iter_mut()
                    .find(|c| c.name == name)
                {
                    if reorder::reorder_pin(
                        &mut category.eicons,
                        &move_pin.from,
                        &move_pin.to,
                        move_pin.insert_after,
                    ) {
                        actions.push(ModalAction::SaveGeneralSettings);
                    }
                }
            }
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

    if let Some(item) = category_item {
        modals.eicon_categories.pin(item);
    }
    let dialogs = &mut modals.character;
    if dialogs.eicon_categories.show_dialog(
        ctx,
        &mut general.eicon_categories,
        palette,
        &mut dialogs.eicon_focus_pending,
    ) {
        actions.push(ModalAction::SaveGeneralSettings);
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
