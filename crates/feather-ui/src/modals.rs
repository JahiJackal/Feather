use crate::media::ImageCache;
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use fchat_core::ChatSession;
use fchat_protocol::MappingList;
use fchat_storage::LogStore;
use std::collections::{HashMap, HashSet};

mod channels;
mod confirmation;
mod conversation;
mod navigation;
mod recent;
mod report;
pub(crate) mod surface;
mod user_details;
mod user_menu;
pub(crate) use surface::{show_centered_modal, show_centered_modal_tabs};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    ChannelBrowser,
    CharacterSearch,
    ProfileViewer,
    LogViewer,
    ImportBackup,
    AdCenter,
    AdLauncher,
    StatusSwitcher,
    Settings,
    ProfileMetadata,
    QuickJump,
    CommandHelp,
    EIconPicker,
    ManageChannel,
    ReportDialog,
    AddPmPartner,
    UserMenu,
    ConversationSettings,
    UserAds,
    SharedChannels,
    UserMemo,
    RecentConversations,
    VisualizeMeasurement,
    EiconMaker,
    BbcodeEditor,
    ConfirmVanish,
    ConfirmLogout,
    ConfirmCloseTab,
    ConfirmQuit,
    EditCharacterPrefix,
}

pub(crate) mod state;
pub use state::{CharacterDialogs, ModalStates};

impl Default for ActiveModal {
    fn default() -> Self {
        ActiveModal::None
    }
}

mod actions;
pub use actions::{FriendChange, ModalAction};

