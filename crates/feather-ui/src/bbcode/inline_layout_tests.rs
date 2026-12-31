use super::*;
use crate::bbcode_select::serialize_all_atoms;

#[test]
fn test_bold_followed_by_text_flattens_into_single_contiguous_run() {
    let nodes = vec![
        BBCodeNode::Bold(vec![BBCodeNode::Text("Header:".into())]),
        BBCodeNode::Text(" This long description must stay on the same line.".into()),
    ];
    let mut items = Vec::new();
    flatten_inline_items(&nodes, TextStyleState::default(), &mut items);

    assert_eq!(items.len(), 2);
    match (&items[0], &items[1]) {
        (
            InlineItem::TextSpan {
                text: t0,
                style: s0,
            },
            InlineItem::TextSpan {
                text: t1,
                style: s1,
            },
        ) => {
            assert_eq!(*t0, "Header:");
            assert!(s0.tags.bold);
            assert_eq!(*t1, " This long description must stay on the same line.");
            assert!(!s1.tags.bold);
        }
        _ => panic!("Expected two contiguous TextSpan items with no Newline"),
    }
}

#[test]
fn test_rich_text_atom_reconstructs_exact_bbcode() {
    let mut bold_tags = StyleTags::default();
    bold_tags.bold = true;
    let plain_tags = StyleTags::default();
    let atom = SelectableAtom::RichText {
        rect: egui::Rect::NOTHING,
        galley_pos: egui::Pos2::ZERO,
        galley: None,
        text: "Hello world".to_string(),
        spans: vec![(0, 5, bold_tags), (5, 11, plain_tags)],
    };
    assert_eq!(serialize_all_atoms(&[atom]), "[b]Hello[/b] world");
}

#[test]
fn test_italic_text_italic_wraps_continuously_without_breaking_middle_quote() {
    let input = r#"[i]should get up and leave, but the ridiculous size of that thing annoyed him so much, all while he can't help but think...[/i] "Maybe I can give it a chance" [i]Just the thought going into his head already annoyed him, made it hard to think, that thick[/i]"#;
    let nodes = fchat_bbcode::BBCodeParser::chat().parse(input);
    let mut items = Vec::new();
    flatten_inline_items(&nodes, TextStyleState::default(), &mut items);
    assert_eq!(items.len(), 3, "should be 3 contiguous TextSpans");

    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut job = LayoutJob::default();
            job.wrap.max_width = 500.0;
            for item in &items {
                if let InlineItem::TextSpan { text, style } = item {
                    job.append(text, 0.0, text_format_for_style(*style, &palette, 14.0));
                }
            }
            let galley = ui.fonts(|f| f.layout_job(job));
            let row_texts: Vec<String> = galley.rows.iter().map(|r| r.text().to_string()).collect();
            assert!(
                !row_texts
                    .iter()
                    .any(|r| r.trim() == r#""Maybe I can give it a chance""#),
                "Middle quote should NOT be isolated on its own line! Rows: {row_texts:?}"
            );
        });
    });
}

