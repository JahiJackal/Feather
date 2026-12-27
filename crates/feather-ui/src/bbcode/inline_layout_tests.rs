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
            normalize_script_rows(&mut galley, base_row_h, &is_sub, &is_sup);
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
