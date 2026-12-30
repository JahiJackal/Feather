use super::super::{editing::Buffer, Action, Input, Toolbar};
use super::*;
use egui::text::CCursor;
use egui::{Event, TextBuffer, TextEdit};
use fchat_storage::ThemeKind;

fn render(source: &str, mode: Mode, caret: Option<usize>) -> (Arc<egui::Galley>, Vec<Tile>) {
    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let mut result = None;
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut tiles = Vec::new();
            let job = crate::spellcheck::build_spellcheck_layout_job(
                ui,
                source,
                500.,
                &palette,
                false,
                &[],
                None,
            );
            let galley = layout(
                ui,
                job,
                &BBCodeParser::chat().with_disallowed(["s".into()]),
                mode,
                &palette,
                caret,
                &mut tiles,
            );
            assert_eq!(galley.text().chars().count(), source.chars().count());
            result = Some((galley, tiles));
        });
    });
    result.unwrap()
}

#[test]
fn layers_preserve_source_indices_and_real_font_styles() {
    let text = "[B]猫[i]é[/i][/b=hidden]";
    let (bare, _) = render(text, Mode::Bare, None);
    assert_eq!(bare.text(), text);
    assert_eq!(bare.job.sections.len(), 1);
    for mode in [Mode::Midway, Mode::Wysiwyg] {
        let (galley, _) = render(text, mode, None);
        let format = |s: &str| {
            &galley
                .job
                .sections
                .iter()
                .find(|section| &galley.text()[section.byte_range.clone()] == s)
                .unwrap()
                .format
        };
        assert_eq!(
            format("猫").font_id.family,
            crate::fonts::bold_font_family()
        );
        assert_eq!(
            format("é").font_id.family,
            crate::fonts::text_family(true, true)
        );
        if mode == Mode::Midway {
            assert_eq!(galley.text(), text);
        } else {
            assert_eq!(galley.text().replace('\u{200b}', ""), "猫é");
            let x = |i| galley.pos_from_ccursor(CCursor::new(i)).left();
            assert_eq!(x(0), x(3));
            assert_eq!(x(4), x(7));
            assert_eq!(x(8), x(text.chars().count()));
        }
    }
}

#[test]
fn literal_and_unfinished_tags_remain_editable() {
    let text = "[noparse][b]x[/b][/noparse][s]s[/s][b]open";
    let (g, _) = render(text, Mode::Wysiwyg, None);
    assert_eq!(g.text().replace('\u{200b}', ""), "[b]x[/b][s]s[/s][b]open");
}

#[test]
fn icon_names_are_editable_until_the_caret_leaves() {
    let text = "🌙[eicon]fox[/eicon]";
    let (g, tiles) = render(text, Mode::Wysiwyg, Some(9));
    assert_eq!(g.text().replace('\u{200b}', ""), "🌙fox");
    assert!(tiles.is_empty());
    let (g, tiles) = render(text, Mode::Wysiwyg, None);
    assert_eq!(tiles[0].index, 1);
    let width = g.size().x - g.pos_from_ccursor(CCursor::new(1)).left();
    assert!((width - INLINE_ICON_SIZE).abs() < 2., "width {width}");
    assert_eq!(g.size().y, INLINE_ICON_SIZE);
}

#[test]
fn delete_skips_delimiters_and_removes_whole_tiles() {
    let parser = BBCodeParser::chat();
    for (text, start, end, expected) in [
        ("[b]猫é[/b]", 8, 9, "[b]猫[/b]"),
        ("[b]猫é[/b]x", 4, 10, "[b]猫[/b]"),
        ("猫[eicon]fox[/eicon]", 18, 19, "猫"),
        ("猫[b][/b]", 3, 4, "猫"),
    ] {
        let mut draft = text.to_owned();
        let mut buf = Buffer {
            draft: &mut draft,
            parser: &parser,
            rich: true,
            caret: Some(end),
        };
        buf.delete_char_range(start..end);
        assert_eq!(draft, expected);
    }
}

#[test]
fn typing_and_switching_modes_keeps_one_raw_draft() {
    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut images = crate::media::ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        std::env::temp_dir(),
    );
    let mut general = crate::settings::preferences::Preferences::new(Default::default());
    let mut draft = String::new();
    let id = Id::new("draft");
    let mut toolbar = Toolbar::default();
    let mut frame = |mode: Mode, bold: bool, typed: &str| {
        let events = if typed.is_empty() {
            vec![]
        } else {
            vec![Event::Text(typed.to_owned())]
        };
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                ctx.data_mut(|d| d.insert_temp(mode_id(), mode));
                ctx.memory_mut(|m| m.request_focus(id));
                if bold {
                    toolbar.apply(ctx, id, &mut draft, Action::Wrap("[b]", "[/b]"));
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    Input::Status.show_with_paste(
                        ui,
                        id,
                        &mut draft,
                        &mut general,
                        &palette,
                        &mut images,
                    );
                });
            },
        );
        assert!(TextEdit::load_state(&ctx, id).is_some());
        draft.clone()
    };
    assert_eq!(frame(Mode::Wysiwyg, true, "猫"), "[b]猫[/b]");
    assert_eq!(frame(Mode::Midway, false, ""), "[b]猫[/b]");
    assert_eq!(frame(Mode::Bare, false, ""), "[b]猫[/b]");
    assert_eq!(frame(Mode::Wysiwyg, true, "!"), "[b]猫[/b]!");
}