#[test]
fn test_wrapped_subtext_keeps_full_line_height_and_bottom_alignment() {
    let input = "Normal [sub]this is a long subscript phrase that wraps onto a second line[/sub]";
    let nodes = fchat_bbcode::BBCodeParser::chat().parse(input);
    let mut items = Vec::new();
    flatten_inline_items(&nodes, TextStyleState::default(), &mut items);

    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let base_row_h = ui.fonts(|f| f.row_height(&FontId::proportional(14.0)));
            let mut job = LayoutJob::default();
            job.wrap.max_width = 160.0;
            let mut is_sub = Vec::new();
            let mut is_sup = Vec::new();
            for item in &items {
                if let InlineItem::TextSpan { text, style } = item {
                    is_sub.push(style.tags.sub);
                    is_sup.push(style.tags.sup);
                    job.append(text, 0.0, text_format_for_style(*style, &palette, 14.0));
                }
            }
            let mut galley = ui.fonts(|f| f.layout_job(job));
            assert!(galley.rows.len() >= 2, "expected wrapped subscript rows");
            wrapping::normalize_rows(&mut galley, base_row_h, &is_sub, &is_sup, 0.);
            for row in &galley.rows {
                assert!(
                    row.rect.height() >= base_row_h - 0.5,
                    "wrapped subscript row height {} < base_row_h {}",
                    row.rect.height(),
                    base_row_h
                );
            }
            // On wrapped row 1 (pure subscript), glyphs should sit at the bottom of the row,
            // not flush against row.rect.min.y.
            let row1 = &galley.rows[1];
            let first_glyph_top = row1.visuals.mesh_bounds.min.y;
            assert!(
                first_glyph_top > row1.rect.min.y + 3.0,
                "wrapped subscript should sit near bottom of full-height row (top={first_glyph_top}, row_min={})",
                row1.rect.min.y
            );
        });
    });
}

#[test]
fn shaky_moves_only_marked_letters_and_preserves_selection() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    for (markup, italic) in [
        ("[i=shaky]B C[/i]", false),
        ("[i][i=shaky]B C[/i][/i]", true),
        ("[i=shaky][i]B C[/i][/i]", true),
    ] {
        let nodes = BBCodeParser::chat().parse(&format!("A{markup}D"));
        let mut items = Vec::new();
        flatten_inline_items(&nodes, TextStyleState::default(), &mut items);
        let run: Vec<_> = items
            .iter()
            .map(|item| match item {
                InlineItem::TextSpan { text, style } => (*text, *style),
                _ => panic!("expected inline text"),
            })
            .collect();
        assert_eq!(run[1].1.tags.italic, italic);
        let frame = |time| {
            let mut atoms = Vec::new();
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_styled_text_run(ui, &run, &palette, 16., false, &mut atoms);
                });
            });
            let expected = if italic {
                "[i][i=shaky]B C[/i][/i]"
            } else {
                markup
            };
            assert_eq!(serialize_all_atoms(&atoms), format!("A{expected}D"));
            let SelectableAtom::RichText {
                galley: Some(g), ..
            } = atoms.remove(0)
            else {
                panic!()
            };
            g
        };
        let a = frame(1.);
        let b = frame(1.1);
        assert_eq!(a.rect, b.rect);
        let vertices = |g: &egui::Galley| {
            g.rows[0]
                .visuals
                .mesh
                .vertices
                .iter()
                .step_by(4)
                .map(|v| v.pos)
                .collect::<Vec<_>>()
        };
        let (x, y) = (vertices(&a), vertices(&b));
        assert_eq!(x.len(), 4);
        assert_eq!(x[0], y[0]);
        assert_ne!(x[1].y, y[1].y);
        assert_ne!(x[2].y, y[2].y);
        assert_eq!(x[3], y[3]);
    }
}

#[test]
fn test_sub_and_sup_use_updated_script_scale() {
    let nodes = BBCodeParser::chat().parse("Normal [sub]sub[/sub] [sup]sup[/sup]");
    let mut items = Vec::new();
    flatten_inline_items(&nodes, TextStyleState::default(), &mut items);

    let sub_span = items.iter().find_map(|item| match item {
        InlineItem::TextSpan { text: "sub", style } => Some(*style),
        _ => None,
    });
    let sup_span = items.iter().find_map(|item| match item {
        InlineItem::TextSpan { text: "sup", style } => Some(*style),
        _ => None,
    });

    let sub = sub_span.expect("expected sub span");
    let sup = sup_span.expect("expected sup span");
    assert!(sub.tags.sub && !sub.tags.sup);
    assert!(sup.tags.sup && !sup.tags.sub);
    assert!((sub.scale - 0.713).abs() < 1e-6);
    assert!((sup.scale - 0.713).abs() < 1e-6);
}
