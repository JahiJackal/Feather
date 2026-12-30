//! Right-sidebar user lists (Online Friends & Bookmarks, All Friends & Bookmarks,
//! featured character-friend cards, prominent section dividers, and gender-colored member rows).

mod rows;
pub use rows::{render_featured_friend_card, render_user_list_row};

use crate::media::ImageCache;
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use egui::{ScrollArea, Sense, Stroke, Vec2};
use fchat_core::ChatSession;
use fchat_protocol::{Character, Status};
use fchat_storage::GeneralSettings;

/// Centered section divider for friends & member list groups
/// (e.g. Character Friends, Friends, Bookmarks, Members) with flanking horizontal rules.
pub fn render_user_list_section_header(
    ui: &mut egui::Ui,
    title: &str,
    count: usize,
    general: &GeneralSettings,
    palette: &ThemePalette,
) {
    let compact_ui = general.is_compact_ui();
    let label = format!("{title} ({count})");
    let avail_w = ui.available_width().max(80.0);
    let font_sz = (general.font_size * if compact_ui { 0.94 } else { 0.98 }).clamp(12.5, 16.5);
    let text_col = palette.text_primary.lerp_to_gamma(palette.text_muted, 0.10);
    let font = egui::FontId::proportional(font_sz);
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(label, font, text_col);

    let text_w = galley.size().x.min(avail_w);
    let row_h = (galley.size().y + if compact_ui { 4.0 } else { 8.0 })
        .max(if compact_ui { 18.0 } else { 22.0 });

    let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::empty());
    let painter = ui.painter();
    let text_left = (rect.center().x - text_w * 0.5).max(rect.min.x);
    let text_right = (text_left + text_w).min(rect.max.x);

    let line_y = rect.center().y;
    let line_col = palette.border.lerp_to_gamma(palette.text_muted, 0.30);
    let line_stroke = Stroke::new(1.0_f32, line_col);
    let rule_gap = 7.0_f32;
    if text_left > rect.min.x + rule_gap + 2.0 {
        painter.line_segment(
            [
                egui::pos2(rect.min.x + 2.0, line_y),
                egui::pos2(text_left - rule_gap, line_y),
            ],
            line_stroke,
        );
    }
    if rect.max.x > text_right + rule_gap + 2.0 {
        painter.line_segment(
            [
                egui::pos2(text_right + rule_gap, line_y),
                egui::pos2(rect.max.x - 2.0, line_y),
            ],
            line_stroke,
        );
    }

    let text_pos = egui::pos2(text_left, rect.center().y - galley.size().y * 0.5);
    painter
        .with_clip_rect(rect)
        .galley(text_pos, galley, text_col);
}

/// Render the right-sidebar "Friends" tab (currently online Character Friends, Other Friends, and Bookmarks).
pub fn render_online_friends_tab(
    ui: &mut egui::Ui,
    sess: &ChatSession,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    actions: &mut Vec<ModalAction>,
) {
    ScrollArea::vertical()
        .id_salt("right_friends_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let chars = sess.characters_read();
            let mut online_char_friends: Vec<&Character> = chars
                .values()
                .filter(|c| {
                    !general.is_vanished(&c.name)
                        && sess.is_character_friend(&c.name)
                        && c.status != Status::Offline
                })
                .collect();
            online_char_friends.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

            let mut online_friends: Vec<&Character> = chars
                .values()
                .filter(|c| {
                    !general.is_vanished(&c.name)
                        && c.is_friend
                        && !sess.is_character_friend(&c.name)
                        && c.status != Status::Offline
                })
                .collect();
            online_friends.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

            let mut online_bookmarks: Vec<&Character> = chars
                .values()
                .filter(|c| {
                    !general.is_vanished(&c.name)
                        && c.is_bookmarked
                        && !c.is_friend
                        && !sess.is_character_friend(&c.name)
                        && c.status != Status::Offline
                })
                .collect();
            online_bookmarks.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

            render_categorized_sections(
                ui,
                &online_char_friends,
                &online_friends,
                &online_bookmarks,
                general,
                palette,
                images,
                actions,
            );
        });
}

