use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn collapse(
    ui: &mut Ui,
    title: &str,
    children: &[BBCodeNode],
    style: TextStyleState,
    rctx: &mut BBCodeRenderCtx<'_>,
    spoiler_counter: &mut usize,
    atoms: &mut Vec<SelectableAtom>,
    action: &mut Option<BBCodeAction>,
) {
    ui.end_row();
    let cid = crate::modals::state::scoped_id(
        ui.ctx(),
        ("bbcode_collapse_card", rctx.scope_id, *spoiler_counter),
    );
    *spoiler_counter += 1;
    let mut is_open = ui.ctx().data(|d| d.get_temp::<bool>(cid).unwrap_or(false));

    // Noticeable bordered card for [collapse=Title]...[/collapse]
    let card_stroke = if is_open {
        Stroke::new(1.2_f32, rctx.palette.accent)
    } else {
        Stroke::new(1.0_f32, rctx.palette.border)
    };
    let card_w = (ui.available_width() - 2.0 * card_stroke.width).max(1.0);
    egui::Frame::new()
        .fill(rctx.palette.panel_bg)
        .stroke(card_stroke)
        .corner_radius(7.0)
        .inner_margin(egui::Margin::same(0))
        .outer_margin(egui::Margin {
            bottom: 3,
            ..Default::default()
        })
        .show(ui, |ui| {
            ui.set_width(card_w);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // Clickable card header strip
                let (hdr_rect, hdr_resp) =
                    ui.allocate_exact_size(Vec2::new(card_w, 30.0), Sense::click());
                let hdr_fill = if hdr_resp.hovered() {
                    rctx.palette.panel_bg
                } else {
                    rctx.palette.sidebar_bg
                };
                let corner = if is_open {
                    egui::CornerRadius {
                        nw: 7,
                        ne: 7,
                        sw: 0,
                        se: 0,
                    }
                } else {
                    egui::CornerRadius::same(7)
                };
                ui.painter().rect_filled(hdr_rect, corner, hdr_fill);

                let chevron = if is_open { "▾" } else { "▸" };
                let chev_galley = ui.painter().layout_no_wrap(
                    chevron.to_string(),
                    egui::FontId::proportional(14.0),
                    rctx.palette.accent_hover,
                );
                ui.painter().galley(
                    egui::pos2(
                        hdr_rect.min.x + 10.0,
                        hdr_rect.center().y - chev_galley.size().y * 0.5,
                    ),
                    chev_galley,
                    rctx.palette.accent_hover,
                );

                let title_text = if title.trim().is_empty() {
                    "Details".to_string()
                } else {
                    title.to_owned()
                };
                let title_max_w = (card_w - 34.0).max(80.0);
                let title_galley = layout_inline_bbcode_title(
                    ui,
                    &title_text,
                    style,
                    rctx.palette,
                    rctx.base_font_size,
                    title_max_w,
                );
                // Honor the enclosing [center]/[right]/[left] alignment for the title.
                let title_x = match style.halign {
                    egui::Align::Center => (hdr_rect.center().x - title_galley.size().x * 0.5)
                        .max(hdr_rect.min.x + 26.0),
                    egui::Align::Max => {
                        hdr_rect.min.x + 26.0 + (title_max_w - title_galley.size().x).max(0.0)
                    }
                    _ => hdr_rect.min.x + 26.0,
                };
                ui.painter().galley(
                    egui::pos2(title_x, hdr_rect.center().y - title_galley.size().y * 0.5),
                    title_galley,
                    rctx.palette.text_primary,
                );

                if hdr_resp.clicked() {
                    is_open = !is_open;
                    ui.ctx().data_mut(|d| d.insert_temp(cid, is_open));
                }

                if is_open {
                    // Hairline divider between header and card body
                    ui.painter().line_segment(
                        [
                            egui::pos2(hdr_rect.min.x + 1.0, hdr_rect.max.y),
                            egui::pos2(hdr_rect.max.x - 1.0, hdr_rect.max.y),
                        ],
                        Stroke::new(1.0_f32, rctx.palette.border),
                    );
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width((card_w - 24.0).max(1.0));
                            aligned_lines(
                                ui,
                                children,
                                style,
                                rctx,
                                spoiler_counter,
                                atoms,
                                action,
                            );
                        });
                }
            });
        });
    ui.end_row();
}