pub fn render_modals(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    mut session: Option<&mut ChatSession>,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    profiles: &crate::profile::cache::ProfileCache,
    loading_profiles: &HashSet<String>,
    memos: &HashMap<String, (u64, String)>,
    loading_memos: &HashSet<String>,
    mappings: Option<&MappingList>,
    eicon_index: &fchat_protocol::EIconIndex,
    eicon_syncing: bool,
    log_store: &LogStore,
    revealed_spoilers: &mut HashSet<String>,
) -> Vec<ModalAction> {
    let mut actions = Vec::new();
    if modals.active == ActiveModal::None {
        return actions;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        if modals.active == ActiveModal::Settings && !modals.settings_search.is_empty() {
            modals.settings_search.clear();
            return actions;
        }
        let editing = modals.active == ActiveModal::Settings;
        dismiss_topmost(ctx, modals);
        if editing && modals.active != ActiveModal::Settings {
            modals.apply_settings_edits(general);
            actions.push(ModalAction::SaveGeneralSettings);
        }
        release_unused_media(ctx, modals);
        return actions;
    }

    if matches!(
        modals.active,
        ActiveModal::ProfileViewer | ActiveModal::UserMenu
    ) && modals.return_to_modal == Some(ActiveModal::CharacterSearch)
    {
        let foreground = modals.active;
        if let Some(sess) = session.as_deref_mut() {
            crate::search_modal::show_character_search(
                ctx,
                modals,
                sess,
                general,
                mappings,
                palette,
                images,
                revealed_spoilers,
                &mut Vec::new(),
            );
            modals.active = foreground;
        }
        if foreground == ActiveModal::ProfileViewer {
            ctx.move_to_top(egui::LayerId::new(
                egui::Order::Middle,
                modals.widget_id("feather_profile_modal_layer"),
            ));
        }
    }
    match modals.active {
        ActiveModal::None => {}
        ActiveModal::ChannelBrowser => {
            if let Some(sess) = session {
                channels::show_channel_browser(ctx, modals, sess, palette);
            }
        }
        ActiveModal::CharacterSearch => {
            if let Some(sess) = session {
                crate::search_modal::show_character_search(
                    ctx,
                    modals,
                    sess,
                    general,
                    mappings,
                    palette,
                    images,
                    revealed_spoilers,
                    &mut actions,
                );
            }
        }
        ActiveModal::ProfileViewer => {
            crate::profile::viewer::show(
                ctx,
                modals,
                session,
                general,
                palette,
                images,
                profiles,
                loading_profiles,
                mappings,
                revealed_spoilers,
                &mut actions,
            );
        }
        ActiveModal::LogViewer => {
            crate::log_viewer::show_log_viewer_modal(
                ctx,
                modals,
                session.as_deref(),
                log_store,
                general,
                palette,
                images,
                revealed_spoilers,
                &mut actions,
            );
        }
        ActiveModal::ImportBackup => {
            crate::backup_modal::show_backup_center_modal(
                ctx,
                modals,
                general,
                palette,
                &mut actions,
            );
        }
        ActiveModal::AdCenter | ActiveModal::AdLauncher => {
            if let Some(sess) = session {
                crate::ads::show_ads_modal(
                    ctx,
                    modals,
                    sess,
                    general,
                    palette,
                    images,
                    revealed_spoilers,
                    &mut actions,
                );
            }
        }
        ActiveModal::StatusSwitcher => {
            if let Some(sess) = session {
                crate::status_modal::show_status_switcher(
                    ctx,
                    modals,
                    sess,
                    general,
                    palette,
                    images,
                    revealed_spoilers,
                    &mut actions,
                );
            }
        }
        ActiveModal::Settings => {
            crate::settings_modal::show_settings(
                ctx,
                modals,
                general,
                images,
                palette,
                &mut actions,
            );
        }
        ActiveModal::ProfileMetadata => {
            let name = session.as_deref().map(|s| s.own_character.as_str());
            let key = name.map(str::to_lowercase);
            let profile = key.as_deref().and_then(|k| profiles.get(k));
            let loading = key.as_ref().is_some_and(|k| loading_profiles.contains(k));
            if !modals
                .fpm_ui
                .show(ctx, name, profile, loading, images, palette, &mut actions)
            {
                modals.dismiss();
            }
        }
        ActiveModal::QuickJump => {
            if let Some(sess) = session {
                navigation::show_quick_jump(ctx, modals, sess, palette);
            }
        }
        ActiveModal::CommandHelp => {
            navigation::show_command_help(ctx, modals, palette);
        }
        ActiveModal::EIconPicker => {
            crate::chat::eicon_picker::show_eicon_picker(
                ctx,
                modals,
                session,
                general,
                palette,
                images,
                eicon_index,
                eicon_syncing,
                &mut actions,
            );
        }
        ActiveModal::ManageChannel => {
            if let Some(sess) = session {
                channels::show_manage_channel(ctx, modals, sess, palette);
            }
        }
        ActiveModal::ReportDialog => {
            if let Some(sess) = session {
                report::show_report_dialog(ctx, modals, sess, palette, &mut actions);
            }
        }
        ActiveModal::AddPmPartner => {
            if let Some(sess) = session {
                navigation::show_add_pm(ctx, modals, sess, palette);
            }
        }
        ActiveModal::UserMenu => {
            if let Some(sess) = session {
                user_menu::show_user_menu(
                    ctx,
                    modals,
                    sess,
                    general,
                    palette,
                    images,
                    profiles,
                    revealed_spoilers,
                    &mut actions,
                );
            }
        }
        ActiveModal::ConversationSettings => {
            if let Some(sess) = session {
                conversation::show_conversation_settings(ctx, modals, sess, palette);
            }
        }
        ActiveModal::UserAds => {
            if let Some(sess) = session {
                user_details::show_user_ads(
                    ctx,
                    modals,
                    sess,
                    general,
                    palette,
                    images,
                    revealed_spoilers,
                    &mut actions,
                );
            }
        }
        ActiveModal::SharedChannels => {
            if let Some(sess) = session {
                user_details::show_shared_channels(ctx, modals, sess, palette);
            }
        }
        ActiveModal::UserMemo => {
            user_details::show_user_memo(ctx, modals, palette, memos, loading_memos, &mut actions);
        }
        ActiveModal::RecentConversations => {
            if let Some(sess) = session {
                recent::show_recent_conversations(ctx, modals, sess, general, palette, images);
            }
        }
        ActiveModal::VisualizeMeasurement => {
            crate::visualize_modal::show_visualize_modal(
                ctx,
                modals,
                session.as_deref(),
                general,
                images,
                palette,
                &mut actions,
            );
        }
        ActiveModal::EiconMaker => {
            crate::eicon_maker::show_eicon_maker_modal(ctx, modals, palette, &mut actions);
        }
        ActiveModal::BbcodeEditor => {
            crate::bbcode_editor::show_bbcode_editor_modal(
                ctx,
                modals,
                session.as_deref(),
                general,
                palette,
                images,
                profiles,
                loading_profiles,
                revealed_spoilers,
                &mut actions,
            );
        }
        ActiveModal::ConfirmVanish => {
            crate::chat::vanish_modal::show_vanish_confirm_modal(
                ctx,
                modals,
                general,
                palette,
                &mut actions,
            );
        }

        ActiveModal::ConfirmLogout | ActiveModal::ConfirmCloseTab | ActiveModal::ConfirmQuit => {
            confirmation::show(ctx, modals, session.as_deref(), palette, &mut actions);
        }
        ActiveModal::EditCharacterPrefix => {
            crate::chat::prefix_modal::show_character_prefix_modal(
                ctx,
                modals,
                session.as_deref(),
                general,
                images,
                palette,
                &mut actions,
            );
        }
    }

    release_unused_media(ctx, modals);
    actions
}

