use crate::app::tabs::ChatUi;
use crate::hover_card::clear_hovered_character;
use crate::media::ImageCache;
use crate::modals::{ModalAction, ModalStates};
use crate::profile::cache::ProfileCache;
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use fchat_core::ChatSession;
use std::collections::HashMap;

mod account;
mod channels;
mod composer;
mod console;
mod conversation;
mod dm_header;
mod header;
mod member_controls;
mod members;
mod private;
mod sidebar;
mod sharing;
mod upload_menu;
mod uploads;
#[allow(clippy::too_many_arguments)]
pub(super) fn render_chat_view(
    ctx: &egui::Context,
    sess: &mut ChatSession,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    chat_ui: &mut ChatUi,
    rt_handle: &tokio::runtime::Handle,
    modals: &mut ModalStates,
    mappings: Option<&fchat_protocol::MappingList>,
    profiles: &ProfileCache,
    memos: &HashMap<String, (u64, String)>,
    feed_cache: &mut crate::chat::feed::FeedCache,
) -> Vec<ModalAction> {
    clear_hovered_character(ctx);
    let mut view = ChatView {
        ctx,
        sess,
        general,
        palette,
        images,
        chat_ui,
        rt_handle,
        modals,
        mappings,
        profiles,
        memos,
        feed_cache,
        actions: Vec::new(),
    };
    view.left();
    view.members();
    view.conversation();
    view.actions
}

struct ChatView<'a> {
    ctx: &'a egui::Context,
    sess: &'a mut ChatSession,
    general: &'a mut Preferences,
    palette: &'a ThemePalette,
    images: &'a mut ImageCache,
    chat_ui: &'a mut ChatUi,
    rt_handle: &'a tokio::runtime::Handle,
    modals: &'a mut ModalStates,
    mappings: Option<&'a fchat_protocol::MappingList>,
    profiles: &'a ProfileCache,
    memos: &'a HashMap<String, (u64, String)>,
    feed_cache: &'a mut crate::chat::feed::FeedCache,
    actions: Vec<ModalAction>,
}