pub(super) fn aligned_lines(
    ui: &mut Ui,
    children: &[BBCodeNode],
    style: TextStyleState,
    rctx: &mut BBCodeRenderCtx<'_>,
    spoiler_counter: &mut usize,
    atoms: &mut Vec<SelectableAtom>,
    action: &mut Option<BBCodeAction>,
) {
    let sub_lines = split_ast_lines(children);
    let sub_has_eicon = contains_eicon(children);
    ui.vertical(|ui| {
        if sub_has_eicon {
            ui.spacing_mut().item_spacing.y = 0.0;
        }
        for (li, ln) in sub_lines.iter().enumerate() {
            if li > 0 {
                atoms.push(SelectableAtom::Newline);
            }
            if ln.is_empty() {
                ui.add_space((rctx.base_font_size * 0.65).max(8.0));
                continue;
            }
            let ih = max_inline_icon_height(ln);
            ui.scope(|ui| {
                if ih > 0.0 {
                    ui.spacing_mut().interact_size.y = ih;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if sub_has_eicon {
                        ui.spacing_mut().item_spacing.y = 0.0;
                    }
                    render_nodes(ui, ln, style, rctx, spoiler_counter, atoms, action);
                });
            });
        }
    });
}

pub(super) fn padding(align: egui::Align, width: f32, used: f32) -> f32 {
    (width - used).max(0.0) * align.to_factor()
}