fn dismiss_topmost(ctx: &egui::Context, modals: &mut ModalStates) {
    if modals.media_lightbox_url.is_some() {
        modals.media_lightbox_url = None;
    } else if modals.gallery_lightbox_idx.is_some() {
        modals.gallery_lightbox_idx = None;
    } else if modals.active == ActiveModal::EIconPicker && modals.eicon_categories.close_dialog() {
        modals.eicon_focus_pending = true;
    } else if modals.active == ActiveModal::ImportBackup {
        modals.horizon.dismiss();
        modals.dismiss();
    } else if modals.active == ActiveModal::ProfileMetadata {
        if !modals.fpm_ui.close_gallery() {
            modals.dismiss();
        }
    } else if modals.friend_modal.open {
        modals.friend_modal.close();
    } else {
        use crate::bbcode::editor::eicon::{AD_INPUT_ID, BBCODE_EDITOR_INPUT_ID, STATUS_INPUT_ID};
        let ad_id = modals.widget_id(AD_INPUT_ID);
        let status_id = modals.widget_id(STATUS_INPUT_ID);
        let bbcode_id = egui::Id::new(BBCODE_EDITOR_INPUT_ID);
        let canceled_color = match modals.active {
            ActiveModal::AdCenter => modals.ad_toolbar.cancel_color(ctx, ad_id),
            ActiveModal::StatusSwitcher => modals.status_toolbar.cancel_color(ctx, status_id),
            ActiveModal::BbcodeEditor => modals.bbcode_editor.toolbar.cancel_color(ctx, bbcode_id),
            _ => false,
        };
        if !canceled_color {
            modals.dismiss();
        }
    }
}

fn release_unused_media(ctx: &egui::Context, modals: &mut ModalStates) {
    if modals.active != ActiveModal::VisualizeMeasurement
        && !(modals.active == ActiveModal::Settings
            && modals.settings_tab == crate::settings::SettingsTab::Visualiser)
    {
        crate::visualiser::model::clear_cache(ctx);
    }
    // Keep Visualiser saved-character textures unloaded whenever the Visualiser is closed,
    // so remote FPM images consume 0 RAM/VRAM while chatting.
    if modals.active != ActiveModal::VisualizeMeasurement {
        crate::visualiser::saved_chars::clear_saved_char_cache(ctx);
        modals.visualize.release_loaded_media();
        if !crate::visualiser::comparison::dm::visible(ctx) {
            crate::visualiser::outline::clear_outline_cache(ctx);
            crate::svg_silhouettes::clear_silhouette_cache(ctx);
        }
    }
    if modals.active != ActiveModal::EiconMaker {
        modals.eicon_maker.release_preview_media();
    }
    if modals.active != ActiveModal::BbcodeEditor {
        modals.bbcode_editor.release_cached_preview();
    }
}
#[cfg(test)]
mod tests;
