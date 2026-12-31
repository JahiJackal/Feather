#[path = "icon_wrap_tests.rs"]
mod icon_wrap_tests;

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
        allow_visualiser_embeds: false,
        inlines: None,
        underline_users: false,
        pinned_eicons: &[],
        eicon_categories: &[],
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
                assert!(icons.iter().all(|rect| rect.size() == Vec2::splat(50.0)));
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
                    let [SelectableAtom::RichText {
                        text,
                        spans,
                        galley: Some(galley),
                        ..
                    }] = renderer.atoms.as_slice()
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
                    for (section, (_, _, tags)) in galley.job.sections.iter().zip(spans) {
                        assert!(!section.format.italics, "avoid shearing rasterized glyphs");
                        assert_eq!(
                            section.format.font_id.family,
                            crate::fonts::text_family(tags.bold, action)
                        );
                    }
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

#[test]
fn visualiser_respects_chat_media_policy_and_narrow_columns() {
    use crate::visualiser::{share::encode_visualiser_bbcode, VisualizeState};
    let bb = encode_visualiser_bbcode(&VisualizeState::default(), &Default::default());
    let nodes = BBCodeParser::chat().parse(&bb);
    with_renderer(|ctx, rctx| {
        for (width, allowed, preview) in [
            (460., false, false),
            (460., true, true),
            (230., true, false),
        ] {
            rctx.allow_visualiser_embeds = allowed;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width, 600.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let bounds = ui.available_rect_before_wrap();
                    let response = ui
                        .vertical(|ui| {
                            render_bbcode(ui, &nodes, rctx);
                        })
                        .response;
                    assert_eq!(
                        response.rect.height() > 150.,
                        preview,
                        "{:?}",
                        ui.min_rect()
                    );
                    assert!(response.rect.right() <= bounds.right() + 1.);
                });
            });
        }
    });
}

#[test]
fn visualiser_capture_ignores_other_requests_and_recovers_after_timeout_or_resize() {
    use crate::visualiser::{capture::ShareCapturePhase, comparison::Comparison, VisualizeState};
    let general = fchat_storage::GeneralSettings::default();
    with_renderer(|ctx, rctx| {
        let mut vis = VisualizeState::default();
        let mut frame = |vis: &mut VisualizeState, time: f64, width: f32| {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::Screenshot {
                viewport_id: egui::ViewportId::ROOT,
                user_data: egui::UserData::new(()),
                image: std::sync::Arc::new(egui::ColorImage::new([0, 0], egui::Color32::BLACK)),
            });
            let _ = ctx.run(input, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, 480.));
                vis.capture_frame(&painter, rect, time, &general, |state| {
                    Comparison::for_inline(state).prepare(ctx, rctx.images, Some(state), None)
                });
            });
        };
        vis.share_capture = ShareCapturePhase::DelayFirst;
        frame(&mut vis, 0., 640.);
        frame(&mut vis, 1., 640.);
        assert!(vis.is_capturing());
        frame(&mut vis, 5., 640.);
        assert!(!vis.is_capturing());
        assert!(vis.share_status.as_ref().unwrap().0.contains("timed out"));
        vis.share_capture = ShareCapturePhase::DelayFirst;
        frame(&mut vis, 6., 640.);
        frame(&mut vis, 7., 630.);
        assert!(!vis.is_capturing());
        assert!(vis.share_status.as_ref().unwrap().0.contains("changed"));
    });
}

#[test]
fn visualiser_model_is_drawn_in_every_stage_layout() {
    use crate::visualiser::{
        comparison::Comparison, stage::StageLayoutMode, TargetShape, VisualizeState,
    };
    with_renderer(|ctx, rctx| {
        let general = fchat_storage::GeneralSettings::default();
        use crate::visualiser::model::{tones, Model};
        let model = Model::new(ctx, 20., Some(5.), false, tones(&general));
        let linked = ctx.load_texture(
            "linked figure",
            egui::ColorImage::new([2, 4], egui::Color32::WHITE),
            egui::TextureOptions::LINEAR,
        );
        let mut vis = VisualizeState::default();
        vis.open_for(
            "20 cm".into(),
            20.,
            Some(5.),
            None,
            Some(TargetShape::Phallic),
            None,
        );
        vis.clear_references();
        vis.ui_options.show_cards = false;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(720., 540.));
        for &layout in StageLayoutMode::ALL {
            vis.penis_layout = layout;
            for (has_image, use_image) in [(false, false), (true, true), (true, false)] {
                vis.remote_image_url = has_image.then(|| "https://example.org/front".into());
                vis.use_remote_image = use_image;
                vis.remote_image_state = if has_image {
                    crate::visualiser::RemoteImageState::Ready {
                        vector: None,
                        texture: linked.clone(),
                        aspect: 0.5,
                    }
                } else {
                    crate::visualiser::RemoteImageState::None
                };
                let out = ctx.run(Default::default(), |ctx| {
                    let stage = Comparison::for_dialog(&vis, &general).prepare(
                        ctx,
                        rctx.images,
                        Some(&vis),
                        None,
                    );
                    let hits = stage.paint(
                        &ctx.layer_painter(egui::LayerId::background()),
                        rect,
                        None,
                        None,
                    );
                    assert_eq!(hits.len(), 1);
                });
                let projected = out.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == model.texture().id() => {
                        Some(mesh.calc_bounds())
                    }
                    _ => None,
                });
                assert_eq!(projected.is_some(), !use_image);
                assert_eq!(out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Mesh(mesh) if mesh.texture_id==linked.id())),use_image);
                if let Some(bounds) = projected {
                    let ratio = if layout == StageLayoutMode::Vertical {
                        bounds.width() / bounds.height()
                    } else {
                        bounds.height() / bounds.width()
                    };
                    assert!((ratio - 0.25 * 0.08251998 / 0.063966106).abs() < 0.001);
                }
            }
        }
    });
}

#[test]
fn shared_models_draw_in_live_bbcode_previews() {
    use crate::visualiser::{share::encode_visualiser_bbcode, TargetShape, VisualizeState};
    with_renderer(|ctx, rctx| {
        rctx.allow_visualiser_embeds = true;
        for (shape, expected_size) in [
            (TargetShape::Foot, [192, 384]),
            (TargetShape::Phallic, [144, 384]),
        ] {
            let mut vis = VisualizeState::default();
            vis.open_for("Model".into(), 20., None, None, Some(shape), None);
            vis.selected_refs.clear();
            let bb = encode_visualiser_bbcode(&vis, &Default::default());
            let nodes = BBCodeParser::chat().parse(&bb);
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_bbcode(ui, &nodes, rctx);
                });
            });
            let texture = out
                .textures_delta
                .set
                .iter()
                .find(|(_, delta)| delta.image.size() == expected_size)
                .expect("uploaded a chat-sized 3D projection")
                .0;
            assert!(out.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == texture)
            }));
        }
    });
}
