use super::*;
use crate::bbcode_select::{active_selection_bbcode, serialize_all_atoms};

const MIDDLE_ICON: &str = "Here is a sentence that should wrap before [eicon]wave[/eicon] hello there! This sentence continues on the next line.";

fn input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        events,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(296., 600.),
        )),
        ..Default::default()
    }
}

/// Capture the same on-screen rows used for painting, hit testing and selection.
fn layout(source: &str) -> (egui::Rect, Vec<egui::Rect>) {
    let mut icon = egui::Rect::NOTHING;
    let mut rows = Vec::new();
    with_renderer(|ctx, rctx| {
        let doc = PreparedText::new(&BBCodeParser::chat().parse(source));
        let _ = ctx.run(input(vec![]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut renderer = Renderer::new(rctx, false);
                renderer.lines(ui, &doc, egui::Align::Min, None);
                assert_eq!(serialize_all_atoms(&renderer.atoms), source);
                rows.clear();
                for atom in &renderer.atoms {
                    match atom {
                        SelectableAtom::Atomic { rect, .. } => icon = *rect,
                        SelectableAtom::RichText {
                            galley_pos,
                            galley: Some(galley),
                            ..
                        } => {
                            for row in &galley.rows {
                                if !row.glyphs.is_empty() {
                                    rows.push(row.rect.translate(galley_pos.to_vec2()));
                                }
                            }
                        }
                        _ => panic!("unexpected atom"),
                    }
                }
            });
        });
    });
    assert_eq!(icon.size(), Vec2::splat(INLINE_ICON_SIZE));
    (icon, rows)
}

#[test]
fn leading_icon_shares_only_the_first_wrapped_row() {
    for source in [
        "[eicon]wave[/eicon] Good afternoon, chat! Maintenance starts soon.",
        "[eicon]wave[/eicon] Good [b]afternoon, chat![/b] The server is going down for maintenance in thirty minutes. We expect to be back in about an hour.",
    ] {
        let (icon, rows) = layout(source);
        assert!(rows.len() >= 2);
        assert!((rows[0].left() - icon.right()).abs() < 1., "{icon:?} {rows:?}");
        assert!((rows[0].center().y - icon.center().y).abs() < 1.);
        assert!(rows[1].top() >= icon.bottom(), "{icon:?} {rows:?}");
        assert!((rows[1].left() - icon.left()).abs() < 1.);
        assert!(rows[1..].iter().all(|row| row.height() < INLINE_ICON_SIZE));
    }
}

#[test]
fn icon_after_a_wrap_centers_text_on_both_sides() {
    let (icon, rows) = layout(MIDDLE_ICON);
    assert!(rows.len() >= 4, "{icon:?} {rows:?}");
    assert!(rows[0].height() < INLINE_ICON_SIZE);
    assert!(rows[0].bottom() <= icon.top());
    assert!(
        (rows[1].right() - icon.left()).abs() < 1.,
        "{icon:?} {rows:?}"
    );
    assert!((rows[2].left() - icon.right()).abs() < 1.);
    for row in &rows[1..=2] {
        assert!((row.center().y - icon.center().y).abs() < 1.);
    }
    assert!(rows[3].top() >= icon.bottom());
}

#[test]
fn wrapped_text_does_not_intercept_icon_selection() {
    let (icon, _) = layout(MIDDLE_ICON);
    with_renderer(|ctx, rctx| {
        let doc = PreparedText::new(&BBCodeParser::chat().parse(MIDDLE_ICON));
        let mut frame = |events| {
            let _ = ctx.run(input(events), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    doc.render(ui, rctx);
                });
            });
        };
        frame(vec![]);
        let start = icon.left_center() + Vec2::X * 4.;
        frame(vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ]);
        frame(vec![egui::Event::PointerMoved(
            icon.right_center() - Vec2::X * 4.,
        )]);
        assert_eq!(
            active_selection_bbcode(ctx, "test").as_deref(),
            Some("[eicon]wave[/eicon]")
        );
    });
}
