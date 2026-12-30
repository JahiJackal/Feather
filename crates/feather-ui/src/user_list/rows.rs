//! Right-sidebar user cards and compact gender-colored member rows.

use crate::hover_card::check_character_hover;
use crate::media::{add_avatar_image, ImageCache};
use crate::theme::{gender_marker, ThemePalette};
use egui::{Color32, RichText, Sense, Stroke, Vec2};
use fchat_protocol::{ChannelRank, Character};
use fchat_storage::GeneralSettings;

/// Featured card for a Character Friend on top of the right sidebar, showing their avatar
/// (including Horizon portraits/videos) on the left, gender-colored name, and status line below.
pub fn render_featured_friend_card(
    ui: &mut egui::Ui,
    ch: &Character,
    rank: Option<(ChannelRank, bool)>,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
) -> egui::Response {
    let name_color = if ch.is_ignored {
        palette.text_muted
    } else {
        palette.character_name_color(
            ch.effective_gender(),
            images.effective_name_color_override(&ch.name),
            general.colorblind_mode,
            general.show_custom_name_colors,
        )
    };

    let rank_icon = if ch.is_chat_op {
        "♦ "
    } else {
        match rank {
            Some((ChannelRank::Owner, _)) => "🔑 ",
            Some((ChannelRank::Op, true)) => "🛡 ",
            Some((ChannelRank::Op, false)) => "★ ",
            _ => "",
        }
    };

    let g_mark = if general.show_gender_markers {
        format!("{} ", gender_marker(ch.effective_gender()))
    } else {
        String::new()
    };

    let card_id = ui.make_persistent_id(("feat_friend_card", &ch.name));
    let was_hov = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(card_id).unwrap_or(false));
    let fill = if was_hov {
        Color32::from_rgba_unmultiplied(
            palette.panel_bg.r().saturating_add(14),
            palette.panel_bg.g().saturating_add(14),
            palette.panel_bg.b().saturating_add(18),
            255,
        )
    } else {
        palette.panel_bg
    };
    let border_col = if was_hov {
        palette.accent_hover
    } else {
        palette.border
    };

    let compact = general.effective_compact_friends_list();
    let compact_ui = general.is_compact_ui();
    let frame_resp = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(if compact { 4.5 } else { 6.0 })
        .inner_margin(if compact_ui {
            egui::Margin::symmetric(5, 2)
        } else if compact {
            egui::Margin::symmetric(6, 3)
        } else {
            egui::Margin::symmetric(8, 6)
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = if compact { 5.0 } else { 8.0 };

                // Profile pic on the left with a crisp status dot badge in the corner
                if general.show_avatars {
                    let av_sz = if compact_ui {
                        26.0_f32
                    } else if compact {
                        30.0_f32
                    } else {
                        36.0_f32
                    };
                    let av_rad = if compact { 4.0 } else { 5.0 };
                    let av_rect = if let Some((tex, sz)) =
                        images.get_or_load_avatar(ui.ctx(), &ch.name)
                    {
                        add_avatar_image(ui, &tex, sz, av_sz, av_rad, Sense::hover()).rect
                    } else {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(av_sz), Sense::hover());
                        ui.painter().rect_filled(r, av_rad, palette.body_bg);
                        r
                    };
                    let dot_center = egui::pos2(av_rect.max.x - 3.0, av_rect.max.y - 3.0);
                    crate::status_icon::paint_status_indicator(
                        ui.painter(),
                        dot_center,
                        if compact { 3.0 } else { 3.6 },
                        ch.status,
                        palette.status_color(ch.status),
                        Some(fill),
                        general.use_status_symbols,
                    );
                }

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = if compact { 0.5 } else { 2.0 };
                    let leading = format!("{rank_icon}{g_mark}");
                    crate::emoji::render::add_character_name_with_emojis(
                        ui,
                        &leading,
                        &ch.name,
                        "",
                        false,
                        general.character_prefix(&ch.name),
                        name_color,
                        (general.font_size * if compact_ui { 0.92 } else { 0.96 }).max(11.5),
                        false,
                        false,
                        Sense::hover(),
                    );
                    let status_sub = if !ch.status_text.is_empty() {
                        let plain = fchat_bbcode::strip_bbcode_for_notification(&ch.status_text);
                        let trimmed = plain.trim();
                        if trimmed.is_empty() {
                            ch.status.display_name().to_string()
                        } else {
                            trimmed.to_string()
                        }
                    } else {
                        ch.status.display_name().to_string()
                    };
                    let sub_col = if ch.status_text.is_empty() {
                        palette.status_color(ch.status)
                    } else {
                        palette.text_muted
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(status_sub)
                                .size(
                                    (general.font_size * if compact_ui { 0.78 } else { 0.80 })
                                        .max(10.0),
                                )
                                .color(sub_col),
                        )
                        .truncate()
                        .selectable(false),
                    );
                });
            });
        });

    let resp = frame_resp.response.interact(Sense::click());
    ui.ctx()
        .data_mut(|d| d.insert_temp(card_id, resp.hovered()));

    check_character_hover(ui, &resp, &ch.name);
    resp
}