#[test]
fn link_paste_has_a_visible_label_and_rendered_domain() {
    let ctx = Context::default();
    let id = Id::new("url");
    let mut draft = String::new();
    let input = egui::RawInput {
        events: vec![Event::Paste("https://example.org/path".into())],
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        ctx.data_mut(|d| d.insert_temp(mode_id(), Mode::Wysiwyg));
        ctx.memory_mut(|m| m.request_focus(id));
        assert!(super::super::intercept_bbcode_url_paste(
            ctx, id, &mut draft
        ));
    });
    assert_eq!(draft, "[url]https://example.org/path[/url]");
    let (g, tiles) = render(&draft, Mode::Wysiwyg, None);
    assert!(g.text().contains("https://example.org/path"));
    assert!(matches!(&tiles[0].item,Item::Label(g) if g.text()==" [example.org]"));
}

#[test]
fn selection_across_styles_keeps_pairs_balanced() {
    let ctx = Context::default();
    let id = Id::new("wrap");
    let text = "[b]abc[/b]de";
    let replacement = super::super::selection::format_range(&ctx, id, text, 4..11, "[i]", "[/i]");
    assert_eq!(replacement, "[i]bc[/i][/b][i]d[/i]");
}

fn select(ctx: &Context, id: Id, from: usize, to: usize) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            CCursor::new(from),
            CCursor::new(to),
        )));
    state.store(ctx, id);
}

#[test]
fn toolbar_follows_caret_and_common_selection_styles() {
    use super::super::formatting::active;
    let ctx = Context::default();
    let id = Id::new("toolbar");
    let text = "[b]猫[i][color=red]xy[/color][/i][/b]z";
    let xy = text[..text.find("xy").unwrap()].chars().count();
    select(&ctx, id, xy, xy);
    for mode in [Mode::Bare, Mode::Midway] {
        ctx.data_mut(|d| d.insert_temp(mode_id(), mode));
        assert_eq!(active(&ctx, id, text), Default::default());
    }
    ctx.data_mut(|d| d.insert_temp(mode_id(), Mode::Wysiwyg));
    let style = active(&ctx, id, text);
    assert!(style.bold && style.italic);
    assert_eq!(style.color, Some(BBCodeColor::Red));
    select(&ctx, id, 3, xy + 2);
    let style = active(&ctx, id, text);
    assert!(style.bold && !style.italic && style.color.is_none());
    select(&ctx, id, 0, text.chars().count());
    assert!(!active(&ctx, id, text).bold);
    select(&ctx, id, 9, 9);
    assert!(!active(&ctx, id, "[i=shaky]x[/i]").italic);
}

#[test]
fn selected_text_keeps_selection_through_formatting_and_recoloring() {
    use super::super::formatting::active;
    let ctx = Context::default();
    let id = Id::new("format");
    ctx.data_mut(|d| d.insert_temp(mode_id(), Mode::Wysiwyg));
    let mut toolbar = Toolbar::default();
    let mut draft = String::from("a猫éz");
    select(&ctx, id, 1, 3);
    let bold = Action::Wrap("[b]", "[/b]");
    let italic = Action::Wrap("[i]", "[/i]");
    for action in [
        bold,
        italic,
        Action::Color(BBCodeColor::Blue),
        Action::Color(BBCodeColor::Red),
    ] {
        toolbar.apply(&ctx, id, &mut draft, action);
        let range = super::super::selection::selection(&ctx, id, &draft);
        assert_eq!(draft.char_range(range), "猫é");
    }
    assert_eq!(draft, "a[b][i][color=red]猫é[/color][/i][/b]z");
    toolbar.apply(&ctx, id, &mut draft, bold);
    let style = active(&ctx, id, &draft);
    assert!(!style.bold && style.italic);
    assert_eq!(style.color, Some(BBCodeColor::Red));
    toolbar.apply(&ctx, id, &mut draft, Action::DefaultColor);
    assert_eq!(draft, "a[i]猫é[/i]z");
    toolbar.apply(&ctx, id, &mut draft, italic);
    assert_eq!(draft, "a猫éz");
}

