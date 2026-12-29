use super::header::show_conversation_header;
use super::row::render_log_row;
use super::state::{LogViewerState, LOAD_OLDER_STEP};
use super::widgets::{search_input_height, show_search_input};
use crate::chat::scroll_anchor::ScrollAnchorTracker;
use crate::chat_overlays::render_date_divider;
use crate::media::ImageCache;
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use chrono::Local;
use egui::{RichText, ScrollArea, Stroke};
use fchat_core::ChatSession;
use fchat_storage::GeneralSettings;
use std::collections::{HashMap, HashSet};

#[allow(clippy::too_many_arguments)]
pub fn show_feed_pane(
    ui: &mut egui::Ui,
    state: &mut LogViewerState,
    session: Option<&ChatSession>,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let total_records = state.records.len();
    let total_matches = state.matches.len();

    // 1. Focused Conversation Header (Title + Date Navigation + Copy)
    show_conversation_header(
        ui,
        state,
        general,
        palette,
        images,
        total_records,
        total_matches,
        actions,
    );
    ui.add_space(6.0);

    // 2. Search & Jump-to-Newest Bar
    show_search_bar(ui, state, palette);
    state.refresh_search();
    let total_matches = state.matches.len();
    ui.add_space(4.0);
    ui.separator();

    // 3. Empty States
    if state.character.is_empty() || state.conv_key.is_empty() {
        show_empty_state(
            ui,
            palette,
            "Select a conversation from the sidebar to browse its logs.",
        );
        return;
    }
    if total_records == 0 {
        let msg = if state.day.is_some() {
            "No messages logged on this date."
        } else {
            "No logged messages found for this conversation."
        };
        show_empty_state(ui, palette, msg);
        return;
    }
    if total_matches == 0 {
        show_empty_state(
            ui,
            palette,
            &format!("No messages match \"{}\".", state.search.trim()),
        );
        return;
    }

    // 4. Chronological Message Feed (starts at bottom = newest, scrolls UP towards oldest)
    let (window_start, hidden_older) = state.visible_window(total_matches);
    state
        .layout
        .prepare(total_matches, &general.disallowed_tags);
    let today = Local::now().date_naive();
    let empty_chars = HashMap::new();
    let chars_guard = session.map(|s| s.characters_read());
    let chars_ref = chars_guard.as_deref().unwrap_or(&empty_chars);

    let scroll_reserve = ui.spacing().scroll.bar_width
        + ui.spacing().scroll.bar_inner_margin
        + ui.spacing().scroll.bar_outer_margin
        + 6.0;
    let feed_w = (ui.available_width() - scroll_reserve).max(240.0);
    let viewport_top_y = ui.cursor().min.y;
    let viewport_bot_y = viewport_top_y + ui.available_height();

    let mut load_older_clicked = false;
    let mut load_all_clicked = false;
    let stick_bottom = state.scroll_to_bottom || state.at_bottom;
    let id = ui.make_persistent_id((
        "log_viewer_feed_scroll",
        &state.character,
        &state.conv_key,
        state.day,
    ));
    let scroll_out = ScrollArea::vertical()
        .id_salt(id)
        .stick_to_bottom(stick_bottom)
        .drag_to_scroll(false)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.set_min_width(feed_w);
            ui.set_max_width(feed_w);
            let origin = ui.min_rect().min.y;
            let mut anchor =
                ScrollAnchorTracker::begin_scoped(ui.ctx(), id, origin, viewport_top_y);

            if hidden_older > 0 {
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{hidden_older} older messages above"))
                                    .small()
                                    .color(palette.text_muted),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Load all").clicked() {
                                        load_all_clicked = true;
                                    }
                                    let step = hidden_older.min(LOAD_OLDER_STEP);
                                    if ui.small_button(format!("Load {step} older")).clicked() {
                                        load_older_clicked = true;
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }

            let rows_top = ui.cursor().min.y;
            let layout = &mut state.layout;
            let height = layout.offset(window_start, total_matches);
            let top = if state.scroll_to_bottom {
                rows_top + (height - (viewport_bot_y - viewport_top_y)).max(0.0)
            } else {
                viewport_top_y
            };
            let first = layout.first_row(window_start, top - rows_top - 300.0);
            ui.add_space(layout.offset(window_start, first));
            let mut prev_date = (first > window_start).then(|| {
                state.records[state.matches[first - 1]]
                    .time
                    .with_timezone(&Local)
                    .date_naive()
            });
            for pos in first..total_matches {
                let row_top = ui.cursor().min.y;
                if row_top > top + (viewport_bot_y - viewport_top_y) + 300.0 {
                    break;
                }
                let rec_idx = state.matches[pos];
                let rec = &state.records[rec_idx];
                let local_dt = rec.time.with_timezone(&Local);
                let rec_date = local_dt.date_naive();
                if prev_date != Some(rec_date) {
                    render_date_divider(ui, rec_date, today, palette);
                    prev_date = Some(rec_date);
                }
                images.set_fetch_priority(100_000_u32.saturating_add(rec_idx as u32));
                render_log_row(
                    ui,
                    rec,
                    rec_idx,
                    &state.character,
                    &state.conv_key,
                    local_dt,
                    today,
                    layout.body(pos, &rec.text),
                    chars_ref,
                    session,
                    general,
                    palette,
                    images,
                    revealed_spoilers,
                    actions,
                );

                let bottom = ui.cursor().min.y;
                layout.measure(bottom - row_top);
                anchor.observe_group(pos as u64, row_top, bottom);
            }
            images.reset_fetch_priority();
            let rendered = layout.finish(first);
            ui.add_space(layout.offset(rendered.end, total_matches));
            // A newly prepended page can temporarily push the old anchor
            // outside the rendered rows. Resolve it from the measured offsets.
            if let Some(pos) = anchor.previous_id().map(|i| i as usize) {
                if (window_start..total_matches).contains(&pos) && !rendered.contains(&pos) {
                    anchor.observe_group(
                        pos as u64,
                        rows_top + layout.offset(window_start, pos),
                        rows_top + layout.offset(window_start, pos + 1),
                    );
                }
            }
            anchor
        });

    let ctx = ui.ctx();
    let max_y = (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
    let offset = scroll_out.state.offset.y;
    let near_top = !state.scroll_to_bottom
        && hidden_older > 0
        && max_y > 120.0
        && offset <= 90.0
        && scroll_out.inner.scrolled_up(offset, max_y);
    state.at_bottom = scroll_out.inner.finish(
        ctx,
        scroll_out.id,
        scroll_out.state,
        scroll_out.inner_rect.top(),
        max_y,
        (max_y - offset).max(0.0),
        state.scroll_to_bottom,
    );
    if state.at_bottom {
        state.scroll_to_bottom = false;
    } else if state.scroll_to_bottom {
        ctx.request_repaint();
    }
    if load_all_clicked {
        state.load_all(total_matches);
        ctx.request_repaint();
    } else if load_older_clicked || near_top {
        state.load_older(total_matches);
        ctx.request_repaint();
    }
}

