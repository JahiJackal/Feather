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
                let mut renderer = Renderer::new(rctx, false);
                ui.horizontal_wrapped(|ui| {
                    for n in 0..2usize {
                        let id = crate::modals::state::scoped_id(
                            ui.ctx(),
                            ("bbcode_collapse_card", "test", n),
                        );
                        ctx.data_mut(|d| d.insert_temp(id, true));
                    }
                    renderer.lines(ui, &PreparedText::new(&nodes), egui::Align::Min, None);
                });
                let icons: Vec<_> = renderer
                    .atoms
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

#[test]
fn inline_wrapper_keeps_block_separate_and_passes_style_to_body() {
    let nodes = BBCodeParser::standard()
        .parse("before[color=blue][collapse=Title][b]一\r\n\n二[/b][/collapse]after[/color]");
    let doc = PreparedText::new(&nodes);
    let [before, card, after] = doc.lines.as_slice() else {
        panic!("expected a standalone dropdown")
    };
    assert!(
        matches!(&before.items[..], [Item::Text(t,s)] if t=="before" && s.tags.color.is_none())
    );
    let [Item::Container(document::Container::Collapse { .. }, body, header)] = &card.items[..]
    else {
        panic!()
    };
    assert!(header.tags.color.is_some());
    assert!(
        matches!(&after.items[..], [Item::Text(t,s)] if t=="after" && s.tags.color==header.tags.color && !s.tags.bold)
    );
    assert_eq!(body.lines.len(), 3);
    assert!(body.lines[1].items.is_empty());
    for (i, expected) in [(0, "一"), (2, "二")] {
        assert!(
            matches!(&body.lines[i].items[..], [Item::Text(t,s)] if t==expected && s.tags.bold && s.tags.color==header.tags.color)
        );
    }
}

#[test]
fn opening_card_does_not_transfer_a_revealed_spoiler_to_its_child() {
    with_renderer(|ctx, rctx| {
        let doc = PreparedText::new(&BBCodeParser::standard().parse(
            "[collapse=More][spoiler]hidden[/spoiler][/collapse][spoiler]visible[/spoiler]",
        ));
        rctx.revealed_spoilers.insert("test:sp:2".into());
        for open in [false, true, false] {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let id = crate::modals::state::scoped_id(
                        ctx,
                        ("bbcode_collapse_card", "test", 0usize),
                    );
                    ctx.data_mut(|d| d.insert_temp(id, open));
                    let mut renderer = Renderer::new(rctx, false);
                    renderer.lines(ui, &doc, egui::Align::Min, None);
                    let texts: Vec<_> = renderer
                        .atoms
                        .iter()
                        .filter_map(|a| match a {
                            SelectableAtom::RichText { text, .. } => Some(text.as_str()),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(texts, ["visible"]);
                });
            });
        }
    });
}

#[test]
fn action_prefix_shares_a_run_and_does_not_change_cached_text() {
    with_renderer(|ctx, rctx| {
        let doc = PreparedText::new(&BBCodeParser::chat().parse("waves [b]hello[/b]"));
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for action in [true, false] {
                    let mut renderer = Renderer::new(rctx, action);
                    renderer.lines(
                        ui,
                        &doc,
                        egui::Align::Min,
                        action.then_some(("Sam ", Color32::RED)),
                    );
                    let [SelectableAtom::RichText { text, spans, .. }] = renderer.atoms.as_slice()
                    else {
                        panic!("expected a single text run")
                    };
                    assert_eq!(
                        text,
                        if action {
                            "Sam waves hello"
                        } else {
                            "waves hello"
                        }
                    );
                    assert!(spans.iter().all(|(_, _, style)| style.italic == action));
                    assert_eq!(spans[0].2.bold, action);
                    assert!(spans.last().unwrap().2.bold);
                }
            });
        });
    });
}

#[test]
fn short_revealed_spoiler_stays_inline_with_surrounding_text() {
    with_renderer(|ctx, rctx| {
        let doc = PreparedText::new(&BBCodeParser::chat().parse("a[spoiler]b[/spoiler]c"));
        rctx.revealed_spoilers.insert("test:sp:0".into());
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(300.);
                let mut renderer = Renderer::new(rctx, false);
                renderer.lines(ui, &doc, egui::Align::Min, None);
                let rects: Vec<_> = renderer
                    .atoms
                    .iter()
                    .filter_map(|atom| match atom {
                        SelectableAtom::RichText { rect, .. } => Some(*rect),
                        _ => None,
                    })
                    .collect();
                assert_eq!(rects.len(), 3);
                for pair in rects.windows(2) {
                    assert!(
                        pair[0].right() <= pair[1].left() && pair[0].bottom() > pair[1].top(),
                        "{rects:?}"
                    );
                }
            });
        });
    });
}
