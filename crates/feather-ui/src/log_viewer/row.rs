use crate::bbcode_render::{BBCodeRenderCtx, PreparedText};
use crate::chat_overlays::format_message_timestamp;
use crate::hover_card::check_character_hover;
use crate::media::{add_avatar_image, ImageCache};
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use chrono::Local;
use egui::{Color32, RichText, Sense, Stroke, Vec2};
use fchat_core::ChatSession;
use fchat_protocol::{Character, Gender};
use fchat_storage::{GeneralSettings, LogMessageType, LogRecord};
use std::collections::{HashMap, HashSet};

#[allow(clippy::too_many_arguments)]
pub fn render_log_row(
    ui: &mut egui::Ui,
    rec: &LogRecord,
    rec_idx: usize,
    log_char: &str,
    log_conv_key: &str,
    local_dt: chrono::DateTime<Local>,
    today: chrono::NaiveDate,
    body: &PreparedText,
    chars_ref: &HashMap<String, Character>,
    session: Option<&ChatSession>,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let ts = format_message_timestamp(
        local_dt,
        today,
        general.use_12_hour_time,
        general.show_seconds,
    );
    let bg = match rec.msg_type {
        LogMessageType::Warn | LogMessageType::Bcast => palette.warn_bg,
        LogMessageType::Ad => palette.ad_bg,
        _ => Color32::TRANSPARENT,
    };
    let sender_color = if let Some(cc) = images.effective_name_color_override(&rec.sender) {
        palette.character_name_color(
            Gender::None,
            Some(cc),
            general.colorblind_mode,
            general.show_custom_name_colors,
        )
    } else {
        chars_ref
            .get(&rec.sender.to_lowercase())
            .map(|c| palette.gender_color(c.effective_gender(), general.colorblind_mode))
            .unwrap_or(palette.text_primary)
    };

    let scope = format!("log:{log_char}:{log_conv_key}:{rec_idx}");
    let char_pinned = session
        .map(|s| s.char_settings.favorite_eicons.as_slice())
        .unwrap_or(&[]);

    let mut rctx = BBCodeRenderCtx {
        palette,
        colorblind: general.colorblind_mode,
        show_gender_markers: general.show_gender_markers,
        animated_eicons: general.animated_eicons,
        base_font_size: if rec.msg_type == LogMessageType::Event {
            general.font_size * 0.9
        } else {
            general.font_size
        },
        characters: chars_ref,
        images,
        revealed_spoilers,
        scope_id: &scope,
        hover_preview_links: true,
        allow_visualiser_embeds: false,
        inlines: None,
        underline_users: true,
        pinned_eicons: &general.pinned_eicons,
        eicon_categories: &general.eicon_categories,
        char_pinned_eicons: char_pinned,
    };
    let compact = general.is_compact_ui();
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::NONE)
        .inner_margin(if compact {
            egui::Margin::symmetric(5, 1)
        } else {
            egui::Margin::symmetric(8, 4)
        })
        .corner_radius(if compact { 3.5 } else { 5.0 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if compact {
                ui.spacing_mut().item_spacing.y = 0.0;
            }
            if rec.msg_type == LogMessageType::Event {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("[{ts}]"))
                            .small()
                            .color(palette.text_muted),
                    );
                    if let Some(act) = body.render(ui, &mut rctx) {
                        actions.push(act.into());
                    }
                });
            } else {
                ui.horizontal_top(|ui| {
                    let av_sz = if compact { 24.0 } else { 32.0 };
                    let av_rad = if compact { 3.5 } else { 5.0 };
                    if general.show_avatars && !rec.sender.is_empty() {
                        if let Some((tex, sz)) =
                            rctx.images.get_or_load_avatar(ui.ctx(), &rec.sender)
                        {
                            let resp =
                                add_avatar_image(ui, &tex, sz, av_sz, av_rad, Sense::click());
                            check_character_hover(ui, &resp, &rec.sender);
                            if resp.clicked() {
                                actions.push(ModalAction::OpenProfile(rec.sender.clone()));
                            }
                        } else {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(av_sz), Sense::hover());
                            ui.painter().rect_filled(rect, av_rad, palette.panel_bg);
                        }
                    }
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if !rec.sender.is_empty() {
                                let sender_vanished = general.is_vanished(&rec.sender);
                                let display_col = if sender_vanished {
                                    palette.vanished_name_color()
                                } else {
                                    sender_color
                                };
                                let resp = crate::emoji::render::add_character_name_with_emojis(
                                    ui,
                                    "",
                                    &rec.sender,
                                    "",
                                    sender_vanished,
                                    general.character_prefix(&rec.sender),
                                    display_col,
                                    general.font_size,
                                    false,
                                    false,
                                    Sense::click(),
                                );
                                check_character_hover(ui, &resp, &rec.sender);
                                if resp.clicked() {
                                    actions.push(ModalAction::OpenProfile(rec.sender.clone()));
                                }
                            }
                            let tag = match rec.msg_type {
                                LogMessageType::Ad => "AD",
                                LogMessageType::Warn => "WARN",
                                LogMessageType::Roll => "ROLL",
                                LogMessageType::Bcast => "BROADCAST",
                                LogMessageType::Action => "ACTION",
                                _ => "",
                            };
                            if !tag.is_empty() {
                                ui.label(
                                    RichText::new(format!("[{tag}]"))
                                        .small()
                                        .color(palette.warning),
                                );
                            }
                            ui.label(RichText::new(&ts).small().color(palette.text_muted));
                        });

                        if let Some(act) = body.render(ui, &mut rctx) {
                            actions.push(act.into());
                        }
                    });
                });
            }
        });
}