#[test]
fn toggling_in_a_run_changes_the_insertion_style_only() {
    use super::super::formatting::active;
    let ctx = Context::default();
    let id = Id::new("typing");
    ctx.data_mut(|d| d.insert_temp(mode_id(), Mode::Wysiwyg));
    let mut toolbar = Toolbar::default();
    let mut draft = String::from("[b]ab[/b]");
    select(&ctx, id, 4, 4);
    toolbar.apply(&ctx, id, &mut draft, Action::Wrap("[b]", "[/b]"));
    assert!(!active(&ctx, id, &draft).bold);
    toolbar.apply(&ctx, id, &mut draft, Action::Wrap("[i]", "[/i]"));
    assert!(active(&ctx, id, &draft).italic);
    let caret = super::super::selection::selection(&ctx, id, &draft).start;
    draft.insert_text("猫", caret);
    assert_eq!(draft, "[b]a[/b][i]猫[/i][b]b[/b]");
}

#[test]
fn toolbar_paints_active_buttons_and_current_color_only_inside_the_run() {
    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let id = Id::new("toolbar-paint");
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let draft = "[b][i][color=red]x[/color][/i][/b]!";
    let (r, g, b) = BBCodeColor::Red.rgb(palette.dark);
    for (index, expected) in [(draft.find('x').unwrap(), 3), (draft.len(), 0)] {
        select(&ctx, id, index, index);
        let output = ctx.run(Default::default(), |ctx| {
            ctx.data_mut(|d| d.insert_temp(mode_id(), Mode::Wysiwyg));
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    Toolbar::chat().buttons(ui, id, draft, &palette);
                });
            });
        });
        let active=output.shapes.iter().filter(|s|matches!(&s.shape,egui::Shape::Rect(rect) if rect.fill==palette.accent && rect.rect.width()==26.)).count();
        assert_eq!(active, expected);
        let swatch=output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Circle(c) if c.fill==Color32::from_rgb(r,g,b) && c.radius==4.5));
        assert_eq!(swatch, expected > 0);
    }
}

#[test]
fn view_menu_opens_below_and_left_of_eye_with_room_for_sidebar() {
    for (width, font_size) in [(340., 16.), (760., 24.)] {
        let ctx = Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
        ctx.style_mut(|style| {
            style.text_styles.insert(
                egui::TextStyle::Button,
                egui::FontId::proportional(font_size),
            );
            style.interaction.tooltip_delay = 0.;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let id = Id::new("view-menu");
        let mut draft = String::from("[b]hello[/b]");
        let mut toolbar = Toolbar::default();
        let mut frame = |events| {
            let mut button = egui::Pos2::ZERO;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width + 200., 300.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::SidePanel::right("sidebar")
                        .exact_width(200.)
                        .show(ctx, |_| {});
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.add_space(if width < 500. { 166. } else { 120. });
                        button =
                            ui.available_rect_before_wrap().right_top() + egui::vec2(-13., 13.);
                        toolbar.modal(ui, id, &mut draft, &palette);
                    });
                },
            );
            (button, output.shapes)
        };
        let click = |pos, pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        let (button, _) = frame(vec![]);
        frame(click(button, true));
        frame(click(button, false));
        assert!(ctx.memory(|m| m.is_popup_open(id.with("bbcode_view"))));
        let (_, shapes) = frame(vec![]);
        let menu = ctx.memory(|m| m.area_rect(id.with("bbcode_view"))).unwrap();
        assert!(
            menu.top() >= button.y + 12.,
            "eye {button:?}, menu {menu:?}"
        );
        assert!(
            (menu.right() - (button.x + 13.)).abs() <= 1.,
            "eye {button:?}, menu {menu:?}"
        );
        assert!(menu.width() >= 152.);
        let option = |label: &str| {
            shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        assert_eq!(t.galley.rows.len(), 1, "{label} wrapped");
                        assert!(
                            t.pos.x + t.galley.size().x <= menu.right(),
                            "{label} overflowed"
                        );
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} option"))
        };
        // Let egui’s brief post-click tooltip suppression expire before moving.
        for _ in 0..8 {
            frame(vec![]);
        }
        for (label, help) in [
            ("Pure BBCode", "Show tags and text"),
            ("Live BBCode", "Keep tags visible"),
            ("Rich Text", "Hide the tags"),
        ] {
            frame(vec![Event::PointerMoved(option(label))]);
            frame(vec![]);
            let (_, hover) = frame(vec![]);
            assert!(
                hover.iter().any(
                    |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text().starts_with(help))
                ),
                "Missing {label} tooltip"
            );
        }
        let target = option("Live BBCode");
        frame(vec![Event::PointerMoved(target)]);
        frame(click(target, true));
        frame(click(target, false));
        assert!(mode(&ctx) == Mode::Midway);
        assert_eq!(draft, "[b]hello[/b]");
    }
}