/// Render the right-sidebar "All Friends" tab (both online & offline),
/// cleanly separated into Character Friends, Other Friends, and Bookmarks.
pub fn render_all_friends_tab(
    ui: &mut egui::Ui,
    sess: &ChatSession,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    actions: &mut Vec<ModalAction>,
) {
    ScrollArea::vertical()
        .id_salt("right_all_friends_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let online_then_alpha = |a: &&Character, b: &&Character| {
                let ao = a.status != Status::Offline;
                let bo = b.status != Status::Offline;
                bo.cmp(&ao)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            };

            let chars = sess.characters_read();
            let mut char_friends: Vec<&Character> = chars
                .values()
                .filter(|c| !general.is_vanished(&c.name) && sess.is_character_friend(&c.name))
                .collect();
            char_friends.sort_by(online_then_alpha);

            let mut other_friends: Vec<&Character> = chars
                .values()
                .filter(|c| {
                    !general.is_vanished(&c.name)
                        && c.is_friend
                        && !sess.is_character_friend(&c.name)
                })
                .collect();
            other_friends.sort_by(online_then_alpha);

            let mut bookmarks: Vec<&Character> = chars
                .values()
                .filter(|c| {
                    !general.is_vanished(&c.name)
                        && c.is_bookmarked
                        && !c.is_friend
                        && !sess.is_character_friend(&c.name)
                })
                .collect();
            bookmarks.sort_by(online_then_alpha);

            render_categorized_sections(
                ui,
                &char_friends,
                &other_friends,
                &bookmarks,
                general,
                palette,
                images,
                actions,
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn render_categorized_sections(
    ui: &mut egui::Ui,
    char_friends: &[&Character],
    other_friends: &[&Character],
    bookmarks: &[&Character],
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    actions: &mut Vec<ModalAction>,
) {
    let mut left_clicked_user: Option<String> = None;
    let mut right_clicked_user: Option<String> = None;
    let compact = general.effective_compact_friends_list();
    let friends_as_names = general.effective_compact_friends_as_names();
    let compact_ui = general.is_compact_ui();
    if compact {
        ui.spacing_mut().item_spacing.y = 0.0;
    }

    if !char_friends.is_empty() {
        render_user_list_section_header(
            ui,
            "CHARACTER FRIENDS",
            char_friends.len(),
            general,
            palette,
        );
        ui.add_space(if compact { 2.0 } else { 4.0 });
        for &c in char_friends {
            let resp = if !friends_as_names && c.status != Status::Offline {
                let r = render_featured_friend_card(ui, c, None, general, palette, images);
                ui.add_space(if compact_ui {
                    1.5
                } else if compact {
                    2.0
                } else {
                    3.0
                });
                r
            } else {
                render_user_list_row(ui, c, None, false, general, palette, images)
            };
            if resp.clicked() {
                left_clicked_user = Some(c.name.clone());
            } else if resp.secondary_clicked() {
                right_clicked_user = Some(c.name.clone());
            }
        }
        ui.add_space(if compact_ui {
            3.0
        } else if compact {
            5.0
        } else {
            7.0
        });
    }

    if !other_friends.is_empty() {
        render_user_list_section_header(ui, "FRIENDS", other_friends.len(), general, palette);
        ui.add_space(if compact { 2.0 } else { 3.0 });
        for &c in other_friends {
            let resp = render_user_list_row(ui, c, None, false, general, palette, images);
            if resp.clicked() {
                left_clicked_user = Some(c.name.clone());
            } else if resp.secondary_clicked() {
                right_clicked_user = Some(c.name.clone());
            }
        }
        ui.add_space(if compact_ui {
            3.0
        } else if compact {
            5.0
        } else {
            7.0
        });
    }

    if !bookmarks.is_empty() {
        render_user_list_section_header(ui, "BOOKMARKS", bookmarks.len(), general, palette);
        ui.add_space(if compact { 2.0 } else { 3.0 });
        for &c in bookmarks {
            let resp = render_user_list_row(ui, c, None, false, general, palette, images);
            if resp.clicked() {
                left_clicked_user = Some(c.name.clone());
            } else if resp.secondary_clicked() {
                right_clicked_user = Some(c.name.clone());
            }
        }
    }

    if let Some(u) = left_clicked_user {
        actions.push(ModalAction::OpenProfile(u));
    } else if let Some(u) = right_clicked_user {
        actions.push(ModalAction::OpenUserMenu(u));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Rect;
    use fchat_storage::ThemeKind;

    #[test]
    fn friends_dividers_are_centered_bold_and_compact_friends_keeps_cards_by_default() {
        let ctx = egui::Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
        palette.apply_to_egui(&ctx, 14.0);
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut images =
            ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.path().into());

        let mut cf = Character::new("Alice");
        cf.status = Status::Looking;
        cf.status_text = "Ready for RP".into();
        let mut fr = Character::new("Bob");
        fr.status = Status::Online;
        let mut bm = Character::new("Carol");
        bm.status = Status::Online;

        let mut run = |general: &GeneralSettings| -> egui::FullOutput {
            palette.apply_to_egui_with_density(&ctx, general.font_size, general.ui_density);
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(260., 500.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(240.0);
                        render_categorized_sections(
                            ui,
                            &[&cf],
                            &[&fr],
                            &[&bm],
                            general,
                            &palette,
                            &mut images,
                            &mut vec![],
                        );
                    });
                },
            )
        };

        // 1. Compact friends list keeps Character Friends as featured cards (shows status subtitle).
        let mut compact_cards = GeneralSettings::default();
        compact_cards.compact_friends_list = true;
        let out_cards = run(&compact_cards);

        let texts: Vec<&str> = out_cards
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t.contains("Ready for RP")),
            "Character Friend card should still render status text when compact_friends_as_names is off: {texts:?}"
        );

        // Verify all three dividers are centered within the 240px column.
        for heading in ["CHARACTER FRIENDS (1)", "FRIENDS (1)", "BOOKMARKS (1)"] {
            let text_shape = out_cards
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == heading => Some(t),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing divider '{heading}' in {texts:?}"));
            let center_x = text_shape.pos.x + text_shape.galley.size().x * 0.5;
            assert!(
                (center_x - 128.0).abs() < 12.0,
                "divider '{heading}' center {center_x} should be horizontally centered"
            );
            assert!(
                text_shape.galley.job.sections[0].format.font_id.size >= 12.5,
                "divider '{heading}' should be bigger than small text"
            );
        }

        // 2. Enabling the secondary option converts Character Friends to plain name rows (no status card subtitle).
        let mut compact_names = compact_cards.clone();
        compact_names.compact_friends_as_names = true;
        let out_names = run(&compact_names);
        let texts_names: Vec<&str> = out_names
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect();
        assert!(
            !texts_names.iter().any(|t| t.contains("Ready for RP")),
            "Character Friend should render as a plain name row when compact_friends_as_names is on: {texts_names:?}"
        );
    }
}
