use super::ProfileView;
use crate::fonts::bold_font_family;
use crate::media::add_avatar_image;
use crate::modals::{ActiveModal, ModalAction};
use crate::theme::status_glyph;
use egui::{Color32, RichText, ScrollArea, Vec2};
use fchat_protocol::{Gender, Status};

impl ProfileView<'_> {
    pub(super) fn sidebar(&mut self, ui: &mut egui::Ui, sidebar_w: f32, total_body_h: f32) {
        let prof = self.prof;
        let target = self.target;
        let target_low = self.target_low;
        let modals = &mut *self.modals;
        let session = &mut self.session;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let mappings = self.mappings;
        let actions = &mut *self.actions;
        let compact = general.is_compact_ui();
        let pad = if compact { 5i8 } else { 10i8 };
        let pad_both = (pad as f32) * 2.0;
        // ─── LEFT CHARACTER SIDEBAR (Horizon style) ─────────────────
        ui.allocate_ui_with_layout(
            Vec2::new(sidebar_w, total_body_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                crate::modals::surface::inset_frame(palette)
                    .inner_margin(egui::Margin::same(pad))
                    .show(ui, |ui| {
                        let sb_inner_w = (sidebar_w - pad_both).max(150.0);
                        let sb_inner_h = (total_body_h - pad_both).max(120.0);
                        ui.set_min_size(Vec2::new(sb_inner_w, sb_inner_h));
                        ui.set_max_size(Vec2::new(sb_inner_w, sb_inner_h));

                        ScrollArea::vertical()
                            .id_salt(("prof_sidebar_scroll", prof.id))
                            .max_width(sb_inner_w)
                            .max_height(sb_inner_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let sb_content_w = (sb_inner_w - 12.0).max(140.0);
                                ui.set_width(sb_content_w);

                                let online_char = session
                                    .as_deref()
                                    .and_then(|s| s.get_character_cloned(&prof.name));
                                let char_status =
                                    online_char.map(|c| c.status).unwrap_or(Status::Offline);

                                // Centered large profile avatar (fills sidebar width cleanly, proportional height for tall portraits)
                                ui.vertical_centered(|ui| {
                                    let av_w = (ui.available_width() - if compact { 4.0 } else { 8.0 })
                                        .clamp(
                                            if compact { 110.0 } else { 136.0 },
                                            if compact { 148.0 } else { 184.0 },
                                        );
                                    let av_loaded = images.get_or_load_avatar(ui.ctx(), &prof.name);
                                    let av_dims = av_loaded
                                        .as_ref()
                                        .map(|(_, sz)| {
                                            crate::media::profile_avatar_display_size(*sz, av_w)
                                        })
                                        .unwrap_or_else(|| Vec2::splat(av_w));
                                    let (av_rect, _) =
                                        ui.allocate_exact_size(av_dims, egui::Sense::empty());
                                    if let Some((tex, _)) = av_loaded {
                                        egui::Image::new((tex.id(), av_dims))
                                            .corner_radius(8.0)
                                            .paint_at(ui, av_rect);
                                    } else {
                                        ui.painter().rect_filled(av_rect, 8.0, palette.panel_bg);
                                    }
                                    if char_status != Status::Offline {
                                        let dot_center =
                                            egui::pos2(av_rect.max.x - 5.0, av_rect.max.y - 5.0);
                                        crate::status_icon::paint_status_indicator(
                                            ui.painter(),
                                            dot_center,
                                            5.2,
                                            char_status,
                                            palette.status_color(char_status),
                                            Some(palette.sidebar_bg),
                                            general.use_status_symbols,
                                        );
                                    }
                                    if !prof.custom_title.is_empty() {
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(&prof.custom_title)
                                                .small()
                                                .family(crate::fonts::italic_font_family())
                                                .color(palette.text_muted),
                                        );
                                    }
                                    if char_status != Status::Offline {
                                        if prof.custom_title.is_empty() {
                                            ui.add_space(6.0);
                                        }
                                        if general.use_status_symbols {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                crate::status_icon::add_status_indicator(
                                                    ui,
                                                    12.0,
                                                    char_status,
                                                    palette.status_color(char_status),
                                                    true,
                                                );
                                                ui.label(
                                                    RichText::new(char_status.display_name())
                                                        .small()
                                                        .color(palette.status_color(char_status)),
                                                );
                                            });
                                        } else {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} {}",
                                                    status_glyph(char_status),
                                                    char_status.display_name()
                                                ))
                                                .small()
                                                .color(palette.status_color(char_status)),
                                            );
                                        }
                                    }
                                });

                                ui.add_space(if compact { 4.0 } else { 8.0 });

                                // PM action button below avatar
                                let btn_h = if compact { 20.0 } else { 26.0 };
                                if ui
                                    .add(
                                        egui::Button::new("💬 PM")
                                            .min_size(Vec2::new(ui.available_width(), btn_h)),
                                    )
                                    .clicked()
                                {
                                    if let Some(sess) = session.as_deref_mut() {
                                        let k = sess.ensure_private_conversation(target);
                                        sess.select_conversation(&k);
                                        modals.gallery_lightbox_idx = None;
                                        modals.friend_modal.close();
                                        modals.return_to_modal = None;
                                        modals.active = ActiveModal::None;
                                    }
                                }

                                // Special blue "Compare" button below PM when this character
                                // has FPM custom Visualiser images and detectable measurements.
                                {
                                    let prof_gender = session
                                        .as_deref()
                                        .and_then(|s| {
                                            s.with_character(&prof.name, |c| c.effective_gender())
                                        })
                                        .unwrap_or(Gender::None);
                                    let ext =
                                        crate::profile::measurements::extract_profile_compare_entries(
                                            prof,
                                            mappings,
                                            prof_gender,
                                        );
                                    if ext.height.is_some() || ext.penis.is_some() {
                                        ui.add_space(4.0);
                                        let mut avail = Vec::new();
                                        if ext.height.is_some() {
                                            avail.push("Height");
                                        }
                                        if ext.penis.is_some() {
                                            avail.push("Penis");
                                        }
                                        if ext.volume.is_some() {
                                            avail.push("Volume");
                                        }
                                        let hover_text = if ext.has_fpm_custom {
                                            format!(
                                                "Open Visualiser with {}'s custom profile images ({})",
                                                prof.name,
                                                avail.join(" & ")
                                            )
                                        } else {
                                            format!(
                                                "Open Visualiser to compare {}'s measurements ({})",
                                                prof.name,
                                                avail.join(" & ")
                                            )
                                        };
                                        let compare_btn = if ext.has_fpm_custom {
                                            egui::Button::new(
                                                RichText::new("📏 Compare")
                                                    .family(bold_font_family())
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(Color32::from_rgb(0x25, 0x63, 0xeb))
                                            .stroke(egui::Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgba_unmultiplied(147, 197, 253, 140),
                                            ))
                                            .corner_radius(5.0)
                                            .min_size(Vec2::new(ui.available_width(), btn_h))
                                        } else {
                                            egui::Button::new("📏 Compare")
                                                .min_size(Vec2::new(ui.available_width(), btn_h))
                                        };
                                        let resp = ui.add(compare_btn).on_hover_text(hover_text);
                                        if ext.has_fpm_custom {
                                            paint_fpm_button_shine(ui, resp.rect);
                                        }
                                        if resp.clicked() {
                                            actions.push(ModalAction::OpenProfileCompare {
                                                character_name: prof.name.clone(),
                                                initial_mode: None,
                                            });
                                        }
                                    }
                                }

                                if let Some((ref st_target, ref st_msg, is_err)) =
                                    modals.profile_friend_status
                                {
                                    if st_target == target_low {
                                        ui.add_space(4.0);
                                        ui.colored_label(
                                            if is_err {
                                                palette.danger
                                            } else {
                                                palette.success
                                            },
                                            RichText::new(st_msg).small().strong(),
                                        );
                                    }
                                }

                                ui.add_space(if compact { 3.0 } else { 6.0 });
                                ui.separator();
                                ui.add_space(if compact { 2.0 } else { 4.0 });

                                super::quick_info::show(ui, prof, mappings, palette);
                                // Inline Memo editor
                                ui.add_space(if compact { 3.0 } else { 6.0 });
                                ui.separator();
                                ui.add_space(if compact { 2.0 } else { 4.0 });
                                ui.label(
                                    RichText::new("Memo")
                                        .small()
                                        .family(bold_font_family())
                                        .color(palette.text_muted),
                                );
                                ui.add(
                                    egui::TextEdit::multiline(&mut modals.profile_memo_draft)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("Personal note about this character..."),
                                );
                                if ui.small_button("Save Memo").clicked() {
                                    actions.push(ModalAction::SaveMemo {
                                        target_name: target.to_owned(),
                                        target_id: prof.id,
                                        note: modals.profile_memo_draft.clone(),
                                    });
                                }

                                // Character List (Alts)
                                if !prof.character_list.is_empty() {
                                    ui.add_space(8.0);
                                    ui.separator();
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "CHARACTERS ({})",
                                            prof.character_list.len()
                                        ))
                                        .small()
                                        .family(bold_font_family())
                                        .color(palette.text_muted),
                                    );
                                    ui.add_space(4.0);
                                    for alt in &prof.character_list {
                                        let alt_col = if let Some(cc) =
                                            images.effective_name_color_override(alt)
                                        {
                                            palette.character_name_color(
                                                Gender::None,
                                                Some(cc),
                                                general.colorblind_mode,
                                                general.show_custom_name_colors,
                                            )
                                        } else {
                                            session
                                                .as_deref()
                                                .and_then(|s| {
                                                    s.with_character(alt, |c| {
                                                        palette.gender_color(
                                                            c.effective_gender(),
                                                            general.colorblind_mode,
                                                        )
                                                    })
                                                })
                                                .unwrap_or(palette.text_primary)
                                        };
                                        let row_resp = ui
                                    .horizontal(|ui| {
                                        if let Some((tex, sz)) = images
                                            .get_or_load_avatar(ui.ctx(), alt)
                                        {
                                            add_avatar_image(
                                                ui,
                                                &tex,
                                                sz,
                                                22.0,
                                                3.0,
                                                egui::Sense::empty(),
                                            );
                                        }
                                        crate::emoji::render::add_character_name_with_emojis(
                                            ui,
                                            "",
                                            alt,
                                            "",
                                            general.is_vanished(alt),
                                            general.character_prefix(alt),
                                            alt_col,
                                            (general.font_size * 0.85).max(11.0),
                                            false,
                                            false,
                                            egui::Sense::click(),
                                        )
                                    })
                                    .inner;
                                        if row_resp.clicked() {
                                            actions.push(ModalAction::OpenProfile(alt.clone()));
                                        } else if row_resp.secondary_clicked() {
                                            actions.push(ModalAction::OpenUserMenu(alt.clone()));
                                        }
                                    }
                                }
                            });
                    });
            },
        );
    }
}

