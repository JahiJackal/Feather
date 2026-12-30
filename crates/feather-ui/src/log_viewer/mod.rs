//! Dedicated Log Viewer modal (`ActiveModal::LogViewer`) with a focused two-pane layout
//! and newest-first bottom-anchored chat-style BBCode rendering.

mod char_switcher;
mod feed;
mod header;
mod layout;
mod row;
mod sidebar;
mod state;
#[cfg(test)]
mod state_tests;
#[cfg(test)]
mod tests;
mod widgets;

pub use state::LogViewerState;

use crate::media::ImageCache;
use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::Vec2;
use fchat_core::ChatSession;
use fchat_storage::{GeneralSettings, LogStore};
use std::collections::HashSet;

#[allow(clippy::too_many_arguments)]
pub fn show_log_viewer_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    session: Option<&ChatSession>,
    log_store: &LogStore,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let preferred_char = session.map(|s| s.own_character.as_str());
    modals.log_viewer.sync_with_store(log_store, preferred_char);

    let mut open = true;
    let mut open_backups = false;

    let screen = ctx.screen_rect();
    let modal_w = (screen.width() * 0.90).max(520.0);
    let modal_h = (screen.height() * 0.90).max(380.0);

    show_centered_modal(
        ctx,
        "log_viewer",
        "Logs",
        [modal_w, modal_h],
        palette,
        &mut open,
        |ui| {
            let compact = general.is_compact_ui();
            let body_rect = ui.available_rect_before_wrap();
            let total_w = body_rect.width().max(320.0);
            let total_h = body_rect.height().max(240.0);
            let sidebar_w = (total_w * 0.24)
                .clamp(if compact { 190.0 } else { 220.0 }, 290.0)
                .round();
            let gap = if compact { 6.0_f32 } else { 10.0_f32 };

            let sidebar_rect =
                egui::Rect::from_min_size(body_rect.min, Vec2::new(sidebar_w, total_h));
            let feed_rect = egui::Rect::from_min_max(
                egui::pos2((sidebar_rect.right() + gap).min(body_rect.right()), body_rect.top()),
                egui::pos2(body_rect.right(), body_rect.top() + total_h),
            );

            // Reserve the full body rect in the parent modal UI.
            ui.allocate_rect(
                egui::Rect::from_min_size(body_rect.min, Vec2::new(total_w, total_h)),
                egui::Sense::hover(),
            );

            // Left pane: Focused character switcher + conversation browser
            let mut sidebar_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(sidebar_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            sidebar_ui.set_clip_rect(sidebar_rect.expand(2.0));
            let out = sidebar::show_sidebar(
                &mut sidebar_ui,
                &mut modals.character.log_viewer,
                general,
                palette,
                images,
            );
            open_backups = out.open_backups;

            // Right pane: Active conversation header, search, and newest-first message feed
            let mut feed_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(feed_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            feed_ui.set_clip_rect(feed_rect.expand(2.0));
            feed::show_feed_pane(
                &mut feed_ui,
                &mut modals.character.log_viewer,
                session,
                general,
                palette,
                images,
                revealed_spoilers,
                actions,
            );
        },
    );

    if open_backups {
        modals.backup_inventory_loaded = false;
        modals.active = ActiveModal::ImportBackup;
    } else if !open {
        modals.active = ActiveModal::None;
    }
}