// Text-only lines use LayoutJob alignment. Mixed rows need a single offset for
// the entire group so an icon and its caption stay next to each other.
pub(super) fn widget_rows(
    ui: &Ui,
    items: &mut [InlineItem<'_>],
    align: egui::Align,
    size: f32,
    palette: &ThemePalette,
) -> Vec<(usize, f32)> {
    if align == egui::Align::Min || !items.iter().any(|x| matches!(x, InlineItem::Widget { .. })) {
        return Vec::new();
    }
    let width = ui.available_width();
    let mut rows = Vec::new();
    let (mut start, mut used, mut i) = (0, 0.0, 0);
    while i < items.len() {
        let first = i;
        let w = match &items[i] {
            InlineItem::TextSpan { .. } => {
                let mut job = egui::text::LayoutJob::default();
                while let Some(InlineItem::TextSpan { text, style }) = items.get(i) {
                    let fmt =
                        crate::bbcode::inline_layout::text_format_for_style(*style, palette, size);
                    job.append(text, 0.0, fmt);
                    i += 1;
                }
                ui.fonts(|f| f.layout_job(job)).size().x
            }
            InlineItem::Widget { node, style } => {
                i += 1;
                match node {
                    BBCodeNode::Icon(_) => 40.0,
                    BBCodeNode::EIcon(_) => 50.0,
                    BBCodeNode::Url { label, domain, .. } => {
                        ui.painter()
                            .layout_no_wrap(
                                format!("{label} [{domain}]"),
                                egui::FontId::proportional(size * style.scale),
                                palette.text_primary,
                            )
                            .size()
                            .x
                    }
                    _ => return Vec::new(),
                }
            }
            InlineItem::Newline => return Vec::new(),
        };
        if used > 0.0 && used + w > width {
            rows.push((start, padding(align, width, used)));
            start = first;
            used = 0.0;
        }
        used += w;
    }
    rows.push((start, padding(align, width, used)));
    for n in 0..rows.len() {
        let start = rows[n].0;
        let end = rows.get(n + 1).map_or(items.len(), |next| next.0);
        let line = &mut items[start..end];
        // A long standalone caption still needs per-line text alignment after wrapping.
        if line
            .iter()
            .any(|item| matches!(item, InlineItem::Widget { .. }))
        {
            for item in line {
                if let InlineItem::TextSpan { style, .. } = item {
                    style.halign = egui::Align::Min;
                }
            }
        } else {
            rows[n].1 = 0.0;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_bbcode::BBCodeParser;
    use fchat_storage::ThemeKind;

    #[test]
    fn title_inherits_outer_color_and_allows_inline_override() {
        let ctx = egui::Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
        let nodes = BBCodeParser::standard().parse("[center][color=blue][collapse=[hr]Blue[color=red]Red[/color][hr]]Body[/collapse][/color][/center]");
        let [BBCodeNode::Center(children)] = nodes.as_slice() else {
            panic!()
        };
        let mut items = Vec::new();
        flatten_inline_items(children, TextStyleState::default(), &mut items);
        let [InlineItem::Widget {
            node: BBCodeNode::Collapse { title, .. },
            style,
        }] = items.as_slice()
        else {
            panic!()
        };
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let title = layout_inline_bbcode_title(ui, title, *style, &palette, 16., 300.);
                let colors: Vec<_> = title.job.sections.iter().map(|s| s.format.color).collect();
                assert_eq!(
                    colors,
                    [
                        Color32::from_rgb(51, 136, 255),
                        Color32::from_rgb(255, 51, 51)
                    ]
                );
            });
        });
    }

    fn with_renderer(test: impl FnOnce(&egui::Context, &mut BBCodeRenderCtx<'_>)) {
        let ctx = egui::Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);

        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut images = ImageCache::new(
            reqwest::Client::new(),
            rt.handle().clone(),
            std::env::temp_dir().join(format!("feather-layout-{}", std::process::id())),
        );
        let mut rctx = BBCodeRenderCtx {
            palette: &palette,
            colorblind: ColorblindMode::None,
            show_gender_markers: false,
            animated_eicons: false,
            base_font_size: 16.,
            characters: &HashMap::new(),
            images: &mut images,
            revealed_spoilers: &mut HashSet::new(),
            scope_id: "test",
            hover_preview_links: false,
            inlines: None,
            underline_users: false,
            pinned_eicons: &[],
            char_pinned_eicons: &[],
        };
        test(&ctx, &mut rctx);
    }

    #[test]
    fn sibling_cards_keep_the_original_width() {
        with_renderer(|ctx, rctx| {
            let nodes = BBCodeParser::standard().parse("[color=blue][center][collapse=First]a[/collapse][/center][/color][center][color=blue][collapse=Second]b[/collapse][collapse=Third]c[/collapse][/color][/center]");
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(640., 800.),
                )),
                ..Default::default()
            };
            let mut bounds = egui::Rect::NOTHING;
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    bounds = ui.available_rect_before_wrap();
                    render_bbcode(ui, &nodes, rctx);
                });
            });
            let headers: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(r)
                        if r.fill == rctx.palette.sidebar_bg && r.rect.height() == 30. =>
                    {
                        Some(r.rect)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(headers.len(), 3);
            for rect in &headers {
                assert!(
                    (rect.right() - (bounds.right() - 1.)).abs() < 0.1,
                    "{headers:?} in {bounds:?}"
                );
            }
        });
    }

    #[test]
    fn nested_dropdown_centers_each_wrapped_icon_row() {
        with_renderer(|ctx, rctx| {
            let nodes = BBCodeParser::standard().parse("[color=blue][center][collapse=Outer][collapse=Inner][eicon]a[/eicon][icon]b[/icon][eicon]c[/eicon][/collapse][/collapse][/center][/color]");
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(190., 600.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let center = ui.available_rect_before_wrap().center().x;
                    let mut atoms = Vec::new();
                    ui.horizontal_wrapped(|ui| {
                        for n in 0..2usize {
                            let id = crate::modals::state::scoped_id(
                                ui.ctx(),
                                ("bbcode_collapse_card", "test", n),
                            );
                            ctx.data_mut(|d| d.insert_temp(id, true));
                        }
                        render_nodes(
                            ui,
                            &nodes,
                            TextStyleState::default(),
                            rctx,
                            &mut 0,
                            &mut atoms,
                            &mut None,
                        );
                    });
                    let icons: Vec<_> = atoms
                        .iter()
                        .filter_map(|a| match a {
                            SelectableAtom::Atomic { rect, .. } => Some(*rect),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(icons.len(), 3);
                    assert!(
                        (icons[0].union(icons[1]).center().x - center).abs() < 1.,
                        "{icons:?}"
                    );
                    assert!((icons[2].center().x - center).abs() < 1., "{icons:?}");
                    assert!(icons[2].top() >= icons[0].bottom());
                });
            });
        });
    }
}
