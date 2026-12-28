use super::PreparedText;
use super::{document::Line, BBCodeNode, Item};
use egui::{Color32, Rect, TextureHandle, Ui};
use fchat_bbcode::mosaic::Mosaic;

fn name(item: &Item) -> Option<&str> {
    match item {
        Item::Widget(BBCodeNode::EIcon(name), _) => Some(name),
        _ => None,
    }
}

/// Source coordinates are stable across reflow. Each container owns its own list.
pub(super) struct Rectangle {
    ordinal: usize,
    line: usize,
    column: usize,
    width: usize,
    height: usize,
}

pub(super) fn detect(lines: &[Line]) -> Vec<Rectangle> {
    let mut rectangles = Vec::new();
    let mut ordinal = 0;
    let mut line = 0;
    let full_row =
        |row: &Line| !row.items.is_empty() && row.items.iter().all(|i| name(i).is_some());
    while line < lines.len() {
        let row = &lines[line];
        if full_row(row) {
            let start = line;
            let first = ordinal;
            let width = row.items.len();
            let mut rectangular = true;
            while line < lines.len() && full_row(&lines[line]) {
                let len = lines[line].items.len();
                rectangular &= len == width;
                ordinal += len;
                line += 1;
            }
            // Do not split an uneven block into misleading one-row mosaics.
            if rectangular && ordinal - first > 1 {
                rectangles.push(Rectangle {
                    ordinal: first,
                    line: start,
                    column: 0,
                    width,
                    height: line - start,
                });
            }
        } else {
            let mut column = 0;
            for run in row.items.split(|item| name(item).is_none()) {
                if run.len() > 1 {
                    rectangles.push(Rectangle {
                        ordinal,
                        line,
                        column,
                        width: run.len(),
                        height: 1,
                    });
                }
                ordinal += run.len();
                column += run.len() + 1;
            }
            line += 1;
        }
    }
    rectangles
}

pub(super) struct Groups<'a> {
    lines: &'a [Line],
    pending: &'a [Rectangle],
    ordinal: usize,
    pub active: Option<Active<'a>>,
}

pub(super) struct Active<'a> {
    pub mosaic: Mosaic<'a>,
    pub textures: std::vec::IntoIter<Option<TextureHandle>>,
    rects: Vec<Rect>,
    hovered: bool,
}

impl<'a> Groups<'a> {
    pub fn new(doc: &'a PreparedText) -> Self {
        Self {
            lines: &doc.lines,
            pending: &doc.mosaics,
            ordinal: 0,
            active: None,
        }
    }

    pub fn begin_tile(&mut self, ui: &Ui, ctx: &mut super::BBCodeRenderCtx<'_>) {
        if let Some((rect, rest)) = self
            .pending
            .split_first()
            .filter(|(r, _)| r.ordinal == self.ordinal)
        {
            self.pending = rest;
            let rows = self.lines[rect.line..rect.line + rect.height]
                .iter()
                .map(|line| {
                    line.items[rect.column..rect.column + rect.width]
                        .iter()
                        .filter_map(name)
                        .collect()
                })
                .collect();
            let mosaic = Mosaic { rows };
            let textures = ctx
                .images
                .mosaic_textures(ui.ctx(), &mosaic, ctx.animated_eicons);
            self.active = Some(Active {
                mosaic,
                textures: textures.into_iter(),
                rects: Vec::new(),
                hovered: false,
            });
        }
        self.ordinal += 1;
    }

    pub fn finish_tile(&mut self, ui: &Ui, resp: &egui::Response, accent: Color32) {
        let Some(active) = &mut self.active else {
            return;
        };
        active.rects.push(resp.rect);
        active.hovered |= resp.hovered() || resp.context_menu_opened();
        if active.textures.len() == 0 {
            if active.hovered {
                // Tint the actual tiles so wrapping never highlights unrelated content.
                for rect in &active.rects {
                    ui.painter()
                        .rect_filled(*rect, 0., accent.gamma_multiply(0.30));
                }
            }
            self.active = None;
        }
    }
}

#[test]
fn detects_rectangles_without_splitting_ragged_rows_or_crossing_breaks() {
    let parse = |s: &str| {
        PreparedText::new(
            &fchat_bbcode::BBCodeParser::chat().parse(&s.replace('@', "[eicon]a[/eicon]")),
        )
    };
    for s in [
        "@",
        "@@\n@",
        "@\n@@",
        "@@\n@@@\n@@",
        "@\n\n@",
        "@[icon]x[/icon]@",
    ] {
        assert!(parse(s).mosaics.is_empty(), "{s}");
    }
    let doc = parse("@@@\n@@@\n\n@\n@\ntext @@ end @@@");
    let sizes: Vec<_> = doc
        .mosaics
        .iter()
        .map(|r| (r.ordinal, r.width, r.height))
        .collect();
    assert_eq!(sizes, [(0, 3, 2), (6, 1, 2), (8, 2, 1), (10, 3, 1)]);
}
