use super::view_blocks::{apply_row_layout, BlockBarKind, BlockMeta};
pub(super) use super::view_blocks::{paint_tiles, Item, Tile};
pub(crate) use super::view_blocks::selector;
use crate::bbcode::inline_layout::{
    text_format_for_style, ShakySections, TextStyleState, SCRIPT_SCALE,
};
use crate::bbcode::render::INLINE_ICON_SIZE;
use crate::theme::ThemePalette;
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, Context, Id, Ui};
use fchat_bbcode::{BBCodeColor, BBCodeNode, BBCodeParser, SourceTag};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Mode {
    #[default]
    Bare,
    Midway,
    Wysiwyg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AlignKind {
    Left,
    Center,
    Right,
    Justify,
}

fn mode_id() -> Id {
    Id::new("bbcode_input_view")
}

pub(super) fn mode(ctx: &Context) -> Mode {
    ctx.data(|d| d.get_temp(mode_id())).unwrap_or_default()
}

pub(super) fn set_mode(ctx: &Context, chosen: Mode) {
    ctx.data_mut(|d| d.insert_temp(mode_id(), chosen));
}

#[derive(Clone, Copy, Default)]
pub(super) struct Style {
    pub(super) text: TextStyleState,
    pub(super) align_tag: Option<AlignKind>,
    pub(super) indent_depth: u8,
    pub(super) quote_depth: u8,
    pub(super) collapse_depth: u8,
    spoiler: bool,
}

impl Style {
    pub(super) fn indent_px(&self) -> f32 {
        (self.indent_depth as f32) * 24.0
            + (self.quote_depth as f32) * 12.0
            + (self.collapse_depth as f32) * 12.0
    }

    pub(super) fn block_meta(&self) -> BlockMeta {
        BlockMeta {
            halign: self.text.halign,
            indent_px: self.indent_px(),
        }
    }

    pub(super) fn inside(mut self, tag: &SourceTag, source: &str) -> Self {
        let param = source[tag.open.clone()]
            .strip_suffix(']')
            .and_then(|t| t.split_once('='))
            .map_or("", |(_, p)| p.trim());
        let tags = &mut self.text.tags;
        match tag.name.as_str() {
            "b" => tags.bold = true,
            "i" if param.eq_ignore_ascii_case("shaky") => tags.shaky = true,
            "i" => tags.italic = true,
            "u" => tags.underline = true,
            "s" => tags.strikethrough = true,
            "color" => tags.color = BBCodeColor::parse(param).or(tags.color),
            "sub" | "sup" => {
                self.text.scale *= SCRIPT_SCALE;
                tags.sub = tag.name == "sub";
                tags.sup = !tags.sub;
            }
            "big" => {
                self.text.scale *= 1.45;
                tags.big = true;
            }
            "small" => {
                self.text.scale *= 0.8;
                tags.small = true;
            }
            "heading" => {
                self.text.scale *= 1.5;
                tags.heading = true;
            }
            "left" => {
                self.text.halign = Align::Min;
                self.align_tag = Some(AlignKind::Left);
            }
            "center" => {
                self.text.halign = Align::Center;
                self.align_tag = Some(AlignKind::Center);
            }
            "right" => {
                self.text.halign = Align::Max;
                self.align_tag = Some(AlignKind::Right);
            }
            "justify" => {
                self.text.halign = Align::Min;
                self.align_tag = Some(AlignKind::Justify);
            }
            "indent" => {
                self.indent_depth = self.indent_depth.saturating_add(1);
            }
            "quote" => {
                tags.quote = true;
                self.quote_depth = self.quote_depth.saturating_add(1);
            }
            "collapse" => {
                self.collapse_depth = self.collapse_depth.saturating_add(1);
            }
            "spoiler" => self.spoiler = true,
            "url" | "user" | "session" | "channel" | "icon" | "eicon" | "img" => {
                self.text.override_color = Some(Color32::from_rgb(0x5c, 0xa8, 0xff));
                tags.underline = true;
            }
            _ => {}
        }
        self
    }
}

pub(super) enum Content {
    Text,
    Widget,
    Address(usize),
    CollapseTitle(usize),
}

/// Both layout and cursor handling must agree on which source characters are visible.
pub(super) fn content(source: &str, tag: &SourceTag, caret: Option<usize>) -> Content {
    if tag.is_self_closing() {
        return Content::Widget;
    }
    let body = &source[tag.open.end..tag.close.start];
    if tag.name == "collapse" {
        if let Some(eq) = source[tag.open.clone()].find('=') {
            return Content::CollapseTitle(tag.open.start + eq + 1);
        }
        return Content::Text;
    }
    match &tag.leaf {
        Some(BBCodeNode::Icon(_) | BBCodeNode::EIcon(_) | BBCodeNode::Channel { .. })
            if !caret.is_some_and(|n| (tag.open.end..=tag.close.start).contains(&n)) =>
        {
            Content::Widget
        }
        Some(BBCodeNode::InlineImage { .. })
            if !caret.is_some_and(|n| (tag.open.start..=tag.close.end).contains(&n)) =>
        {
            Content::Widget
        }
        _ if tag.name == "img" => source[tag.open.clone()]
            .find('=')
            .map_or(Content::Text, |i| Content::Address(tag.open.start + i + 1)),
        _ if tag.name == "url"
            && (body.is_empty()
                || caret.is_some_and(|n| tag.open.contains(&n) && n > tag.open.start)) =>
        {
            source[tag.open.clone()]
                .find('=')
                .map_or(Content::Text, |i| Content::Address(tag.open.start + i + 1))
        }
        _ => Content::Text,
    }
}

struct Layout<'a> {
    source: &'a str,
    job: LayoutJob,
    blocks: Vec<BlockMeta>,
    spelling: &'a LayoutJob,
    palette: &'a ThemePalette,
    shaky: ShakySections,
    mode: Mode,
}

