mod blocks;
mod document;
mod eicons;
mod menus;
mod mosaics;
mod rows;
#[cfg(test)]
mod tests;
mod widgets;
use crate::bbcode::inline_layout::{
    flatten_inline_items, layout_inline_bbcode_title, render_styled_text_run, InlineItem,
    TextStyleState,
};
use crate::bbcode_select::{finish_bbcode_selection, SelectableAtom};
use crate::hover_card::check_character_hover;
use crate::media::{add_avatar_image, fit_media_size, ImageCache, MediaStatus};
pub use crate::media_ui::{render_dm_media_embeds, render_hover_media_preview};
use crate::theme::{gender_marker, ThemePalette};
use document::Item;
pub(crate) use document::PreparedText;
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use fchat_bbcode::BBCodeNode;
use fchat_protocol::{inline_image_url, Character, ProfileInlineImage};
use fchat_storage::ColorblindMode;
use std::collections::{HashMap, HashSet};

pub(crate) const INLINE_ICON_SIZE: f32 = 50.0;

#[derive(Debug, Clone)]
pub enum BBCodeAction {
    LeftClickUser(String),
    RightClickUser(String),
    JoinChannel(String),
    OpenUrl(String),
    OpenMediaLightbox(String),
    SaveMosaic(String),
    ToggleCategory(String, crate::chat::eicon_picker::CategoryItem),
    TogglePinEIcon {
        name: String,
        global: bool,
    },
    VisualizeMeasurement {
        label: String,
        cm: f64,
        image_url: Option<String>,
    },
    OpenVisualiserSnapshot(String),
}

pub struct BBCodeRenderCtx<'a> {
    pub palette: &'a ThemePalette,
    pub colorblind: ColorblindMode,
    pub show_gender_markers: bool,
    pub animated_eicons: bool,
    pub base_font_size: f32,
    pub characters: &'a HashMap<String, Character>,
    pub images: &'a mut ImageCache,
    pub revealed_spoilers: &'a mut HashSet<String>,
    pub scope_id: &'a str,
    /// When true (channels, statuses, profiles), hovering any link previews its image/video.
    /// When false (DMs where links are already embedded inline), hovering just shows the URL.
    pub hover_preview_links: bool,
    pub allow_visualiser_embeds: bool,
    /// Optional profile inline images map for rendering `[img=id]alt[/img]` on character profiles.
    pub inlines: Option<&'a HashMap<String, ProfileInlineImage>>,
    /// Whether `[user]` character mentions are underlined (false on Console, where names are bold only).
    pub underline_users: bool,
    /// Existing picker categories and pins for the eicon context menu.
    pub eicon_categories: &'a [fchat_storage::EiconCategory],
    pub pinned_eicons: &'a [String],
    pub char_pinned_eicons: &'a [String],
}

/// Extract all unique URLs from a parsed BBCode AST (preserving order).
pub fn extract_urls(nodes: &[BBCodeNode]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_urls(nodes, &mut out, &mut seen);
    out
}

fn collect_urls<'a>(nodes: &'a [BBCodeNode], out: &mut Vec<String>, seen: &mut HashSet<&'a str>) {
    for node in nodes {
        match node {
            BBCodeNode::Url { href, .. } => {
                if seen.insert(href) {
                    out.push(href.clone());
                }
            }
            BBCodeNode::Bold(c)
            | BBCodeNode::Italic(c)
            | BBCodeNode::Shaky(c)
            | BBCodeNode::Underline(c)
            | BBCodeNode::Strikethrough(c)
            | BBCodeNode::Sub(c)
            | BBCodeNode::Sup(c)
            | BBCodeNode::Big(c)
            | BBCodeNode::Small(c)
            | BBCodeNode::Heading(c)
            | BBCodeNode::Quote(c)
            | BBCodeNode::Center(c)
            | BBCodeNode::Right(c)
            | BBCodeNode::Indent(c)
            | BBCodeNode::Spoiler(c)
            | BBCodeNode::Color { children: c, .. }
            | BBCodeNode::Collapse { children: c, .. } => collect_urls(c, out, seen),
            _ => {}
        }
    }
}