/// Sleek compact full-width hoverable row for channel members, friends, and bookmarks,
/// always colored according to the character's gender.
pub fn render_user_list_row(
    ui: &mut egui::Ui,
    ch: &Character,
    rank: Option<(ChannelRank, bool)>,
    show_friend_dot: bool,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
) -> egui::Response {
    let name_color = if ch.is_ignored {
        palette.text_muted
    } else {
        palette.character_name_color(
            ch.effective_gender(),
            images.effective_name_color_override(&ch.name),
            general.colorblind_mode,
            general.show_custom_name_colors,
        )
    };

    let rank_icon = if ch.is_chat_op {
        "♦ "
    } else {
        match rank {
            Some((ChannelRank::Owner, _)) => "🔑 ",
            Some((ChannelRank::Op, true)) => "🛡 ",
            Some((ChannelRank::Op, false)) => "★ ",
            _ => "",
        }
    };

    let g_mark = if general.show_gender_markers {
        format!("{} ", gender_marker(ch.effective_gender()))
    } else {
        String::new()
    };

    let row_id = ui.make_persistent_id(("user_row", &ch.name));
    let was_hov = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(row_id).unwrap_or(false));
    let fill = if was_hov {
        palette.panel_bg
    } else {
        Color32::TRANSPARENT
    };

    let compact = general.effective_compact_friends_list();
    let compact_ui = general.is_compact_ui();
    let frame_resp = egui::Frame::new()
        .fill(fill)
        .corner_radius(if compact { 3.5 } else { 5.0 })
        .inner_margin(if compact_ui {
            egui::Margin::symmetric(4, 0)
        } else if compact {
            egui::Margin::symmetric(5, 1)
        } else {
            egui::Margin::symmetric(6, 3)
        })
        .show(ui, |ui| {
            let row_w = ui.available_width();
            ui.set_width(row_w);
            let name_font_sz =
                (general.font_size * if compact_ui { 0.90 } else { 0.94 }).max(11.0);
            let min_row_h = if compact_ui {
                14.0
            } else if compact {
                15.0
            } else {
                18.0
            };
            let row_h = ui
                .fonts(|f| f.row_height(&egui::FontId::proportional(name_font_sz)))
                .max(min_row_h);
            ui.allocate_ui_with_layout(
                Vec2::new(row_w, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let dot_sz = if general.use_status_symbols {
                        12.0
                    } else {
                        10.0
                    };
                    crate::status_icon::add_status_indicator(
                        ui,
                        dot_sz,
                        ch.status,
                        palette.status_color(ch.status),
                        general.use_status_symbols,
                    );

                    let is_friend_or_bm = show_friend_dot && (ch.is_friend || ch.is_bookmarked);
                    let name_max_w =
                        (ui.available_width() - if is_friend_or_bm { 14.0 } else { 2.0 }).max(40.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(name_max_w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let leading = format!("{rank_icon}{g_mark}");
                            crate::emoji::render::add_character_name_with_emojis(
                                ui,
                                &leading,
                                &ch.name,
                                "",
                                false,
                                general.character_prefix(&ch.name),
                                name_color,
                                name_font_sz,
                                false,
                                false,
                                Sense::hover(),
                            );
                        },
                    );

                    if is_friend_or_bm {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (bm_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(
                                egui::pos2(bm_rect.center().x, bm_rect.center().y + 1.0),
                                2.8,
                                palette.bookmark,
                            );
                        });
                    }
                },
            );
        });

    let resp = frame_resp.response.interact(Sense::click());
    ui.ctx()
        .data_mut(|d| d.insert_temp(row_id, resp.hovered()));

    check_character_hover(ui, &resp, &ch.name);
    resp
}