impl Layout<'_> {
    fn push_section(&mut self, text: &str, leading_space: f32, format: TextFormat, block: BlockMeta) {
        self.job.append(text, leading_space, format);
        self.blocks.push(block);
    }

    fn append(&mut self, range: Range<usize>, style: Style) {
        let block = style.block_meta();
        let start = self
            .spelling
            .sections
            .partition_point(|s| s.byte_range.end <= range.start);
        for section in &self.spelling.sections[start..] {
            if section.byte_range.start >= range.end {
                break;
            }
            let from = section.byte_range.start.max(range.start);
            let to = section.byte_range.end.min(range.end);
            let mut format =
                text_format_for_style(style.text, self.palette, section.format.font_id.size);
            if style.spoiler {
                format.background = self.palette.highlight_bg;
            }
            if !section.format.underline.is_empty() {
                format.background = section.format.background;
                format.underline = section.format.underline;
            }
            if style.text.tags.shaky {
                self.shaky.mark(&self.job);
            }
            self.push_section(&self.source[from..to], 0., format, block);
        }
    }

    fn widget(
        &mut self,
        ui: &Ui,
        range: Range<usize>,
        item: Item,
        block: BlockMeta,
        tiles: &mut Vec<Tile>,
    ) {
        let base_h = self.spelling.sections[0].format.font_id.size;
        let size = match &item {
            Item::Image { .. } => egui::Vec2::splat(INLINE_ICON_SIZE),
            Item::Label(label) => label.size(),
            Item::Rule { .. } => egui::vec2(24.0, base_h),
            Item::BlockBar { .. } => egui::Vec2::ZERO,
        };
        // Reserve the inline widget's width with a transparent space. Cap
        // the font size for long labels and put the rest on the next glyph.
        let mut format = TextFormat {
            color: Color32::TRANSPARENT,
            line_height: Some(size.y),
            ..Default::default()
        };
        let width = ui.fonts(|f| f.glyph_width(&format.font_id, ' '));
        format.font_id.size *= size.x.min(60.) / width.max(1.);
        tiles.push(Tile {
            index: self.source[..range.start].chars().count(),
            item,
        });
        self.push_section(" ", 0., format, block);
        let first_char_end = self.source[range.start..]
            .chars()
            .next()
            .map_or(range.end, |c| range.start + c.len_utf8());
        self.markup(first_char_end..range.end, block);
        self.job.sections.last_mut().unwrap().leading_space = (size.x - 60.).max(0.);
    }

    // Keep one glyph per source character so egui's selection, undo and IME
    // always refer to the original draft, even across Unicode boundaries.
    fn markup(&mut self, range: Range<usize>, block: BlockMeta) {
        if range.is_empty() {
            return;
        }
        let raw = &self.source[range];
        let mut format = self.spelling.sections[0].format.clone();
        format.underline = egui::Stroke::NONE;
        format.background = Color32::TRANSPARENT;
        format.color = self.palette.text_muted;
        if self.mode == Mode::Midway {
            self.push_section(raw, 0., format, block);
        } else {
            self.push_section(&"\u{200b}".repeat(raw.chars().count()), 0., format, block);
        }
    }

    fn collapse_title_param(
        &mut self,
        ui: &Ui,
        tag: &SourceTag,
        param: usize,
        style: Style,
        tiles: &mut Vec<Tile>,
    ) {
        let block = style.block_meta();
        let title_end = tag.open.end.saturating_sub(1);
        if self.mode == Mode::Wysiwyg {
            let chev = ui.painter().layout_no_wrap(
                "▾ ".into(),
                egui::FontId::new(
                    self.spelling.sections[0].format.font_id.size,
                    crate::fonts::bold_font_family(),
                ),
                self.palette.accent_hover,
            );
            self.widget(ui, tag.open.start..param, Item::Label(chev), block, tiles);
        } else {
            self.markup(tag.open.start..param, block);
        }

        if param < title_end {
            let mut title_style = style;
            title_style.text.tags.bold = true;
            title_style.text.override_color = Some(self.palette.accent_hover);
            let first = self.job.sections.len();
            self.append(param..title_end, title_style);
            if self.mode == Mode::Wysiwyg {
                for section in &mut self.job.sections[first..] {
                    section.format.background = self.palette.highlight_bg;
                }
            }
        }

        if self.mode == Mode::Wysiwyg {
            let mut sep_fmt = self.spelling.sections[0].format.clone();
            sep_fmt.underline = egui::Stroke::NONE;
            sep_fmt.background = Color32::TRANSPARENT;
            self.push_section(" ", 0., sep_fmt, block);
        } else {
            self.markup(title_end..tag.open.end, block);
        }
    }
}

