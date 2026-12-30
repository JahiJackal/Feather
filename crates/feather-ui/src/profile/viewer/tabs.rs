use super::ProfileView;
use crate::modals::{FriendChange, ModalAction};
use egui::{Color32, RichText, ScrollArea};

impl ProfileView<'_> {
    pub(super) fn tabs(
        &mut self,
        ui: &mut egui::Ui,
        total_body_h: f32,
    ) -> Option<(usize, egui::Rect)> {
        let prof = self.prof;
        let mut hovered_gallery = None;
        // ─── RIGHT MAIN CONTENT AREA (Tabs: Overview / Info / Images / Guestbook / Friends) ───
        let main_w = ui.available_width().max(1.0);
        ui.vertical(|ui| {
            ui.set_width(main_w);
            let top = ui.cursor().top();
            self.tab_bar(ui);
            let body_h = (total_body_h - (ui.cursor().top() - top)).max(80.0);
            if self.modals.profile_tab == 4 {
                self.friends(ui, body_h);
                return;
            }
            ScrollArea::vertical()
                .id_salt(("prof_body_scroll", prof.id, self.modals.profile_tab))
                .max_width(main_w)
                .max_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| match self.modals.profile_tab {
                    0 => self.overview(ui, main_w),
                    1 => self.info(ui, main_w),
                    2 => {
                        hovered_gallery = self.gallery(ui, main_w);
                    }
                    3 if prof.guestbook_enabled => {
                        crate::guestbook_tab::render_guestbook_tab(
                            ui,
                            prof,
                            &mut self.modals.profile_guestbook,
                            self.session.as_deref(),
                            self.general,
                            self.palette,
                            self.images,
                            self.revealed_spoilers,
                            self.actions,
                        );
                    }
                    _ => {}
                });
        });
        hovered_gallery
    }
    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let prof = self.prof;
        let target = self.target;
        let modals = &mut *self.modals;
        let session = &mut self.session;
        let palette = self.palette;
        let actions = &mut *self.actions;
        let public_friends = prof.show_friends && prof.id != 0;
        if !public_friends || modals.profile_friends.character_id != prof.id {
            modals.profile_friends = Default::default();
        }
        if (modals.profile_tab == 3 && !prof.guestbook_enabled)
            || (modals.profile_tab == 4 && !public_friends)
        {
            modals.profile_tab = 0;
        }

        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut modals.profile_tab, 0, "Overview");
            ui.selectable_value(
                &mut modals.profile_tab,
                1,
                format!("Info ({})", prof.infotags.len()),
            );
            ui.selectable_value(
                &mut modals.profile_tab,
                2,
                format!("Images ({})", prof.images.len()),
            );
            if prof.guestbook_enabled {
                let gb_label = if modals.profile_guestbook.character_id == prof.id {
                    if let Some(d) = &modals.profile_guestbook.data {
                        if d.next_page {
                            format!("Guestbook ({}+)", d.posts.len())
                        } else if d.page == 0 {
                            format!("Guestbook ({})", d.posts.len())
                        } else {
                            "Guestbook".to_string()
                        }
                    } else {
                        "Guestbook".to_string()
                    }
                } else {
                    "Guestbook".to_string()
                };
                ui.selectable_value(&mut modals.profile_tab, 3, gb_label);
            }

            if public_friends {
                ui.selectable_value(&mut modals.profile_tab, 4, "Friends");
            }
            // Opposite end of the tab bar: Bookmark (left) + Friend (far right)
            if let Some(sess) = session.as_deref() {
                let is_self = prof.is_self || target.eq_ignore_ascii_case(&sess.own_character);
                let show_friend = !is_self && prof.id > 0;
                let is_bm = sess
                    .with_character(target, |c| c.is_bookmarked)
                    .unwrap_or(false);
                let show_bookmark = is_bm || (!is_self && !prof.prevent_bookmarks);
                if show_friend || show_bookmark {
                    if ui.available_width() < 220.0 {
                        ui.end_row();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if show_friend {
                            let is_any_friend = sess.is_character_friend(target)
                                || sess
                                    .with_character(target, |c| c.is_friend)
                                    .unwrap_or(false)
                                || (modals.friend_modal.target_id == prof.id
                                    && !modals.friend_modal.data.existing.is_empty());
                            let friend_btn = if is_any_friend {
                                ui.add(
                                    egui::Button::new(
                                        RichText::new("Friend").strong().color(Color32::WHITE),
                                    )
                                    .fill(palette.success),
                                )
                                .on_hover_text(format!("Manage friends & requests with {target}"))
                            } else {
                                ui.button("+ Friend").on_hover_text(format!(
                                    "Add {target} as a friend or manage requests"
                                ))
                            };
                            if friend_btn.clicked() {
                                modals.friend_modal.open_for(target.to_owned(), prof.id);
                                actions.push(ModalAction::CharacterFriends {
                                    change: FriendChange::Refresh,
                                    target_name: target.to_owned(),
                                    target_id: prof.id,
                                });
                            }
                        }

                        if show_bookmark
                            && ui
                                .button(if is_bm {
                                    "★ Unbookmark"
                                } else {
                                    "☆ Bookmark"
                                })
                                .clicked()
                        {
                            actions.push(ModalAction::ToggleBookmark {
                                name: target.to_owned(),
                                add: !is_bm,
                            });
                        }
                    });
                }
            }
        });
        ui.separator();
    }
    fn gallery(&mut self, ui: &mut egui::Ui, main_w: f32) -> Option<(usize, egui::Rect)> {
        let prof = self.prof;
        let target_low = self.target_low;
        let modals = &mut *self.modals;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let actions = &mut *self.actions;
        if modals.gallery_tab_for_char != target_low {
            modals.gallery_tab_for_char = target_low.to_owned();
            modals.gallery_selected_tab = None;
        }
        let mut selected_gallery = crate::profile::gallery_tabs::resolve_selected_gallery(
            &prof.galleries,
            modals.gallery_selected_tab,
        );
        if crate::profile::gallery_tabs::render_gallery_tabs_bar(
            ui,
            main_w,
            &prof.galleries,
            prof.images.len(),
            &mut selected_gallery,
            palette,
        ) {
            modals.gallery_lightbox_idx = None;
        }
        modals.gallery_selected_tab = Some(selected_gallery);
        let visible_images =
            crate::profile::gallery_tabs::filter_gallery_images(&prof.images, selected_gallery);
        crate::media_ui::render_profile_gallery(
            ui,
            main_w,
            &visible_images,
            general,
            palette,
            images,
            modals,
            actions,
        )
    }
}
