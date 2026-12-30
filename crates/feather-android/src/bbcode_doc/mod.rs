//! Full standard-mode BBCode document renderer for Android profiles.
//! Walks the shared `fchat_bbcode::BBCodeNode` AST with interactive collapses,
//! per-node spoilers, alignment, quotes, rules, inline images, avatars, and eicons.
mod inline;

use self::inline::{append_inline, is_block_node, InlineRun, Style};
use crate::{
    chat::{MUTED, NAVY, PANEL},
    media::Media,
    rich::{bold, Link, AMBER, SKY, TEXT},
};
use egui::{
    pos2, text::LayoutJob, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect,
    RichText, Sense, Stroke, Ui,
};
use fchat_bbcode::{BBCodeNode, BBCodeParser};
use fchat_protocol::{inline_image_url, ProfileInlineImage};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocAction {
    Link(Link),
    OpenImage { url: String, caption: String },
}

pub struct DocRenderCtx<'a> {
    pub chat: &'a fchat_core::ChatSession,
    pub scope: &'a str,
    pub inlines: &'a HashMap<String, ProfileInlineImage>,
    pub revealed: &'a mut HashSet<String>,
    pub media: &'a mut Media,
}

pub fn parse_document(source: &str) -> Vec<BBCodeNode> {
    BBCodeParser::standard().parse(source)
}

pub fn render_document(
    ui: &mut Ui,
    nodes: &[BBCodeNode],
    ctx: &mut DocRenderCtx<'_>,
) -> Option<DocAction> {
    let mut state = Walk {
        ctx,
        next_id: 0,
        action: None,
    };
    state.render_nodes(ui, nodes, &Style::default());
    state.action
}

struct Walk<'a, 'b> {
    ctx: &'a mut DocRenderCtx<'b>,
    next_id: usize,
    action: Option<DocAction>,
}

impl Walk<'_, '_> {
    fn alloc_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn render_nodes(&mut self, ui: &mut Ui, nodes: &[BBCodeNode], style: &Style) {
        let mut run = InlineRun::default();
        for node in nodes {
            if is_block_node(node) {
                self.flush_run(ui, &mut run, style.align);
                self.render_block(ui, node, style);
            } else {
                append_inline(&mut run, node, style);
            }
        }
        self.flush_run(ui, &mut run, style.align);
    }