pub(super) fn layout(
    ui: &Ui,
    spelling: LayoutJob,
    parser: &BBCodeParser,
    mode: Mode,
    palette: &ThemePalette,
    caret: Option<usize>,
    tiles: &mut Vec<Tile>,
) -> Arc<egui::Galley> {
    tiles.clear();
    let source = spelling.text.as_str();
    if mode == Mode::Bare || !source.contains('[') {
        return ui.fonts(|f| f.layout_job(spelling));
    }
    let max_width = spelling.wrap.max_width;
    let caret = caret.map(|n| {
        source
            .char_indices()
            .nth(n)
            .map_or(source.len(), |(i, _)| i)
    });
    let mut out = Layout {
        source,
        spelling: &spelling,
        palette,
        mode,
        shaky: Default::default(),
        blocks: Vec::new(),
        job: LayoutJob {
            wrap: spelling.wrap.clone(),
            ..Default::default()
        },
    };
    let tags = parser.source_tags(source);
    let mut events = Vec::new();
    for tag in &tags {
        if tag.is_unclosed() && mode == Mode::Wysiwyg {
            continue;
        }
        events.push((tag.open.start, true, tag));
        if !tag.close.is_empty() {
            events.push((tag.close.start, false, tag));
        }
    }
    events.sort_by_key(|e| e.0);
    let mut stack = Vec::new();
    let mut style = Style::default();
    let mut pos = 0;
    for (start, opening, tag) in events {
        out.append(pos..start, style);
        if opening {
            // Self-closing `[hr]` renders a visual rule without altering the style stack.
            if tag.is_self_closing() {
                let block = style.block_meta();
                if mode == Mode::Midway {
                    out.markup(tag.open.clone(), block);
                    tiles.push(Tile {
                        index: source[..tag.open.end].chars().count(),
                        item: Item::Rule { full_width: false },
                    });
                } else {
                    out.widget(
                        ui,
                        tag.open.clone(),
                        Item::Rule { full_width: true },
                        block,
                        tiles,
                    );
                }
                pos = tag.open.end;
                continue;
            }

            let outer_indent = style.indent_px();
            stack.push(style);
            style = style.inside(tag, source);
            let block = style.block_meta();
            pos = tag.open.end;

            if !tag.close.is_empty() && matches!(tag.name.as_str(), "quote" | "collapse") {
                let bar_start = if mode == Mode::Midway || tag.name == "collapse" {
                    tag.open.start
                } else {
                    tag.open.end
                };
                let bar_end = if mode == Mode::Midway {
                    tag.close.end
                } else {
                    tag.close.start
                };
                tiles.push(Tile {
                    index: source[..bar_start].chars().count(),
                    item: Item::BlockBar {
                        end_index: source[..bar_end].chars().count(),
                        indent_px: outer_indent,
                        kind: if tag.name == "quote" {
                            BlockBarKind::Quote
                        } else {
                            BlockBarKind::Collapse
                        },
                    },
                });
            }

            if mode == Mode::Midway {
                match content(source, tag, caret) {
                    Content::CollapseTitle(param) => {
                        out.collapse_title_param(ui, tag, param, style, tiles);
                    }
                    _ => out.markup(tag.open.clone(), block),
                }
                continue;
            }

            match content(source, tag, caret) {
                Content::Widget => {
                    let item = match &tag.leaf {
                        Some(BBCodeNode::Channel { title, .. }) => {
                            Item::Label(ui.painter().layout_no_wrap(
                                format!(" #{title} "),
                                out.spelling.sections[0].format.font_id.clone(),
                                Color32::from_rgb(0x88, 0xc8, 0xff),
                            ))
                        }
                        Some(BBCodeNode::Icon(name) | BBCodeNode::EIcon(name)) => Item::Image {
                            avatar: tag.name == "icon",
                            name: name.clone(),
                        },
                        Some(BBCodeNode::InlineImage { id, alt }) => {
                            let label = if alt.is_empty() {
                                format!(" [img #{id}] ")
                            } else {
                                let short: String = alt.chars().take(24).collect();
                                format!(" [img #{id}: {short}] ")
                            };
                            Item::Label(ui.painter().layout_no_wrap(
                                label,
                                out.spelling.sections[0].format.font_id.clone(),
                                Color32::from_rgb(0x5c, 0xa8, 0xff),
                            ))
                        }
                        _ => unreachable!(),
                    };
                    out.widget(ui, start..tag.close.start, item, block, tiles);
                    pos = tag.close.start;
                }
                Content::Address(param) => {
                    out.markup(start..param, block);
                    let first = out.job.sections.len();
                    out.append(param..pos - 1, style);
                    if pos != tag.close.start {
                        for section in &mut out.job.sections[first..] {
                            section.format.background = palette.highlight_bg;
                        }
                        out.push_section(
                            " ",
                            0.,
                            out.spelling.sections[0].format.clone(),
                            block,
                        );
                    } else {
                        out.markup(pos - 1..pos, block);
                    }
                }
                Content::CollapseTitle(param) => {
                    out.collapse_title_param(ui, tag, param, style, tiles);
                }
                Content::Text => {
                    if tag.name == "collapse" {
                        let chev = ui.painter().layout_no_wrap(
                            "▾ ".into(),
                            egui::FontId::new(
                                out.spelling.sections[0].format.font_id.size,
                                crate::fonts::bold_font_family(),
                            ),
                            palette.accent_hover,
                        );
                        out.widget(ui, tag.open.clone(), Item::Label(chev), block, tiles);
                    } else {
                        out.markup(tag.open.clone(), block);
                    }
                }
            }
        } else {
            let block = style.block_meta();
            if let (Mode::Wysiwyg, Some(BBCodeNode::Url { domain, .. })) = (mode, &tag.leaf) {
                let label = ui.painter().layout_no_wrap(
                    format!(" [{domain}]"),
                    out.spelling.sections[0].format.font_id.clone(),
                    Color32::from_rgb(0x5c, 0xa8, 0xff),
                );
                out.widget(ui, tag.close.clone(), Item::Label(label), block, tiles);
            } else {
                out.markup(tag.close.clone(), block);
            }
            style = stack.pop().unwrap_or_default();
            pos = tag.close.end;
        }
    }
    out.append(pos..source.len(), style);
    let mut galley = ui.ctx().fonts(|f| f.layout_job(out.job));
    apply_row_layout(&mut galley, max_width, &out.blocks);
    out.shaky.animate_galley(ui.ctx(), &mut galley);
    galley
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