/// Render parsed BBCode AST inline with wrapping, clickable users/channels/URLs, spoilers,
/// collapse cards, eicons/avatars, and cross-span + eicon BBCode-preserving drag-selection.
pub fn render_bbcode(
    ui: &mut Ui,
    nodes: &[BBCodeNode],
    rctx: &mut BBCodeRenderCtx<'_>,
) -> Option<BBCodeAction> {
    PreparedText::new(nodes).render(ui, rctx)
}

impl PreparedText {
    pub fn render(&self, ui: &mut Ui, rctx: &mut BBCodeRenderCtx<'_>) -> Option<BBCodeAction> {
        Renderer::new(rctx, false).render(ui, self, None)
    }

    /// Read the first baseline from the selectable text already laid out.
    pub(crate) fn render_with_baseline(
        &self,
        ui: &mut Ui,
        rctx: &mut BBCodeRenderCtx<'_>,
    ) -> (Option<BBCodeAction>, Option<f32>) {
        self.render_with_baseline_style(ui, rctx, false)
    }

    /// Italicized variant for Classic `/me` action messages (where the clickable sender name
    /// sits beside the action body and aligns to its first baseline).
    pub(crate) fn render_italic_with_baseline(
        &self,
        ui: &mut Ui,
        rctx: &mut BBCodeRenderCtx<'_>,
    ) -> (Option<BBCodeAction>, Option<f32>) {
        self.render_with_baseline_style(ui, rctx, true)
    }

    fn render_with_baseline_style(
        &self,
        ui: &mut Ui,
        rctx: &mut BBCodeRenderCtx<'_>,
        italic: bool,
    ) -> (Option<BBCodeAction>, Option<f32>) {
        let mut renderer = Renderer::new(rctx, italic);
        let action = renderer.render(ui, self, None);
        (action, first_baseline(&renderer.atoms))
    }
}

fn first_baseline(atoms: &[SelectableAtom]) -> Option<f32> {
    // A leading emoji, eicon or link can precede the text. Stop at the
    // first wrap so later lines cannot pull the sender down.
    let mut bottom = f32::INFINITY;
    for atom in atoms {
        match atom {
            SelectableAtom::Atomic { rect, .. } if rect.top() < bottom => {
                bottom = bottom.min(rect.bottom());
            }
            SelectableAtom::RichText {
                galley_pos,
                galley: Some(galley),
                ..
            } if galley_pos.y < bottom => {
                let glyph = galley.rows.first()?.glyphs.first()?;
                return Some(galley_pos.y + glyph.pos.y);
            }
            _ => break,
        }
    }
    None
}

/// Render a `/me` action message with `<sender>` prepended inline in bold italic `sender_color`,
/// flowing seamlessly into the italicized action body inside the same wrapped `LayoutJob`.
pub fn render_action_bbcode(
    ui: &mut Ui,
    sender: &str,
    sender_color: Color32,
    raw_body: &str,
    nodes: &PreparedText,
    rctx: &mut BBCodeRenderCtx<'_>,
) -> Option<BBCodeAction> {
    let prefix = if sender.is_empty() {
        None
    } else {
        Some((
            crate::chat::widgets::format_action_sender_prefix(sender, raw_body),
            sender_color,
        ))
    };

    Renderer::new(rctx, true).render(ui, nodes, prefix.as_ref().map(|(p, c)| (p.as_str(), *c)))
}

/// Per-draw state shared by all nested blocks. Only PreparedText survives a frame.
struct Renderer<'a, 'ctx> {
    ctx: &'a mut BBCodeRenderCtx<'ctx>,
    atoms: Vec<SelectableAtom>,
    action: Option<BBCodeAction>,
    italic: bool,
}

type Prefix<'a> = Option<(&'a str, Color32)>;

impl<'a, 'ctx> Renderer<'a, 'ctx> {
    fn new(ctx: &'a mut BBCodeRenderCtx<'ctx>, italic: bool) -> Self {
        Self {
            ctx,
            italic,
            atoms: Vec::new(),
            action: None,
        }
    }

