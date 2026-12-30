//! Post-layout row alignment/indentation and visual block decorations (rules, quote/collapse bars,
//! image/channel/collapse tiles) shared by Live BBCode and Rich Text input views.

use crate::bbcode::render::INLINE_ICON_SIZE;
use crate::theme::ThemePalette;
use egui::text::CCursor;
use egui::{Align, Color32, Galley, Id, Ui};
use std::sync::Arc;

pub(crate) fn selector(ui: &mut Ui, id: Id, palette: &ThemePalette) {
    let current = super::view::mode(ui.ctx());
    let mut chosen = current;
    let choices = [
        (
            super::view::Mode::Bare,
            "Pure BBCode",
            "Show tags and text exactly as you type them.",
        ),
        (
            super::view::Mode::Midway,
            "Live BBCode",
            "Keep tags visible and format the text as you type.",
        ),
        (
            super::view::Mode::Wysiwyg,
            "Rich Text",
            "Hide the tags and edit the formatted text directly.",
        ),
    ];
    let popup = id.with("bbcode_view");
    let label = choices.iter().find(|c| c.0 == current).unwrap().1;
    let button = crate::icons::toolbar_icon_button(
        ui,
        crate::icons::IconKind::Eye,
        &format!("BBCode input view ({label})"),
        ui.memory(|m| m.is_popup_open(popup)),
        palette.text_muted,
        palette.button_hover_bg(),
        palette.accent,
        palette.text_primary,
    );
    if button.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    if !ui.memory(|m| m.is_popup_open(popup)) {
        return;
    }
    let choices = choices.map(|(value, label, help)| {
        let text = egui::WidgetText::from(label).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        );
        (value, text, help)
    });
    let widest = choices
        .iter()
        .map(|(_, text, _)| text.size().x)
        .fold(0., f32::max);
    let padding =
        2. * ui.spacing().button_padding.x + egui::Frame::popup(ui.style()).total_margin().sum().x;
    // egui aligns the popup to the anchor's left edge and width. Extend
    // only the anchor leftward, preserving the eye's actual click target.
    let mut anchor = button.rect;
    anchor.min.x = anchor.right() - (widest + padding).ceil().max(152.);
    egui::popup_below_widget(
        ui,
        popup,
        &button.with_new_rect(anchor),
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            for (value, label, help) in choices {
                if ui
                    .selectable_value(&mut chosen, value, label)
                    .on_hover_ui(|ui| {
                        ui.style_mut().interaction.selectable_labels = false;
                        ui.label(help);
                        let example = egui::text::LayoutJob::simple(
                            "[b]bold[/b]".into(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            palette.text_primary,
                            f32::INFINITY,
                        );
                        ui.label(super::view::layout(
                            ui,
                            example,
                            &fchat_bbcode::BBCodeParser::chat(),
                            value,
                            palette,
                            None,
                            &mut Vec::new(),
                        ));
                    })
                    .clicked()
                {
                    super::view::set_mode(ui.ctx(), chosen);
                    ui.memory_mut(|m| m.request_focus(id));
                }
            }
        },
    );
}

#[derive(Clone, Copy, Default)]
pub(super) struct BlockMeta {
    pub halign: Align,
    pub indent_px: f32,
}

#[derive(Clone, Copy)]
pub(super) enum BlockBarKind {
    Quote,
    Collapse,
}

pub(super) struct Tile {
    pub index: usize,
    pub item: Item,
}

pub(super) enum Item {
    Image {
        avatar: bool,
        name: String,
    },
    Label(Arc<Galley>),
    Rule {
        full_width: bool,
    },
    BlockBar {
        end_index: usize,
        indent_px: f32,
        kind: BlockBarKind,
    },
}

