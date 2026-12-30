use crate::media::ImageCache;
use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::Vec2;
use fchat_core::ChatSession;
use fchat_protocol::{profile_url, CharacterProfile, Gender, MappingList};
use fchat_storage::GeneralSettings;
use std::collections::HashSet;

pub(crate) mod friends;
mod info;
mod kinks;
mod matching;
mod overview;
mod quick_info;
mod sidebar;
mod tabs;
struct ProfileView<'a> {
    profiles: &'a crate::profile::cache::ProfileCache,
    prof: &'a CharacterProfile,
    own_prof: Option<&'a CharacterProfile>,
    is_self_profile: bool,
    target: &'a str,
    target_low: &'a str,
    modals: &'a mut ModalStates,
    session: Option<&'a mut ChatSession>,
    general: &'a mut GeneralSettings,
    palette: &'a ThemePalette,
    images: &'a mut ImageCache,
    mappings: Option<&'a MappingList>,
    revealed_spoilers: &'a mut HashSet<String>,
    actions: &'a mut Vec<ModalAction>,
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    mut session: Option<&mut ChatSession>,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    profiles: &crate::profile::cache::ProfileCache,
    loading_profiles: &HashSet<String>,
    mappings: Option<&MappingList>,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let mut open = true;
    let target = modals.profile_target.clone();
    let target_low = target.to_lowercase();
    let mut hovered_gallery: Option<(usize, egui::Rect)> = None;

    let screen = ctx.screen_rect();
    let modal_rect = crate::profile::viewer_rect(screen);

    crate::modals::surface::show_surface(
        ctx,
        modals.widget_id("feather_profile_modal_layer"),
        modal_rect,
        palette,
        |modal_ui, inner_rect, clicked_outside| {
            if clicked_outside && modals.gallery_lightbox_idx.is_none() && !modals.friend_modal.open
            {
                open = false;
            }
            egui::Frame::NONE.show(modal_ui, |ui| {
                let inner_size = Vec2::new(
                    inner_rect.width().max(200.0),
                    inner_rect.height().max(160.0),
                );
                ui.set_min_size(inner_size);
                ui.set_max_size(inner_size);

                // Top modal title bar (navigation + title + close; character actions live in the left sidebar)
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(modals.profile_history_idx > 0, egui::Button::new("◀"))
                        .on_hover_text("Previous profile")
                        .clicked()
                    {
                        modals.profile_history_idx -= 1;
                        modals.profile_target =
                            modals.profile_history[modals.profile_history_idx].clone();
                        modals.gallery_lightbox_idx = None;
                    }
                    if ui
                        .add_enabled(
                            modals.profile_history_idx + 1 < modals.profile_history.len(),
                            egui::Button::new("▶"),
                        )
                        .on_hover_text("Next profile")
                        .clicked()
                    {
                        modals.profile_history_idx += 1;
                        modals.profile_target =
                            modals.profile_history[modals.profile_history_idx].clone();
                        modals.gallery_lightbox_idx = None;
                    }
                    if modals.profile_target != target
                        && profiles
                            .get(&modals.profile_target.to_lowercase())
                            .is_none()
                    {
                        actions.push(ModalAction::FetchProfile(modals.profile_target.clone()));
                    }
                    if ui
                        .button("↻")
                        .on_hover_text("Reload profile from F-List")
                        .clicked()
                    {
                        modals.profile_guestbook.invalidate();
                        actions.push(ModalAction::FetchProfile(target.clone()));
                    }
                    ui.add_space(4.0);
                    let header_gender = session
                        .as_deref()
                        .and_then(|s| s.with_character(&target, |c| c.effective_gender()))
                        .unwrap_or(Gender::None);
                    let header_vanished = general.is_vanished(&target);
                    let header_name_col = if header_vanished {
                        palette.vanished_name_color()
                    } else if let Some(cc) = images.effective_name_color_override(&target) {
                        palette.character_name_color(
                            header_gender,
                            Some(cc),
                            general.colorblind_mode,
                            general.show_custom_name_colors,
                        )
                    } else if header_gender != Gender::None {
                        palette.gender_color(header_gender, general.colorblind_mode)
                    } else {
                        palette.text_primary
                    };
                    crate::emoji::render::add_character_name_with_emojis(
                        ui,
                        "",
                        &target,
                        "",
                        header_vanished,
                        general.character_prefix(&target),
                        header_name_col,
                        general.font_size + 4.0,
                        true,
                        false,
                        egui::Sense::hover(),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::modals::surface::close_button(ui, "Close profile (Esc)") {
                            open = false;
                        }
                        if ui
                            .button("Open on Browser")
                            .on_hover_text("Open profile in web browser")
                            .clicked()
                        {
                            actions.push(ModalAction::OpenUrl(profile_url(&target)));
                        }
                    });
                });
                ui.separator();

                if loading_profiles.contains(&target_low) {
                    modals.profile_friends = Default::default();
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Loading profile from F-List...");
                    });
                    return;
                }

                let Some(prof) = profiles.get(&target_low) else {
                    ui.label("Profile not loaded yet.");
                    if ui.button("Load Profile").clicked() {
                        actions.push(ModalAction::FetchProfile(target.clone()));
                    }
                    return;
                };

                let own_name = session.as_deref().map(|s| s.own_character.clone());
                let own_prof = own_name
                    .as_deref()
                    .and_then(|n| profiles.get(&n.to_lowercase()));
                let is_self_profile = own_name
                    .as_deref()
                    .map(|n| n.eq_ignore_ascii_case(&target))
                    .unwrap_or(false);

                if modals.profile_memo_loaded_for != target_low {
                    modals.profile_memo_loaded_for = target_low.clone();
                    modals.profile_memo_draft = prof.memo.clone().unwrap_or_default();
                }

                let compact = general.is_compact_ui();
                let total_body_h = ui.available_height().max(160.0);
                let sidebar_w = (if compact { 215.0_f32 } else { 248.0_f32 })
                    .min((inner_size.x * 0.30).max(185.0));

                let mut view = ProfileView {
                    profiles,
                    prof,
                    own_prof,
                    is_self_profile,
                    target: &target,
                    target_low: &target_low,
                    modals,
                    session: session.as_deref_mut(),
                    general,
                    palette,
                    images,
                    mappings,
                    revealed_spoilers,
                    actions,
                };
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = if compact { 6. } else { 12. };
                    view.sidebar(ui, sidebar_w, total_body_h);
                    hovered_gallery = view.tabs(ui, total_body_h);
                });
            });
        },
    );
    if let Some(prof) = profiles.get(&target_low) {
        if modals.profile_tab == 2 && !prof.images.is_empty() {
            let selected_gallery = crate::profile::gallery_tabs::resolve_selected_gallery(
                &prof.galleries,
                modals.gallery_selected_tab,
            );
            let visible_images =
                crate::profile::gallery_tabs::filter_gallery_images(&prof.images, selected_gallery);
            if let Some((idx, card_rect)) = hovered_gallery {
                if modals.gallery_lightbox_idx.is_none() {
                    if let Some(img) = visible_images.get(idx) {
                        crate::media_ui::render_gallery_hover_preview(
                            ctx, img, card_rect, palette, images,
                        );
                    }
                }
            }
            if let Some(idx) = modals.gallery_lightbox_idx {
                if idx < visible_images.len() {
                    crate::media_ui::render_gallery_lightbox(
                        ctx,
                        &visible_images,
                        idx,
                        palette,
                        images,
                        modals,
                        actions,
                    );
                } else {
                    modals.gallery_lightbox_idx = None;
                }
            }
        }
    }

    if modals.friend_modal.open {
        let own_char = session
            .as_ref()
            .map(|s| s.own_character.as_str())
            .unwrap_or("");
        crate::friend_modal::render_friend_modal(
            ctx,
            &mut modals.friend_modal,
            own_char,
            palette,
            images,
            actions,
        );
    }

    if !open {
        modals.gallery_lightbox_idx = None;
        modals.friend_modal.close();
        modals.dismiss();
    }
}
