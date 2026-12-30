//! Unified Ads modal combining **Ad Launcher** (select tags, target channels, and campaign
//! schedule) and **Ad Center** (edit & preview ads) in a single 2-tab window.

mod center;
mod launcher;

use crate::media::ImageCache;
use crate::modals::{show_centered_modal_tabs, ActiveModal, ModalAction, ModalStates};
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use fchat_core::ChatSession;
use std::collections::HashSet;

#[allow(clippy::too_many_arguments)]
pub fn show_ads_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let mut open = true;
    let mut close_requested = false;
    let mut active_tab = usize::from(modals.active == ActiveModal::AdCenter);
    let mut switched_from_body: Option<ActiveModal> = None;

    let screen = ctx.screen_rect();
    let modal_w = (screen.width() * 0.88)
        .clamp(740.0, 1080.0)
        .min(screen.width() - 32.0);
    let modal_h = (screen.height() * 0.86)
        .clamp(560.0, 780.0)
        .min(screen.height() - 32.0);
    let active_campaigns = sess.active_ad_campaign_count();
    let launcher_label = if active_campaigns > 1 {
        format!("Ad Launcher ● ({active_campaigns})")
    } else if active_campaigns == 1 {
        "Ad Launcher ●".to_string()
    } else {
        "Ad Launcher".to_string()
    };

    show_centered_modal_tabs(
        ctx,
        "ad_center",
        &[launcher_label.as_str(), "Ad Center"],
        &mut active_tab,
        [modal_w, modal_h],
        palette,
        &mut open,
        |ui, tab_idx, _| {
            ui.add_space(4.0);
            if tab_idx == 0 {
                let mut next = ActiveModal::AdLauncher;
                close_requested =
                    launcher::render_ad_launcher_tab(ui, modals, sess, palette, &mut next);
                if next != ActiveModal::AdLauncher {
                    switched_from_body = Some(next);
                }
            } else {
                center::render_ad_center_tab(
                    ui,
                    modals,
                    sess,
                    general,
                    palette,
                    images,
                    revealed_spoilers,
                    actions,
                );
            }
        },
    );

    if !open || close_requested {
        modals.active = ActiveModal::None;
    } else if let Some(next) = switched_from_body {
        modals.active = next;
    } else if matches!(modals.active, ActiveModal::AdCenter | ActiveModal::AdLauncher) {
        modals.active = if active_tab == 0 {
            ActiveModal::AdLauncher
        } else {
            ActiveModal::AdCenter
        };
    }
}