/// Shift laid-out galley rows horizontally to honor `[center]`, `[right]`, `[indent]`, `[quote]`,
/// and `[collapse]` while preserving exact caret, selection, and mouse hit-testing coordinates.
pub(super) fn apply_row_layout(galley: &mut Arc<Galley>, max_width: f32, blocks: &[BlockMeta]) {
    if !max_width.is_finite()
        || max_width <= 0.0
        || !blocks
            .iter()
            .any(|b| b.halign != Align::Min || b.indent_px > 0.0)
    {
        return;
    }

    let g = Arc::make_mut(galley);
    let mut shifted_any = false;
    let mut bounds_rect = egui::Rect::NOTHING;
    let mut mesh_bounds = egui::Rect::NOTHING;

    for row in &mut g.rows {
        let section_idx = row
            .glyphs
            .iter()
            .find(|glyph| glyph.chr != '\u{200b}')
            .or_else(|| row.glyphs.first())
            .map(|glyph| glyph.section_index as usize)
            .unwrap_or(row.section_index_at_start as usize);
        let meta = blocks.get(section_idx).copied().unwrap_or_default();

        let target_x = match meta.halign {
            Align::Center => ((max_width - row.rect.width()) * 0.5).max(meta.indent_px),
            Align::Max => (max_width - row.rect.width() - 2.0).max(meta.indent_px),
            Align::Min => meta.indent_px.min((max_width - row.rect.width()).max(0.0)),
        };
        let dx = target_x - row.rect.min.x;
        if dx.abs() > 0.25 {
            shifted_any = true;
            for glyph in &mut row.glyphs {
                glyph.pos.x += dx;
            }
            row.rect.min.x += dx;
            row.rect.max.x += dx;
            row.visuals.mesh.translate(egui::Vec2::new(dx, 0.0));
            if row.visuals.mesh_bounds.is_positive() {
                row.visuals.mesh_bounds = row
                    .visuals
                    .mesh_bounds
                    .translate(egui::Vec2::new(dx, 0.0));
            }
        }
        bounds_rect = bounds_rect.union(row.rect);
        if row.visuals.mesh_bounds.is_positive() {
            mesh_bounds = mesh_bounds.union(row.visuals.mesh_bounds);
        }
    }

    if shifted_any {
        if bounds_rect.is_positive() {
            // Keep the galley origin anchored at x <= 0 so TextEdit never shifts its left edge.
            bounds_rect.min.x = bounds_rect.min.x.min(0.0);
            bounds_rect.min.y = bounds_rect.min.y.min(0.0);
            g.rect = bounds_rect;
        }
        if mesh_bounds.is_positive() {
            g.mesh_bounds = mesh_bounds;
        }
    }
}