fn show_search_bar(ui: &mut egui::Ui, state: &mut LogViewerState, palette: &ThemePalette) {
    let avail_w = ui.available_width();
    let row_h = search_input_height(ui);
    let (row_rect, _) =
        ui.allocate_exact_size(egui::Vec2::new(avail_w, row_h), egui::Sense::hover());

    let show_jump = !state.at_bottom && !state.records.is_empty();
    let mut search_right = row_rect.right();

    if show_jump {
        let label = "Newest ↓";
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(12.5),
            palette.accent,
        );
        let jump_w = (galley.size().x + 20.0).max(84.0).round();
        let jump_rect = egui::Rect::from_min_size(
            egui::pos2(
                (row_rect.right() - jump_w).max(row_rect.left()),
                row_rect.top(),
            ),
            egui::Vec2::new(jump_w, row_h),
        );
        let resp = ui.interact(
            jump_rect,
            ui.make_persistent_id("log_viewer_jump_newest"),
            egui::Sense::click(),
        );
        let bg = if resp.hovered() {
            palette.button_hover_bg()
        } else {
            palette.panel_bg
        };
        let border = if resp.hovered() {
            palette.accent
        } else {
            palette.border
        };
        ui.painter().rect(
            jump_rect,
            5.0,
            bg,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            egui::pos2(
                jump_rect.center().x - galley.size().x * 0.5,
                jump_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            palette.accent,
        );
        if resp
            .on_hover_text("Jump to the most recent messages")
            .clicked()
        {
            state.scroll_to_bottom = true;
            state.at_bottom = true;
        }
        search_right = jump_rect.left() - 6.0;
    }

    let edit_rect = egui::Rect::from_min_max(
        row_rect.min,
        egui::pos2(search_right.max(row_rect.left() + 80.0), row_rect.bottom()),
    );
    show_search_input(
        ui,
        edit_rect,
        &mut state.search,
        "Search messages or sender...",
        palette,
    );
}

fn show_empty_state(ui: &mut egui::Ui, palette: &ThemePalette, message: &str) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(message).color(palette.text_muted));
    });
}
