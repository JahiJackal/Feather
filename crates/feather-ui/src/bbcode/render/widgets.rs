use super::*;
impl Renderer<'_, '_> {
    pub(super) fn widget(
        &mut self,
        ui: &mut Ui,
        node: &BBCodeNode,
        style: TextStyleState,
        groups: &mut mosaics::Groups<'_>,
    ) {
        let rctx = &mut *self.ctx;
        let atoms = &mut self.atoms;
        let action = &mut self.action;
        match node {
            BBCodeNode::Url {
                href,
                label,
                domain,
            } => {
                let vis_link = crate::unit_convert::parse_visualiser_link_label(label);
                let text = format!("{label} [{domain}]");
                let link_color = if vis_link.is_some() {
                    Color32::from_rgb(0x4e, 0xc9, 0x9b)
                } else {
                    Color32::from_rgb(0x5c, 0xa8, 0xff)
                };
                let resp = ui.link(
                    RichText::new(text)
                        .size(rctx.base_font_size * style.scale)
                        .color(link_color),
                );
                atoms.push(SelectableAtom::Atomic {
                    rect: resp.rect,
                    bbcode: if label == href {
                        format!("[url]{href}[/url]")
                    } else {
                        format!("[url={href}]{label}[/url]")
                    },
                });
                if resp.clicked() {
                    if let Some((meas_label, cm, _)) = &vis_link {
                        *action = Some(BBCodeAction::VisualizeMeasurement {
                            label: meas_label.clone(),
                            cm: *cm,
                            image_url: Some(href.clone()),
                        });
                    } else {
                        *action = Some(BBCodeAction::OpenUrl(href.clone()));
                    }
                }
                crate::media_ui::attach_link_context_menu(&resp, href, action);
                if let Some((meas_label, _, converted)) = vis_link {
                    let palette = rctx.palette;
                    let show_img = rctx.hover_preview_links;
                    resp.on_hover_ui(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Click to open in Visualiser: {meas_label} ({converted})"
                            ))
                            .strong()
                            .color(palette.accent_hover),
                        );
                        if show_img {
                            render_hover_media_preview(ui, href, palette, rctx.images);
                        } else {
                            ui.label(RichText::new(href).small().color(palette.text_muted));
                        }
                    });
                } else if rctx.hover_preview_links {
                    let palette = rctx.palette;
                    resp.on_hover_ui(|ui| {
                        render_hover_media_preview(ui, href, palette, rctx.images);
                    });
                } else {
                    resp.on_hover_text(format!("{href}\nRight-click to copy link"));
                }
            }
            BBCodeNode::User(name) => {
                let ch = rctx.characters.get(&name.to_lowercase());
                let custom_col = rctx.images.effective_name_color_override(name);
                let color = if let Some(cc) = custom_col {
                    rctx.palette.character_name_color(
                        fchat_protocol::Gender::None,
                        Some(cc),
                        rctx.colorblind,
                        true,
                    )
                } else {
                    match ch {
                        Some(c) => rctx
                            .palette
                            .gender_color(c.effective_gender(), rctx.colorblind),
                        None => rctx.palette.text_primary,
                    }
                };
                let custom_prefix: Option<String> = ui.ctx().data(|d| {
                    d.get_temp::<std::sync::Arc<std::collections::BTreeMap<String, String>>>(
                        egui::Id::new("global_char_prefixes"),
                    )
                    .and_then(|map| map.get(&name.to_lowercase()).cloned())
                });
                let base_name = crate::theme::format_character_display_name_with_prefix(
                    name,
                    false,
                    custom_prefix.as_deref(),
                );
                let display = if rctx.show_gender_markers {
                    if let Some(c) = ch {
                        format!("{} {}", gender_marker(c.effective_gender()), base_name)
                    } else {
                        base_name
                    }
                } else {
                    base_name
                };
                let resp = crate::chat::widgets::clickable_character_name(
                    ui,
                    &display,
                    color,
                    rctx.base_font_size,
                    style.tags.italic,
                    rctx.underline_users,
                );
                atoms.push(SelectableAtom::Atomic {
                    rect: resp.rect,
                    bbcode: format!("[user]{name}[/user]"),
                });
                check_character_hover(ui, &resp, name);
                if resp.clicked() {
                    *action = Some(BBCodeAction::LeftClickUser(name.clone()));
                } else if resp.secondary_clicked() {
                    *action = Some(BBCodeAction::RightClickUser(name.clone()));
                }
            }
            BBCodeNode::Channel { id, title } => {
                let label = format!(" #{title} ");
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(label)
                                .size(rctx.base_font_size * 0.92)
                                .color(Color32::from_rgb(0x88, 0xc8, 0xff)),
                        )
                        .fill(rctx.palette.panel_bg),
                    )
                    .on_hover_text(format!("Click to join channel {id}"));
                atoms.push(SelectableAtom::Atomic {
                    rect: resp.rect,
                    bbcode: if id.eq_ignore_ascii_case(title) {
                        format!("[channel]{id}[/channel]")
                    } else {
                        format!("[session={title}]{id}[/session]")
                    },
                });
                if resp.clicked() {
                    *action = Some(BBCodeAction::JoinChannel(id.clone()));
                }
            }
            BBCodeNode::VisualiserCompare { payload, summary } => {
                ui.end_row();
                let (rect, clicked) =
                    crate::visualiser::embed::render_visualiser_chat_embed(
                        ui,
                        payload,
                        summary,
                        rctx.base_font_size,
                        rctx.palette,
                        rctx.images,
                        rctx.allow_visualiser_embeds,
                    );
                atoms.push(SelectableAtom::Atomic {
                    rect,
                    bbcode: format!("[i=fvis1://{payload}]{summary}[/i]"),
                });
                if clicked {
                    *action = Some(BBCodeAction::OpenVisualiserSnapshot(payload.clone()));
                }
                ui.end_row();
            }

            BBCodeNode::Icon(name) => {
                let resp = if let Some((tex, sz)) = rctx.images.get_or_load_avatar(ui.ctx(), name) {
                    add_avatar_image(ui, &tex, sz, INLINE_ICON_SIZE, 4.0, Sense::click())
                } else {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::splat(INLINE_ICON_SIZE), Sense::click());
                    ui.painter().rect_filled(rect, 4.0, rctx.palette.panel_bg);
                    resp.on_hover_text(format!("Loading [icon]{name}[/icon]"))
                };
                atoms.push(SelectableAtom::Atomic {
                    rect: resp.rect,
                    bbcode: format!("[icon]{name}[/icon]"),
                });
                check_character_hover(ui, &resp, name);
                if resp.clicked() {
                    *action = Some(BBCodeAction::LeftClickUser(name.clone()));
                } else if resp.secondary_clicked() {
                    *action = Some(BBCodeAction::RightClickUser(name.clone()));
                }
            }
            BBCodeNode::Hr => {
                ui.end_row();
                let sep_resp = ui.separator();
                atoms.push(SelectableAtom::Atomic {
                    rect: sep_resp.rect,
                    bbcode: "[hr]".to_string(),
                });
                ui.end_row();
            }
            BBCodeNode::EIcon(name) => eicons::render(ui, name, rctx, atoms, action, groups),
            BBCodeNode::InlineImage { id, alt } => {
                if let Some(inl) = rctx.inlines.and_then(|map| map.get(id)) {
                    let url = inline_image_url(&inl.hash, &inl.extension);
                    ui.end_row();
                    match rctx.images.get_or_load_media(ui.ctx(), &url) {
                        MediaStatus::Ready { texture, size, .. } => {
                            let max_w = (ui.available_width() - 16.0).clamp(160.0, 720.0);
                            let disp = fit_media_size(size, max_w, 560.0);
                            ui.add_space(rows::padding(style.halign, ui.available_width(), disp.x));
                            let hover = if alt.is_empty() {
                                url.clone()
                            } else {
                                format!("{alt}\n{url}")
                            };
                            let resp = ui
                                .add(
                                    egui::Image::new((texture.id(), disp))
                                        .corner_radius(4.0)
                                        .sense(Sense::click()),
                                )
                                .on_hover_text(format!(
                                    "{hover}\nClick to expand • Right-click to copy link"
                                ));
                            if resp.clicked() {
                                *action = Some(BBCodeAction::OpenMediaLightbox(url.clone()));
                            }
                            resp.context_menu(|ui| {
                                if ui.button("📋 Copy Image Link").clicked() {
                                    ui.ctx().copy_text(url.clone());
                                    ui.close_menu();
                                }
                                if ui.button("🔍 View Full Size").clicked() {
                                    *action = Some(BBCodeAction::OpenMediaLightbox(url.clone()));
                                    ui.close_menu();
                                }
                                if ui.button("🌐 Open in Browser").clicked() {
                                    *action = Some(BBCodeAction::OpenUrl(url.clone()));
                                    ui.close_menu();
                                }
                            });
                        }
                        MediaStatus::Loading => {
                            if let Some(known_size) = rctx.images.known_media_size(&url) {
                                let max_w = (ui.available_width() - 16.0).clamp(160.0, 720.0);
                                let disp = fit_media_size(known_size, max_w, 560.0);
                                ui.add_space(rows::padding(
                                    style.halign,
                                    ui.available_width(),
                                    disp.x,
                                ));
                                let (rect, _) = ui.allocate_exact_size(disp, Sense::hover());
                                ui.painter().rect_filled(rect, 4.0, rctx.palette.panel_bg);
                                let mut child =
                                    ui.new_child(egui::UiBuilder::new().max_rect(rect));
                                child.set_clip_rect(ui.clip_rect().intersect(rect));
                                child.centered_and_justified(|ui| {
                                    ui.spinner();
                                });
                            } else {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    let lbl = if alt.is_empty() {
                                        format!("Loading inline image #{id}...")
                                    } else {
                                        format!("Loading image '{alt}'...")
                                    };
                                    ui.label(
                                        RichText::new(lbl)
                                            .small()
                                            .color(rctx.palette.text_muted),
                                    );
                                });
                            }
                        }
                        MediaStatus::NotMedia => {
                            let lbl = if alt.is_empty() {
                                format!("[Inline image #{id}]")
                            } else {
                                format!("[Image: {alt}]")
                            };
                            if ui.link(lbl).on_hover_text(&url).clicked() {
                                *action = Some(BBCodeAction::OpenUrl(url));
                            }
                        }
                    }
                    ui.end_row();
                }
            }

            _ => unreachable!("only leaf widgets reach the painter"),
        }
    }
}