pub(super) fn paint_tiles(
    ui: &Ui,
    output: &egui::text_edit::TextEditOutput,
    tiles: &[Tile],
    images: &mut crate::media::ImageCache,
    animated: bool,
    palette: &ThemePalette,
) {
    let painter = ui.painter().with_clip_rect(output.text_clip_rect);
    for tile in tiles {
        let pos = output.galley.pos_from_ccursor(CCursor {
            index: tile.index,
            prefer_next_row: true,
        });
        match &tile.item {
            Item::BlockBar {
                end_index,
                indent_px,
                kind,
            } => {
                let end_pos = output.galley.pos_from_ccursor(CCursor::new(*end_index));
                let top = output.galley_pos.y + pos.top() + 1.0;
                let bottom = output.galley_pos.y + end_pos.bottom().max(pos.bottom()) - 1.0;
                let x = output.galley_pos.x + *indent_px + 4.0;
                let rect = egui::Rect::from_min_max(
                    egui::pos2(x, top),
                    egui::pos2(x + 2.5, bottom.max(top + 4.0)),
                );
                if ui.is_rect_visible(rect) {
                    let col = match kind {
                        BlockBarKind::Quote => palette.accent.gamma_multiply(0.75),
                        BlockBarKind::Collapse => palette.accent_hover.gamma_multiply(0.65),
                    };
                    painter.rect_filled(rect, 1.25, col);
                }
            }
            Item::Rule { full_width } => {
                let y = output.galley_pos.y + pos.center().y;
                let right = (output.text_clip_rect.right() - 4.0).max(output.galley_pos.x + 24.0);
                let (left, line_right) = if *full_width {
                    if pos.left() <= 6.0 {
                        (output.galley_pos.x + 2.0, right)
                    } else {
                        (
                            output.galley_pos.x + pos.left() + 2.0,
                            (output.galley_pos.x + pos.left() + 22.0).min(right),
                        )
                    }
                } else {
                    (output.galley_pos.x + pos.right() + 6.0, right)
                };
                if line_right > left + 4.0 {
                    let stroke_col = if *full_width {
                        palette.border
                    } else {
                        palette.border.gamma_multiply(0.8)
                    };
                    painter.line_segment(
                        [egui::pos2(left, y), egui::pos2(line_right, y)],
                        egui::Stroke::new(1.5_f32, stroke_col),
                    );
                }
            }
            Item::Label(label) => {
                painter.galley(
                    output.galley_pos
                        + egui::vec2(pos.left(), pos.center().y - label.size().y / 2.),
                    label.clone(),
                    palette.text_primary,
                );
            }
            Item::Image { avatar, name } => {
                let rect = egui::Rect::from_center_size(
                    output.galley_pos
                        + egui::vec2(pos.left() + INLINE_ICON_SIZE / 2., pos.center().y),
                    egui::Vec2::splat(INLINE_ICON_SIZE),
                );
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let texture = if *avatar {
                    images
                        .get_or_load_avatar(ui.ctx(), name)
                        .map(|(tex, _)| tex)
                } else {
                    images.get_or_load(ui.ctx(), &fchat_protocol::eicon_url(name, animated))
                };
                if let Some(tex) = texture {
                    painter.image(
                        tex.id(),
                        rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::WHITE,
                    );
                } else {
                    painter.rect_filled(rect, 2., palette.panel_bg);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{editing::Buffer, view, Action, Toolbar};
    use super::*;
    use egui::text::CCursorRange;
    use egui::{Context, TextEdit};
    use fchat_bbcode::BBCodeParser;
    use fchat_storage::ThemeKind;

    fn select(ctx: &Context, id: Id, from: usize, to: usize) {
        let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(from),
            CCursor::new(to),
        )));
        state.store(ctx, id);
    }

    #[test]
    fn standard_live_and_rich_text_format_profile_only_tags() {
        let ctx = Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
        let source = "[heading]Title[/heading]\n[center][big]Big[/big] [small]Small[/small][/center]\n[right]Right[/right]\n[indent]Indented[/indent]\n[quote]Quoted[/quote]\n[hr]\n[collapse=Bio]Body[/collapse]\n[img=42]Art[/img]";

        let run_mode = |mode: view::Mode, caret: Option<usize>| {
            let mut out = None;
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
                    let g = view::layout(
                        ui,
                        job,
                        &BBCodeParser::standard(),
                        mode,
                        &palette,
                        caret,
                        &mut tiles,
                    );
                    assert_eq!(g.text().chars().count(), source.chars().count());
                    out = Some((g, tiles));
                });
            });
            out.unwrap()
        };

        for mode in [view::Mode::Midway, view::Mode::Wysiwyg] {
            let (g, tiles) = run_mode(mode, None);
            let row_x = |needle: &str| {
                g.rows
                    .iter()
                    .find(|r| r.text().contains(needle))
                    .unwrap_or_else(|| panic!("missing row containing {needle}"))
                    .rect
                    .min
                    .x
            };
            assert!(row_x("Big") > 100.0, "centered row should shift right");
            assert!(
                row_x("Right") > row_x("Big"),
                "right-aligned row should sit further right than centered row"
            );
            assert!(
                (row_x("Indented") - 24.0).abs() < 1.0,
                "indented row should shift by 24px, got {}",
                row_x("Indented")
            );
            assert!(
                (row_x("Quoted") - 12.0).abs() < 1.0,
                "quoted row should shift by 12px for its accent bar"
            );
            assert!(tiles.iter().any(|t| matches!(
                t.item,
                Item::Rule { full_width } if full_width == (mode == view::Mode::Wysiwyg)
            )));
            assert!(
                tiles
                    .iter()
                    .filter(|t| matches!(t.item, Item::BlockBar { .. }))
                    .count()
                    >= 2
            );

            let size_of = |word: &str| {
                g.job
                    .sections
                    .iter()
                    .find(|s| &g.text()[s.byte_range.clone()] == word)
                    .unwrap()
                    .format
                    .font_id
                    .size
            };
            assert!(size_of("Title") > size_of("Body"));
            assert!(size_of("Big") > size_of("Body"));
            assert!(size_of("Small") < size_of("Body"));

            if mode == view::Mode::Midway {
                assert_eq!(g.text(), source);
            } else {
                let visible = g.text().replace('\u{200b}', "");
                assert!(!visible.contains("[center]"));
                assert!(!visible.contains("[right]"));
                assert!(!visible.contains("[quote]"));
                assert!(!visible.contains("[hr]"));
                assert!(visible.contains("Bio Body"));
                assert!(tiles
                    .iter()
                    .any(|t| matches!(&t.item, Item::Label(l) if l.text() == " [img #42: Art] ")));
            }
        }

        // Moving caret inside [img=42] reveals the numeric ID for direct editing in Rich Text.
        let img_caret = source[..source.find("42").unwrap()].chars().count();
        let (g_edit, tiles_edit) = run_mode(view::Mode::Wysiwyg, Some(img_caret));
        assert!(g_edit.text().replace('\u{200b}', "").contains("42 Art"));
        assert!(!tiles_edit
            .iter()
            .any(|t| matches!(&t.item, Item::Label(l) if l.text().contains("#42"))));

        // Backspace deletes self-closing [hr] atomically in Rich Text.
        let mut hr_draft = String::from("a[hr]b");
        let mut buf = Buffer {
            draft: &mut hr_draft,
            parser: &BBCodeParser::standard(),
            rich: true,
            caret: Some(5),
        };
        egui::TextBuffer::delete_char_range(&mut buf, 4..5);
        assert_eq!(hr_draft, "ab");

        // Rich Text toolbar toggles [big], switches [center] <-> [right], and toggles [quote]/[indent].
        let id = Id::new("std-rich-toggles");
        view::set_mode(&ctx, view::Mode::Wysiwyg);
        ctx.data_mut(|d| d.insert_temp(id.with("bbcode_parser"), BBCodeParser::standard()));
        let mut draft = String::from("[center][big]Hello[/big][/center]");
        let hello_start = draft.find("Hello").unwrap();
        select(&ctx, id, hello_start, hello_start + 5);
        let styles = super::super::formatting::active(&ctx, id, &draft);
        assert!(styles.big && styles.align == Some(view::AlignKind::Center));
        let mut toolbar = Toolbar::default();
        toolbar.apply(&ctx, id, &mut draft, Action::Wrap("[right]", "[/right]"));
        assert_eq!(draft, "[right][big]Hello[/big][/right]");
        toolbar.apply(&ctx, id, &mut draft, Action::Wrap("[right]", "[/right]"));
        assert_eq!(draft, "[big]Hello[/big]");
        toolbar.apply(&ctx, id, &mut draft, Action::Wrap("[big]", "[/big]"));
        assert_eq!(draft, "Hello");
        toolbar.apply(&ctx, id, &mut draft, Action::Wrap("[quote]", "[/quote]"));
        toolbar.apply(&ctx, id, &mut draft, Action::Wrap("[indent]", "[/indent]"));
        assert_eq!(draft, "[quote][indent]Hello[/indent][/quote]");
        let active = super::super::formatting::active(&ctx, id, &draft);
        assert!(active.quote && active.indent);
    }
}