    fn render(
        &mut self,
        ui: &mut Ui,
        doc: &PreparedText,
        prefix: Prefix<'_>,
    ) -> Option<BBCodeAction> {
        let rect = self.lines(ui, doc, egui::Align::Min, prefix);
        finish_bbcode_selection(ui, self.ctx.scope_id, rect, &self.atoms, self.ctx.palette);
        self.action.take()
    }

    fn lines(
        &mut self,
        ui: &mut Ui,
        doc: &PreparedText,
        align: egui::Align,
        mut prefix: Prefix<'_>,
    ) -> egui::Rect {
        let compact_ui = crate::theme::is_compact(ui.ctx());
        let compact_breaks = compact_ui || ui.spacing().item_spacing.y <= 0.5;
        ui.vertical(|ui| {
            // Adjacent mosaic rows (and compact line breaks) must touch.
            if doc.has_eicon || compact_breaks {
                ui.spacing_mut().item_spacing.y = 0.;
            }
            let mut groups = mosaics::Groups::new(doc);
            for (index, line) in doc.lines.iter().enumerate() {
                if index > 0 {
                    self.atoms.push(SelectableAtom::Newline);
                }
                if line.items.is_empty() && prefix.is_none() {
                    let blank_h = if compact_ui {
                        (self.ctx.base_font_size * 0.22).max(3.)
                    } else if compact_breaks {
                        (self.ctx.base_font_size * 0.30).max(4.)
                    } else {
                        (self.ctx.base_font_size * 0.65).max(8.)
                    };
                    ui.add_space(blank_h);
                    continue;
                }
                ui.scope(|ui| {
                    // Set height before egui starts the row so text on both sides of an icon aligns.
                    if line.icon_height > 0. {
                        ui.spacing_mut().interact_size.y = line.icon_height;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.;
                        self.line(ui, &line.items, align, prefix.take(), &mut groups);
                    });
                });
            }
        })
        .response
        .rect
    }

    fn style(&self, mut style: TextStyleState) -> TextStyleState {
        style.tags.italic |= self.italic;
        style
    }

    fn line(
        &mut self,
        ui: &mut Ui,
        items: &[Item],
        align: egui::Align,
        prefix: Prefix<'_>,
        groups: &mut mosaics::Groups<'_>,
    ) {
        let mut rows =
            rows::widget_rows(ui, items, align, self.ctx.base_font_size, self.ctx.palette)
                .into_iter()
                .peekable();
        let mut mixed = false;
        let mut run = Vec::new();
        if let Some((text, color)) = prefix {
            let mut style = TextStyleState::default();
            style.tags.bold = true;
            style.tags.italic = true;
            style.override_color = Some(color);
            run.push((text, style));
        }
        for (index, item) in items.iter().enumerate() {
            if let Some((_, pad)) = rows.next_if(|(start, _)| *start == index) {
                self.flush_text(ui, &mut run, false);
                if index > 0 {
                    ui.end_row();
                }
                mixed = pad.is_some();
                if let Some(pad) = pad {
                    ui.add_space(pad);
                }
            }
            match item {
                Item::Text(text, style) => {
                    let mut style = self.style(*style);
                    if mixed {
                        style.halign = egui::Align::Min;
                    }
                    run.push((text, style));
                }
                Item::Widget(node, style) => {
                    let icon = matches!(node, BBCodeNode::Icon(_) | BBCodeNode::EIcon(_));
                    self.flush_text(ui, &mut run, icon);
                    self.widget(ui, node, self.style(*style), groups);
                }
                Item::Container(kind, body, style) => {
                    self.flush_text(ui, &mut run, false);
                    self.container(ui, kind, body, self.style(*style));
                }
            }
        }
        self.flush_text(ui, &mut run, false);
    }

    fn flush_text(
        &mut self,
        ui: &mut Ui,
        run: &mut Vec<(&str, TextStyleState)>,
        followed_by_icon: bool,
    ) {
        if run.is_empty() {
            return;
        }
        let first = self.atoms.len();
        let response = render_styled_text_run(
            ui,
            run,
            self.ctx.palette,
            self.ctx.base_font_size,
            followed_by_icon,
            &mut self.atoms,
        );
        menus::text_menu(
            &response,
            self.ctx.scope_id,
            &self.atoms[first..],
            &mut self.action,
        );
        run.clear();
    }
}