/// Paint a subtle periodic diagonal sheen sweep across the FPM-enhanced Compare button.
fn paint_fpm_button_shine(ui: &egui::Ui, rect: egui::Rect) {
    const PERIOD_SECS: f64 = 3.2;
    const SWEEP_SECS: f64 = 1.05;
    let t = ui.input(|i| i.time) % PERIOD_SECS;
    if t < SWEEP_SECS {
        let raw = (t / SWEEP_SECS) as f32;
        // Smoothstep easing for a natural glossy glint
        let eased = raw * raw * (3.0 - 2.0 * raw);
        let w = rect.width();
        let h = rect.height();
        let skew = h * 0.65;
        let band_w = 28.0_f32;
        let travel = w + skew + band_w * 2.0;
        let cx = rect.min.x - skew - band_w + eased * travel;

        let painter = ui.painter_at(rect);
        let outer = vec![
            egui::Pos2::new(cx - band_w * 0.5 + skew, rect.min.y),
            egui::Pos2::new(cx + band_w * 0.5 + skew, rect.min.y),
            egui::Pos2::new(cx + band_w * 0.5, rect.max.y),
            egui::Pos2::new(cx - band_w * 0.5, rect.max.y),
        ];
        painter.add(egui::Shape::convex_polygon(
            outer,
            Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            egui::Stroke::NONE,
        ));
        let core_w = 10.0_f32;
        let core = vec![
            egui::Pos2::new(cx - core_w * 0.5 + skew, rect.min.y),
            egui::Pos2::new(cx + core_w * 0.5 + skew, rect.min.y),
            egui::Pos2::new(cx + core_w * 0.5, rect.max.y),
            egui::Pos2::new(cx - core_w * 0.5, rect.max.y),
        ];
        painter.add(egui::Shape::convex_polygon(
            core,
            Color32::from_rgba_unmultiplied(255, 255, 255, 58),
            egui::Stroke::NONE,
        ));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(24));
    } else {
        let wait_ms = (((PERIOD_SECS - t) * 1000.0).ceil() as u64).clamp(40, 250);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(wait_ms));
    }
}
