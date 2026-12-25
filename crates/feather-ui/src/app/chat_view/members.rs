use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::app::MemberSortMode;
use crate::icons::{header_icon_button, IconKind};
use crate::modals::ModalAction;
use crate::user_list::{
    render_all_friends_tab, render_featured_friend_card, render_online_friends_tab,
    render_user_list_row,
};
use egui::{Color32, RichText, ScrollArea, Sense, Stroke, Vec2};
use fchat_core::ConversationKind;
use fchat_protocol::{Gender, Status};

impl ChatView<'_> {
    pub(super) fn members(&mut self) {
        let ctx = self.ctx;
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let tab_id = self.modals.tab_id;
        let actions = &mut self.actions;
        let ChatUi {
            right_tab,
            member_filter,
            member_sort,
            member_filter_statuses,
            member_filter_genders,
            show_member_filter_panel,
            ..
        } = &mut *self.chat_ui;
        // ─── RIGHT SIDEBAR (Friends / Members / Inline Profile) ─────────
        let active_kind = sess.active_conversation().kind;
        let active_chan_id = sess.active_conversation().channel_id.clone();

        egui::SidePanel::right("feather_right_sidebar")
            .resizable(true)
            .default_width(240.0)
            .width_range(190.0..=380.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .inner_margin(egui::Margin::same(8))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                ui.push_id(tab_id, |ui| {
                    let tab1_label = match active_kind {
                        ConversationKind::Channel => {
                            let total = active_chan_id
                                .as_deref()
                                .and_then(|id| sess.channels.get(&id.to_lowercase()))
                                .map(|c| c.members.len())
                                .unwrap_or(0);
                            format!("Members ({total})")
                        }
                        ConversationKind::Private | ConversationKind::Console => {
                            "All Friends".into()
                        }
                    };

                    // Sleek full-width 2-segment tab bar matching the left sidebar's modern style
                    egui::Frame::new()
                        .fill(palette.body_bg)
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::same(3))
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let half_w = ((ui.available_width() - 3.0) * 0.5).max(60.0);
                                for (idx, lbl) in
                                    [(0usize, "Friends".to_string()), (1usize, tab1_label)]
                                {
                                    let active = *right_tab == idx;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(half_w, 26.0),
                                        Sense::click(),
                                    );
                                    let fill = if active {
                                        palette.panel_bg
                                    } else if resp.hovered() {
                                        Color32::from_rgba_unmultiplied(
                                            palette.panel_bg.r(),
                                            palette.panel_bg.g(),
                                            palette.panel_bg.b(),
                                            130,
                                        )
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    if fill != Color32::TRANSPARENT {
                                        ui.painter().rect_filled(rect, 4.0, fill);
                                    }
                                    if active {
                                        ui.painter().rect_stroke(
                                            rect,
                                            4.0,
                                            Stroke::new(1.0_f32, palette.border),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    let text_col = if active {
                                        palette.text_primary
                                    } else if resp.hovered() {
                                        palette.text_primary
                                    } else {
                                        palette.text_muted
                                    };
                                    let galley = ui.painter().layout_no_wrap(
                                        lbl,
                                        egui::FontId::proportional(
                                            (general.font_size * 0.90).max(11.5),
                                        ),
                                        text_col,
                                    );
                                    let tpos = egui::pos2(
                                        rect.center().x - galley.size().x * 0.5,
                                        rect.center().y - galley.size().y * 0.5,
                                    );
                                    ui.painter().galley(tpos, galley, text_col);
                                    if resp.clicked() {
                                        *right_tab = idx;
                                    }
                                }
                            });
                        });
                    ui.add_space(6.0);

                    if *right_tab == 0 {
                        // Online Friends & Bookmarks
                        render_online_friends_tab(ui, sess, general, palette, images, actions);
                    } else {
                        match active_kind {
                            ConversationKind::Channel => {
                                let Some(cid) = active_chan_id.as_deref() else {
                                    return;
                                };
                                let Some(chan) = sess.channels.get(&cid.to_lowercase()) else {
                                    return;
                                };

                                let chars = sess.characters_read();
                                let mut names = chan.sorted_member_names(&chars);
                                let total = names.len();

                                // Apply name/status/gender filters (and exclude vanished users from online lists)
                                let flt = member_filter.to_lowercase();
                                names.retain(|n| {
                                    if general.is_vanished(n) {
                                        return false;
                                    }
                                    if !flt.is_empty() && !n.to_lowercase().contains(&flt) {
                                        return false;
                                    }
                                    if let Some(c) = chars.get(&n.to_lowercase()) {
                                        if !member_filter_statuses.is_empty()
                                            && !member_filter_statuses.contains(&c.status)
                                        {
                                            return false;
                                        }
                                        if !member_filter_genders.is_empty()
                                            && !member_filter_genders
                                                .contains(&c.effective_gender())
                                        {
                                            return false;
                                        }
                                    }
                                    true
                                });

                                // Apply alternate sort modes
                                match *member_sort {
                                    MemberSortMode::Normal => {}
                                    MemberSortMode::Status => {
                                        names.sort_by(|a, b| {
                                            let sa = chars
                                                .get(&a.to_lowercase())
                                                .map(|c| c.status.sort_rank())
                                                .unwrap_or(9);
                                            let sb = chars
                                                .get(&b.to_lowercase())
                                                .map(|c| c.status.sort_rank())
                                                .unwrap_or(9);
                                            sa.cmp(&sb).then_with(|| {
                                                a.to_lowercase().cmp(&b.to_lowercase())
                                            })
                                        });
                                    }
                                    MemberSortMode::Gender => {
                                        names.sort_by(|a, b| {
                                            let ga = chars
                                                .get(&a.to_lowercase())
                                                .map(|c| c.effective_gender().sort_rank())
                                                .unwrap_or(9);
                                            let gb = chars
                                                .get(&b.to_lowercase())
                                                .map(|c| c.effective_gender().sort_rank())
                                                .unwrap_or(9);
                                            ga.cmp(&gb).then_with(|| {
                                                a.to_lowercase().cmp(&b.to_lowercase())
                                            })
                                        });
                                    }
                                }

                                if names.len() != total {
                                    ui.label(
                                        RichText::new(format!(
                                            "Showing {} / {} members",
                                            names.len(),
                                            total
                                        ))
                                        .small()
                                        .color(palette.text_muted),
                                    );
                                }

                                let filter_height = if *show_member_filter_panel {
                                    174.0
                                } else {
                                    36.0
                                };
                                let list_h = (ui.available_height() - filter_height).max(100.0);

                                let mut left_clicked_member: Option<String> = None;
                                let mut right_clicked_member: Option<String> = None;
                                let (char_friend_names, other_member_names): (
                                    Vec<&String>,
                                    Vec<&String>,
                                ) = names.iter().partition(|n| sess.is_character_friend(n));

                                ScrollArea::vertical()
                                    .id_salt(("right_members_scroll", cid))
                                    .max_height(list_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if !char_friend_names.is_empty() {
                                            ui.label(
                                                RichText::new(format!(
                                                    "CHARACTER FRIENDS ({})",
                                                    char_friend_names.len()
                                                ))
                                                .small()
                                                .strong()
                                                .color(palette.text_muted),
                                            );
                                            ui.add_space(3.0);
                                            for name in &char_friend_names {
                                                let rank = chan.member_rank(name);
                                                if let Some(c) = chars.get(&name.to_lowercase()) {
                                                    let resp = render_featured_friend_card(
                                                        ui,
                                                        c,
                                                        Some((rank, chan.is_private())),
                                                        general,
                                                        palette,
                                                        images,
                                                    );
                                                    if resp.clicked() {
                                                        left_clicked_member = Some((*name).clone());
                                                    } else if resp.secondary_clicked() {
                                                        right_clicked_member =
                                                            Some((*name).clone());
                                                    }
                                                    ui.add_space(3.0);
                                                }
                                            }
                                            if !other_member_names.is_empty() {
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "MEMBERS ({})",
                                                        other_member_names.len()
                                                    ))
                                                    .small()
                                                    .strong()
                                                    .color(palette.text_muted),
                                                );
                                                ui.add_space(2.0);
                                            }
                                        }
                                        for name in &other_member_names {
                                            let rank = chan.member_rank(name);
                                            let resp =
                                                if let Some(c) = chars.get(&name.to_lowercase()) {
                                                    render_user_list_row(
                                                        ui,
                                                        c,
                                                        Some((rank, chan.is_private())),
                                                        true,
                                                        general,
                                                        palette,
                                                        images,
                                                    )
                                                } else {
                                                    let tmp = fchat_protocol::Character::new(*name);
                                                    render_user_list_row(
                                                        ui,
                                                        &tmp,
                                                        Some((rank, chan.is_private())),
                                                        true,
                                                        general,
                                                        palette,
                                                        images,
                                                    )
                                                };
                                            if resp.clicked() {
                                                left_clicked_member = Some((*name).clone());
                                            } else if resp.secondary_clicked() {
                                                right_clicked_member = Some((*name).clone());
                                            }
                                        }
                                    });
                                if let Some(u) = left_clicked_member {
                                    actions.push(ModalAction::OpenProfile(u));
                                } else if let Some(u) = right_clicked_member {
                                    actions.push(ModalAction::OpenUserMenu(u));
                                }

                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(member_filter)
                                            .hint_text("Filter members...")
                                            .desired_width((ui.available_width() - 36.0).max(80.0)),
                                    );
                                    let active_f = *member_sort != MemberSortMode::Normal
                                        || !member_filter_statuses.is_empty()
                                        || !member_filter_genders.is_empty();
                                    if header_icon_button(
                                        ui,
                                        IconKind::Sliders,
                                        None,
                                        *show_member_filter_panel || active_f,
                                        None,
                                        palette.text_muted,
                                        palette.text_primary,
                                        palette.button_hover_bg(),
                                        palette.accent,
                                        "Sort & Filter Members",
                                    )
                                    .clicked()
                                    {
                                        *show_member_filter_panel = !*show_member_filter_panel;
                                    }
                                });

                                if *show_member_filter_panel {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Sort:").small());
                                        ui.selectable_value(
                                            member_sort,
                                            MemberSortMode::Normal,
                                            "Normal",
                                        );
                                        ui.selectable_value(
                                            member_sort,
                                            MemberSortMode::Status,
                                            "Status",
                                        );
                                        ui.selectable_value(
                                            member_sort,
                                            MemberSortMode::Gender,
                                            "Gender",
                                        );
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        for st in [
                                            Status::Looking,
                                            Status::Online,
                                            Status::Idle,
                                            Status::Away,
                                            Status::Busy,
                                        ] {
                                            let mut chk = member_filter_statuses.contains(&st);
                                            if ui.checkbox(&mut chk, st.as_str()).changed() {
                                                if chk {
                                                    member_filter_statuses.insert(st);
                                                } else {
                                                    member_filter_statuses.remove(&st);
                                                }
                                            }
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        for g in Gender::ALL {
                                            let mut chk = member_filter_genders.contains(&g);
                                            if ui.checkbox(&mut chk, g.as_str()).changed() {
                                                if chk {
                                                    member_filter_genders.insert(g);
                                                } else {
                                                    member_filter_genders.remove(&g);
                                                }
                                            }
                                        }
                                    });
                                }
                            }
                            ConversationKind::Private | ConversationKind::Console => {
                                render_all_friends_tab(ui, sess, general, palette, images, actions);
                            }
                        }
                    }
                })
            });
    }
}