    fn flush_run(&mut self, ui: &mut Ui, run: &mut InlineRun, align: Align) {
        run.trim_edge_newlines();
        if run.is_empty() {
            return;
        }
        let finished = std::mem::take(run);
        let mut job = finished.job;
        job.wrap.max_width = ui.available_width().max(1.0);
        job.wrap.break_anywhere = false;
        job.halign = align;
        let galley = ui.fonts(|f| f.layout_job(job));
        let full_w = ui.available_width().max(galley.size().x);
        let sense = if finished.links.is_empty() {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, resp) = ui.allocate_exact_size(vec2(full_w, galley.size().y), sense);
        let galley_x = match align {
            Align::Center => rect.center().x,
            Align::Max => rect.right(),
            _ => rect.left(),
        };
        let origin = pos2(galley_x, rect.top());
        if ui.is_rect_visible(rect) {
            ui.painter().galley(origin, galley.clone(), TEXT);
            if !finished.eicons.is_empty() || !finished.avatars.is_empty() {
                let mut eicons = finished.eicons.iter().peekable();
                let mut avatars = finished.avatars.iter().peekable();
                for row in &galley.rows {
                    for glyph in &row.glyphs {
                        let cell = |g: &egui::epaint::text::Glyph| {
                            let side = g.advance_width.min(row.height());
                            let center = origin
                                + vec2(g.pos.x + g.advance_width * 0.5, row.rect.center().y);
                            Rect::from_center_size(center, vec2(side, side))
                        };
                        if let Some((sec, name)) = eicons.peek() {
                            if glyph.section_index == *sec {
                                let name = name.clone();
                                eicons.next();
                                let c = cell(glyph);
                                if ui.is_rect_visible(c) && !self.ctx.media.eicon(ui, &name, c) {
                                    crate::eicons::placeholder(ui, c, &name);
                                }
                                continue;
                            }
                        }
                        if let Some((sec, name)) = avatars.peek() {
                            if glyph.section_index == *sec {
                                let name = name.clone();
                                avatars.next();
                                let c = cell(glyph);
                                if ui.is_rect_visible(c) {
                                    if !self.ctx.media.paint(ui, &name, c, 8) {
                                        crate::eicons::placeholder(ui, c, &name);
                                    }
                                    use crate::live::avatar::{dot, presence};
                                    dot(ui, c, presence(self.ctx.chat, &name));
                                }
                            }
                        }
                    }
                }
            }
        }
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let local = pos - origin;
                for row in &galley.rows {
                    if local.y < row.rect.top() - 4.0 || local.y > row.rect.bottom() + 4.0 {
                        continue;
                    }
                    for glyph in &row.glyphs {
                        if local.x >= glyph.pos.x - 4.0
                            && local.x <= glyph.pos.x + glyph.advance_width + 4.0
                        {
                            if let Some((_, link)) = finished
                                .links
                                .iter()
                                .find(|(idx, _)| *idx == glyph.section_index)
                            {
                                self.action = Some(DocAction::Link(link.clone()));
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    fn render_block(&mut self, ui: &mut Ui, node: &BBCodeNode, style: &Style) {
        match node {
            BBCodeNode::Heading(children) => {
                let mut next = style.clone();
                next.font_size = (style.font_size * 1.35).min(24.0);
                next.bold = true;
                if next.color.is_none() {
                    next.color = Some(SKY);
                }
                ui.add_space(4.0);
                self.render_nodes(ui, children, &next);
                ui.add_space(2.0);
            }
            BBCodeNode::Center(children) => {
                let mut next = style.clone();
                next.align = Align::Center;
                self.render_nodes(ui, children, &next);
            }
            BBCodeNode::Right(children) => {
                let mut next = style.clone();
                next.align = Align::Max;
                self.render_nodes(ui, children, &next);
            }
            BBCodeNode::Indent(children) => {
                Frame::NONE
                    .inner_margin(Margin {
                        left: 18,
                        right: 0,
                        top: 2,
                        bottom: 2,
                    })
                    .show(ui, |ui| {
                        self.render_nodes(ui, children, style);
                    });
            }
            BBCodeNode::Quote(children) => {
                let resp = Frame::new()
                    .fill(PANEL)
                    .corner_radius(10)
                    .inner_margin(Margin {
                        left: 14,
                        right: 10,
                        top: 8,
                        bottom: 8,
                    })
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(1.0));
                        self.render_nodes(ui, children, style);
                    });
                let r = resp.response.rect;
                ui.painter().rect_filled(
                    Rect::from_min_max(r.left_top(), pos2(r.left() + 3.0, r.bottom())),
                    2,
                    SKY,
                );
                ui.add_space(4.0);
            }
            BBCodeNode::Hr => {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
                ui.painter().line_segment(
                    [rect.left_center(), rect.right_center()],
                    Stroke::new(1.0_f32, PANEL),
                );
            }
            BBCodeNode::Collapse { title, children } => {
                let id = self.alloc_id();
                self.render_collapse(ui, title, children, style, id);
            }
            BBCodeNode::Spoiler(children) => {
                let id = self.alloc_id();
                self.render_spoiler(ui, children, style, id);
            }
            BBCodeNode::InlineImage { id, alt } => {
                self.render_inline_image(ui, id, alt, style.align);
            }
            BBCodeNode::Bold(c) => {
                let mut next = style.clone();
                next.bold = true;
                self.render_nodes(ui, c, &next);
            }
            BBCodeNode::Italic(c) | BBCodeNode::Shaky(c) => {
                let mut next = style.clone();
                next.italic = true;
                self.render_nodes(ui, c, &next);
            }
            BBCodeNode::Underline(c) => {
                let mut next = style.clone();
                next.underline = true;
                self.render_nodes(ui, c, &next);
            }
            BBCodeNode::Strikethrough(c) => {
                let mut next = style.clone();
                next.strike = true;
                self.render_nodes(ui, c, &next);
            }
            BBCodeNode::Big(c) => {
                let mut next = style.clone();
                next.font_size = (style.font_size * 1.25).min(24.0);
                self.render_nodes(ui, c, &next);
            }
            BBCodeNode::Small(c) => {
                let mut next = style.clone();
                next.font_size = (style.font_size * 0.82).max(12.0);
                self.render_nodes(ui, c, &next);
            }
            BBCodeNode::Color { color, children } => {
                let (r, g, b) = color.rgb(true);
                let mut next = style.clone();
                next.color = Some(Color32::from_rgb(r, g, b));
                self.render_nodes(ui, children, &next);
            }
            _ => {}
        }
    }

    fn render_collapse(
        &mut self,
        ui: &mut Ui,
        title: &str,
        children: &[BBCodeNode],
        style: &Style,
        id: usize,
    ) {
        let cid = egui::Id::new(("android-collapse", self.ctx.scope, id));
        let mut open = ui.ctx().data(|d| d.get_temp::<bool>(cid).unwrap_or(false));
        let stroke = Stroke::new(
            1.0_f32,
            if open {
                SKY
            } else {
                Color32::from_rgb(44, 68, 104)
            },
        );
        let card_w = (ui.available_width() - 2.0).max(1.0);
        Frame::new()
            .fill(PANEL)
            .stroke(stroke)
            .corner_radius(10)
            .inner_margin(Margin::same(0))
            .outer_margin(Margin {
                top: 3,
                bottom: 5,
                ..Default::default()
            })
            .show(ui, |ui| {
                ui.set_width(card_w);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let (hdr_rect, resp) =
                        ui.allocate_exact_size(vec2(card_w, 44.0), Sense::click());
                    let hdr_corner = if open {
                        CornerRadius {
                            nw: 10,
                            ne: 10,
                            sw: 0,
                            se: 0,
                        }
                    } else {
                        CornerRadius::same(10)
                    };
                    ui.painter()
                        .rect_filled(hdr_rect, hdr_corner, Color32::from_rgb(20, 34, 58));
                    let chevron = if open { "▾" } else { "▸" };
                    ui.painter().text(
                        pos2(hdr_rect.left() + 14.0, hdr_rect.center().y),
                        Align2::LEFT_CENTER,
                        chevron,
                        bold(16.0),
                        SKY,
                    );
                    let clean_title = if title.trim().is_empty() {
                        "Details".to_owned()
                    } else {
                        fchat_bbcode::strip_bbcode_for_notification(title)
                    };
                    let mut job = LayoutJob::simple_singleline(clean_title, bold(15.0), TEXT);
                    job.wrap.max_width = (card_w - 42.0).max(1.0);
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    let galley = ui.fonts(|f| f.layout_job(job));
                    let title_x = match style.align {
                        Align::Center => (hdr_rect.center().x - galley.size().x * 0.5)
                            .max(hdr_rect.left() + 30.0),
                        Align::Max => {
                            (hdr_rect.right() - 12.0 - galley.size().x).max(hdr_rect.left() + 30.0)
                        }
                        _ => hdr_rect.left() + 30.0,
                    };
                    ui.painter().galley(
                        pos2(title_x, hdr_rect.center().y - galley.size().y * 0.5),
                        galley,
                        TEXT,
                    );
                    if resp.clicked() {
                        open = !open;
                        ui.ctx().data_mut(|d| d.insert_temp(cid, open));
                    }
                    if open {
                        ui.painter().line_segment(
                            [hdr_rect.left_bottom(), hdr_rect.right_bottom()],
                            Stroke::new(1.0_f32, Color32::from_rgb(44, 68, 104)),
                        );
                        Frame::NONE
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width((card_w - 24.0).max(1.0));
                                self.render_nodes(ui, children, style);
                            });
                    }
                });
            });
    }

    fn render_spoiler(&mut self, ui: &mut Ui, children: &[BBCodeNode], style: &Style, id: usize) {
        let key = format!("{}:sp:{id}", self.ctx.scope);
        let open = self.ctx.revealed.contains(&key);
        if open {
            Frame::new()
                .fill(Color32::from_rgb(31, 49, 80))
                .corner_radius(8)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 2.0).max(1.0));
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Hide spoiler").size(12.0).color(AMBER))
                                .frame(false),
                        )
                        .clicked()
                    {
                        self.ctx.revealed.remove(&key);
                    }
                    self.render_nodes(ui, children, style);
                });
        } else if ui
            .add(
                egui::Button::new(RichText::new("Tap to reveal spoiler").size(14.0).color(AMBER))
                    .min_size(vec2(0.0, 36.0))
                    .fill(PANEL)
                    .corner_radius(8),
            )
            .clicked()
        {
            self.ctx.revealed.insert(key);
        }
    }

    fn render_inline_image(&mut self, ui: &mut Ui, id: &str, alt: &str, align: Align) {
        let Some(inline) = self.ctx.inlines.get(id) else {
            let label = if alt.is_empty() {
                format!("[Image #{id}]")
            } else {
                format!("[Image: {alt}]")
            };
            ui.colored_label(MUTED, label);
            return;
        };
        let nsfw_key = format!("{}:img:{id}", self.ctx.scope);
        if inline.nsfw && !self.ctx.revealed.contains(&nsfw_key) {
            let text = if alt.is_empty() {
                "NSFW Image · Tap to view".to_owned()
            } else {
                format!("NSFW Image: {alt} · Tap to view")
            };
            if ui
                .add_sized(
                    [ui.available_width(), 44.0],
                    egui::Button::new(RichText::new(text).size(14.0).color(AMBER))
                        .fill(PANEL)
                        .corner_radius(10),
                )
                .clicked()
            {
                self.ctx.revealed.insert(nsfw_key);
            }
            return;
        }
        let url = inline_image_url(&inline.hash, &inline.extension);
        let max_w = ui.available_width().max(64.0);
        match self.ctx.media.full_image(ui.ctx(), &url, 720) {
            Some((tex, [w, h], false)) if w > 0 && h > 0 => {
                let scale = (max_w / w as f32).min(420.0 / h as f32).min(1.0);
                let size = vec2((w as f32 * scale).max(32.0), (h as f32 * scale).max(32.0));
                let (slot, _) = ui.allocate_exact_size(vec2(max_w, size.y), Sense::hover());
                let x = match align {
                    Align::Center => slot.center().x - size.x * 0.5,
                    Align::Max => slot.right() - size.x,
                    _ => slot.left(),
                };
                let img_rect = Rect::from_min_size(pos2(x, slot.top()), size);
                let resp = ui.interact(
                    img_rect,
                    ui.id().with(("inline-img", id)),
                    Sense::click(),
                );
                egui::Image::new(egui::load::SizedTexture::new(tex, size))
                    .corner_radius(10)
                    .paint_at(ui, img_rect);
                if resp.clicked() {
                    self.action = Some(DocAction::OpenImage {
                        url,
                        caption: alt.to_owned(),
                    });
                }
            }
            Some((_, _, true)) => {
                ui.colored_label(MUTED, format!("[Could not load image #{id}]"));
            }
            _ => {
                let (rect, _) = ui.allocate_exact_size(vec2(max_w, 72.0), Sense::hover());
                ui.painter().rect_filled(rect, 10, NAVY);
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    if alt.is_empty() { "Loading image…" } else { alt },
                    FontId::proportional(13.0),
                    MUTED,
                );
            }
        }
        ui.add_space(4.0);
    }
}
