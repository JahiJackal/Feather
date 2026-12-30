use crate::rich::{Link, SKY, TEXT};
use egui::{text::LayoutJob, Align, Color32, FontFamily, FontId, Stroke, TextFormat};
use fchat_bbcode::BBCodeNode;

#[derive(Clone)]
pub(super) struct Style {
    pub font_size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub sub: bool,
    pub sup: bool,
    pub color: Option<Color32>,
    pub align: Align,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font_size: 16.0,
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            sub: false,
            sup: false,
            color: None,
            align: Align::LEFT,
        }
    }
}

impl Style {
    pub(super) fn text_format(&self) -> TextFormat {
        let family = match (self.bold, self.italic) {
            (true, true) => FontFamily::Name("bold-italic".into()),
            (true, false) => FontFamily::Name("bold".into()),
            (false, true) => FontFamily::Name("italic".into()),
            (false, false) => FontFamily::Proportional,
        };
        let color = self.color.unwrap_or(TEXT);
        let size = if self.sub || self.sup {
            (self.font_size * 0.78).max(11.0)
        } else {
            self.font_size
        };
        TextFormat {
            font_id: FontId::new(size, family),
            color,
            underline: if self.underline {
                Stroke::new(1.0_f32, color)
            } else {
                Stroke::NONE
            },
            strikethrough: if self.strike {
                Stroke::new(1.0_f32, color)
            } else {
                Stroke::NONE
            },
            valign: if self.sup {
                Align::TOP
            } else if self.sub {
                Align::BOTTOM
            } else {
                Align::Center
            },
            ..Default::default()
        }
    }
}

#[derive(Default)]
pub(super) struct InlineRun {
    pub job: LayoutJob,
    pub eicons: Vec<(u32, String)>,
    pub avatars: Vec<(u32, String)>,
    pub links: Vec<(u32, Link)>,
}

impl InlineRun {
    pub(super) fn is_empty(&self) -> bool {
        self.job.text.is_empty()
    }

    pub(super) fn trim_edge_newlines(&mut self) {
        if self.job.text.chars().all(|c| c == '\n' || c == '\r') {
            *self = Self::default();
        }
    }
}

pub(super) fn is_block_node(node: &BBCodeNode) -> bool {
    match node {
        BBCodeNode::Heading(_)
        | BBCodeNode::Center(_)
        | BBCodeNode::Right(_)
        | BBCodeNode::Indent(_)
        | BBCodeNode::Quote(_)
        | BBCodeNode::Hr
        | BBCodeNode::Collapse { .. }
        | BBCodeNode::Spoiler(_)
        | BBCodeNode::InlineImage { .. } => true,
        BBCodeNode::Bold(c)
        | BBCodeNode::Italic(c)
        | BBCodeNode::Shaky(c)
        | BBCodeNode::Underline(c)
        | BBCodeNode::Strikethrough(c)
        | BBCodeNode::Big(c)
        | BBCodeNode::Small(c)
        | BBCodeNode::Color { children: c, .. } => c.iter().any(is_block_node),
        _ => false,
    }
}

pub(super) fn append_inline(run: &mut InlineRun, node: &BBCodeNode, style: &Style) {
    match node {
        BBCodeNode::Text(s) | BBCodeNode::VisualiserCompare { summary: s, .. } => {
            run.job.append(s, 0.0, style.text_format());
        }
        BBCodeNode::Bold(c) => {
            let mut next = style.clone();
            next.bold = true;
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Italic(c) | BBCodeNode::Shaky(c) => {
            let mut next = style.clone();
            next.italic = true;
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Underline(c) => {
            let mut next = style.clone();
            next.underline = true;
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Strikethrough(c) => {
            let mut next = style.clone();
            next.strike = true;
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Sub(c) => {
            let mut next = style.clone();
            next.sub = true;
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Sup(c) => {
            let mut next = style.clone();
            next.sup = true;
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Big(c) => {
            let mut next = style.clone();
            next.font_size = (style.font_size * 1.25).min(24.0);
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Small(c) => {
            let mut next = style.clone();
            next.font_size = (style.font_size * 0.82).max(12.0);
            for child in c {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Color { color, children } => {
            let (r, g, b) = color.rgb(true);
            let mut next = style.clone();
            next.color = Some(Color32::from_rgb(r, g, b));
            for child in children {
                append_inline(run, child, &next);
            }
        }
        BBCodeNode::Url { href, label, .. } => {
            let sec = run.job.sections.len() as u32;
            run.links.push((sec, Link::Url(href.clone())));
            let mut fmt = style.text_format();
            fmt.color = SKY;
            fmt.underline = Stroke::new(1.0_f32, SKY);
            let display = if label.is_empty() { href } else { label };
            run.job.append(display, 0.0, fmt);
        }
        BBCodeNode::User(name) => {
            let sec = run.job.sections.len() as u32;
            run.links.push((sec, Link::User(name.clone())));
            let mut next = style.clone();
            next.bold = true;
            next.color = Some(SKY);
            run.job.append(name, 0.0, next.text_format());
        }
        BBCodeNode::Channel { id, title } => {
            let sec = run.job.sections.len() as u32;
            run.links.push((
                sec,
                Link::Channel {
                    id: id.clone(),
                    title: title.clone(),
                },
            ));
            let mut next = style.clone();
            next.bold = true;
            next.color = Some(SKY);
            run.job.append(title, 0.0, next.text_format());
        }
        BBCodeNode::Icon(name) => {
            let sec = run.job.sections.len() as u32;
            run.avatars.push((sec, name.clone()));
            run.links.push((sec, Link::User(name.clone())));
            let fmt = TextFormat {
                font_id: FontId::new(40.0, FontFamily::Name("emoji".into())),
                color: Color32::TRANSPARENT,
                line_height: Some(44.0),
                ..Default::default()
            };
            run.job.append("👋", 0.0, fmt);
        }
        BBCodeNode::EIcon(name) => {
            let sec = run.job.sections.len() as u32;
            run.eicons.push((sec, name.clone()));
            let fmt = TextFormat {
                font_id: FontId::new(40.0, FontFamily::Name("emoji".into())),
                color: Color32::TRANSPARENT,
                line_height: Some(44.0),
                ..Default::default()
            };
            run.job.append("👋", 0.0, fmt);
        }
        _ => {}
    }
}
