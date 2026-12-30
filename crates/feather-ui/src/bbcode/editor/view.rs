use crate::bbcode::inline_layout::{
    text_format_for_style, ShakySections, TextStyleState, SCRIPT_SCALE,
};
use crate::bbcode::render::INLINE_ICON_SIZE;
use crate::theme::ThemePalette;
use egui::text::{CCursor, LayoutJob, TextFormat};
use egui::{Color32, Context, Id, Ui};
use fchat_bbcode::{BBCodeColor, BBCodeNode, BBCodeParser, SourceTag};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Mode {
    #[default]
    Bare,
    Midway,
    Wysiwyg,
}

fn mode_id() -> Id {
    Id::new("bbcode_input_view")
}

pub(super) fn mode(ctx: &Context) -> Mode {
    ctx.data(|d| d.get_temp(mode_id())).unwrap_or_default()
}

pub(crate) fn selector(ui: &mut Ui, id: Id, palette: &ThemePalette) {
    let current = mode(ui.ctx());
    let mut chosen = current;
    let choices = [
        (
            Mode::Bare,
            "Pure BBCode",
            "Show tags and text exactly as you type them.",
        ),
        (
            Mode::Midway,
            "Live BBCode",
            "Keep tags visible and format the text as you type.",
        ),
        (
            Mode::Wysiwyg,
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
                        let example = LayoutJob::simple(
                            "[b]bold[/b]".into(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            palette.text_primary,
                            f32::INFINITY,
                        );
                        ui.label(layout(
                            ui,
                            example,
                            &BBCodeParser::chat(),
                            value,
                            palette,
                            None,
                            &mut Vec::new(),
                        ));
                    })
                    .clicked()
                {
                    ui.data_mut(|d| d.insert_temp(mode_id(), chosen));
                    ui.memory_mut(|m| m.request_focus(id));
                }
            }
        },
    );
}

#[derive(Clone, Copy, Default)]
pub(super) struct Style {
    pub(super) text: TextStyleState,
    spoiler: bool,
}

impl Style {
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
            "spoiler" => self.spoiler = true,
            "url" | "user" | "session" | "channel" | "icon" | "eicon" => {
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
}

/// Both layout and cursor handling must agree on which source characters are visible.
pub(super) fn content(source: &str, tag: &SourceTag, caret: Option<usize>) -> Content {
    let body = &source[tag.open.end..tag.close.start];
    match &tag.leaf {
        Some(BBCodeNode::Icon(_) | BBCodeNode::EIcon(_) | BBCodeNode::Channel { .. })
            if !caret.is_some_and(|n| (tag.open.end..=tag.close.start).contains(&n)) =>
        {
            Content::Widget
        }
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

pub(super) struct Tile {
    index: usize,
    item: Item,
}

enum Item {
    Image { avatar: bool, name: String },
    Label(Arc<egui::Galley>),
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
        let (avatar, name) = match &tile.item {
            Item::Image { avatar, name } => (*avatar, name),
            Item::Label(label) => {
                painter.galley(
                    output.galley_pos
                        + egui::vec2(pos.left(), pos.center().y - label.size().y / 2.),
                    label.clone(),
                    palette.text_primary,
                );
                continue;
            }
        };
        let rect = egui::Rect::from_center_size(
            output.galley_pos + egui::vec2(pos.left() + INLINE_ICON_SIZE / 2., pos.center().y),
            egui::Vec2::splat(INLINE_ICON_SIZE),
        );
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let texture = if avatar {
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

struct Layout<'a> {
    source: &'a str,
    job: LayoutJob,
    spelling: &'a LayoutJob,
    palette: &'a ThemePalette,
    shaky: ShakySections,
    mode: Mode,
}

impl Layout<'_> {
    fn append(&mut self, range: Range<usize>, style: Style) {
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
            self.job.append(&self.source[from..to], 0., format);
        }
    }

    fn widget(&mut self, ui: &Ui, range: Range<usize>, item: Item, tiles: &mut Vec<Tile>) {
        let size = match &item {
            Item::Image { .. } => egui::Vec2::splat(INLINE_ICON_SIZE),
            Item::Label(label) => label.size(),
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
        self.job.append(" ", 0., format);
        self.markup(range.start + 1..range.end);
        self.job.sections.last_mut().unwrap().leading_space = (size.x - 60.).max(0.);
    }

    // Keep one glyph per source character so egui's selection, undo and IME
    // always refer to the original draft, even across Unicode boundaries.
    fn markup(&mut self, range: Range<usize>) {
        let raw = &self.source[range];
        let mut format = self.spelling.sections[0].format.clone();
        format.underline = egui::Stroke::NONE;
        format.background = Color32::TRANSPARENT;
        format.color = self.palette.text_muted;
        if self.mode == Mode::Midway {
            self.job.append(raw, 0., format);
        } else {
            self.job
                .append(&"\u{200b}".repeat(raw.chars().count()), 0., format);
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
        job: LayoutJob {
            wrap: spelling.wrap.clone(),
            ..Default::default()
        },
    };
    let tags = parser.source_tags(source);
    let mut events = Vec::new();
    for tag in &tags {
        if tag.close.is_empty() && mode == Mode::Wysiwyg {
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
            stack.push(style);
            style = style.inside(tag, source);
            pos = tag.open.end;

            let display = if mode == Mode::Midway {
                Content::Text
            } else {
                content(source, tag, caret)
            };
            match display {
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
                        _ => unreachable!(),
                    };
                    out.widget(ui, start..tag.close.start, item, tiles);
                    pos = tag.close.start;
                }
                Content::Address(param) => {
                    out.markup(start..param);
                    let first = out.job.sections.len();
                    out.append(param..pos - 1, style);
                    if pos != tag.close.start {
                        for section in &mut out.job.sections[first..] {
                            section.format.background = palette.highlight_bg;
                        }
                        out.job
                            .append(" ", 0., out.spelling.sections[0].format.clone());
                    } else {
                        out.markup(pos - 1..pos);
                    }
                }
                Content::Text => out.markup(tag.open.clone()),
            }
        } else {
            if let (Mode::Wysiwyg, Some(BBCodeNode::Url { domain, .. })) = (mode, &tag.leaf) {
                let label = ui.painter().layout_no_wrap(
                    format!(" [{domain}]"),
                    out.spelling.sections[0].format.font_id.clone(),
                    Color32::from_rgb(0x5c, 0xa8, 0xff),
                );
                out.widget(ui, tag.close.clone(), Item::Label(label), tiles);
            } else {
                out.markup(tag.close.clone());
            }
            style = stack.pop().unwrap_or_default();
            pos = tag.close.end;
        }
    }
    out.append(pos..source.len(), style);
    out.shaky.layout(ui.ctx(), out.job)
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
