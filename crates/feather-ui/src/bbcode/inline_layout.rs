//! Inline BBCode text run flattening and `egui::text::LayoutJob` rendering.
//!
//! Batches consecutive inline styled text nodes (`[b]`, `[i]`, `[u]`, `[s]`, `[sub]`, `[sup]`,
//! `[big]`, `[small]`, `[color]`, and plain text) into a single `LayoutJob` so closing an inline
//! tag like `[/b]` never forces a spurious line break when followed by wrapped text.

mod shaky;
mod wrapping;
pub(crate) use shaky::ShakySections;

use super::render::INLINE_ICON_SIZE;
use crate::bbcode_select::{SelectableAtom, StyleTags};
use crate::theme::ThemePalette;
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontId, Stroke, Ui};
use fchat_bbcode::{BBCodeNode, BBCodeParser};

/// Relative font scale for `[sub]` and `[sup]` text (+15% from the original `0.62` scale).
pub(crate) const SCRIPT_SCALE: f32 = 0.713;

#[derive(Debug, Clone, Copy)]
pub struct TextStyleState {
    pub tags: StyleTags,
    pub scale: f32,
    pub override_color: Option<Color32>,
    pub halign: Align,
}

impl Default for TextStyleState {
    fn default() -> Self {
        Self {
            tags: StyleTags::default(),
            scale: 1.0,
            override_color: None,
            halign: Align::Min,
        }
    }
}

pub enum InlineItem<'a> {
    TextSpan {
        text: &'a str,
        style: TextStyleState,
    },
    Newline,
    Widget {
        node: &'a BBCodeNode,
        style: TextStyleState,
    },
}

/// Flatten a slice of BBCode AST nodes into an ordered stream of styled text spans, explicit
/// newlines, and non-text inline/block widgets while preserving nested `TextStyleState`.
pub fn flatten_inline_items<'a>(
    nodes: &'a [BBCodeNode],
    style: TextStyleState,
    out: &mut Vec<InlineItem<'a>>,
) {
    for node in nodes {
        match node {
            BBCodeNode::Text(s) => {
                let mut parts = s.split('\n').peekable();
                while let Some(raw_part) = parts.next() {
                    let part = raw_part.trim_end_matches('\r');
                    if !part.is_empty() {
                        out.push(InlineItem::TextSpan { text: part, style });
                    }
                    if parts.peek().is_some() {
                        out.push(InlineItem::Newline);
                    }
                }
            }
            BBCodeNode::Bold(c) => {
                let mut s = style;
                s.tags.bold = true;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Italic(c) => {
                let mut s = style;
                s.tags.italic = true;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Shaky(c) => {
                let mut s = style;
                s.tags.shaky = true;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Underline(c) => {
                let mut s = style;
                s.tags.underline = true;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Strikethrough(c) => {
                let mut s = style;
                s.tags.strikethrough = true;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Sub(c) => {
                let mut s = style;
                s.tags.sub = true;
                s.scale *= SCRIPT_SCALE;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Sup(c) => {
                let mut s = style;
                s.tags.sup = true;
                s.scale *= SCRIPT_SCALE;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Small(c) => {
                let mut s = style;
                s.tags.small = true;
                s.scale *= 0.8;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Big(c) => {
                let mut s = style;
                s.tags.big = true;
                s.scale *= 1.45;
                flatten_inline_items(c, s, out);
            }
            BBCodeNode::Color { color, children } => {
                let mut s = style;
                s.tags.color = Some(*color);
                flatten_inline_items(children, s, out);
            }
            other => {
                out.push(InlineItem::Widget { node: other, style });
            }
        }
    }
}

pub(crate) fn text_format_for_style(
    style: TextStyleState,
    palette: &ThemePalette,
    base_size: f32,
) -> TextFormat {
    let size = (base_size * style.scale).max(8.5);
    let family =
        crate::fonts::text_family(style.tags.bold || style.tags.heading, style.tags.italic);
    let color = if let Some(c) = style.override_color {
        c
    } else if let Some(c) = style.tags.color {
        let (r, g, b) = c.rgb(palette.dark);
        Color32::from_rgb(r, g, b)
    } else {
        palette.text_primary
    };
    let valign = if style.tags.sup {
        Align::TOP
    } else if style.tags.sub {
        Align::BOTTOM
    } else {
        Align::Center
    };
    TextFormat {
        font_id: FontId::new(size, family),
        color,
        underline: if style.tags.underline {
            Stroke::new(1.0_f32, color)
        } else {
            Stroke::NONE
        },
        strikethrough: if style.tags.strikethrough {
            Stroke::new(1.0_f32, color)
        } else {
            Stroke::NONE
        },
        valign,
        ..Default::default()
    }
}

/// Paint a contiguous run of styled inline text spans as a single wrapped `LayoutJob`,
/// returning the `Response` so the caller can attach the BBCode context menu.
pub fn render_styled_text_run(
    ui: &mut Ui,
    run: &[(&str, TextStyleState)],
    palette: &ThemePalette,
    base_font_size: f32,
    followed_by_icon: bool,
    atoms: &mut Vec<SelectableAtom>,
) -> egui::Response {
    let uses_inline_emoji = !crate::emoji::cache::current_emoji_style(ui.ctx()).uses_font_only()
        && run.iter().any(|(t, _)| crate::emoji::contains_emoji(t));

    if !uses_inline_emoji {
        return render_plain_styled_text_run(
            ui,
            run,
            palette,
            base_font_size,
            followed_by_icon,
            atoms,
        );
    }

    let mut pending_text: Vec<(&str, TextStyleState)> = Vec::new();
    let mut last_resp: Option<egui::Response> = None;

    for &(text, style) in run {
        if text.is_empty() {
            continue;
        }
        for seg in crate::emoji::split_text_and_emojis(text) {
            match seg {
                crate::emoji::TextOrEmoji::Text(t) => {
                    if !t.is_empty() {
                        pending_text.push((t, style));
                    }
                }
                crate::emoji::TextOrEmoji::Emoji(em) => {
                    if !pending_text.is_empty() {
                        let r = render_plain_styled_text_run(
                            ui,
                            &pending_text,
                            palette,
                            base_font_size,
                            false,
                            atoms,
                        );
                        last_resp = Some(match last_resp {
                            Some(prev) => prev.union(r),
                            None => r,
                        });
                        pending_text.clear();
                    }
                    let fmt = text_format_for_style(style, palette, base_font_size);
                    let em_resp =
                        crate::emoji::render::add_inline_emoji(ui, em, fmt.font_id, fmt.color);
                    atoms.push(SelectableAtom::Atomic {
                        rect: em_resp.rect,
                        bbcode: em.to_string(),
                    });
                    last_resp = Some(match last_resp {
                        Some(prev) => prev.union(em_resp),
                        None => em_resp,
                    });
                }
            }
        }
    }

    if !pending_text.is_empty() {
        let r = render_plain_styled_text_run(
            ui,
            &pending_text,
            palette,
            base_font_size,
            followed_by_icon,
            atoms,
        );
        last_resp = Some(match last_resp {
            Some(prev) => prev.union(r),
            None => r,
        });
    }

    last_resp.unwrap_or_else(|| {
        render_plain_styled_text_run(ui, &[], palette, base_font_size, false, atoms)
    })
}

fn render_plain_styled_text_run(
    ui: &mut Ui,
    run: &[(&str, TextStyleState)],
    palette: &ThemePalette,
    base_font_size: f32,
    followed_by_icon: bool,
    atoms: &mut Vec<SelectableAtom>,
) -> egui::Response {
    let halign = run.first().map(|(_, s)| s.halign).unwrap_or(Align::Min);
    let avail_w = ui.available_width().max(24.0);
    let mut job = LayoutJob::default();
    job.wrap.max_width = avail_w;
    job.halign = halign;

    let mut combined = String::new();
    let mut spans: Vec<(usize, usize, StyleTags)> = Vec::with_capacity(run.len());
    let mut char_cursor = 0usize;

    let compact_ui = crate::theme::is_compact(ui.ctx());
    let mut has_script = false;
    let mut section_is_sub: Vec<bool> = Vec::with_capacity(run.len());
    let mut section_is_sup: Vec<bool> = Vec::with_capacity(run.len());

    for &(text, style) in run {
        if text.is_empty() {
            continue;
        }
        has_script |= style.tags.sub || style.tags.sup;
        section_is_sub.push(style.tags.sub);
        section_is_sup.push(style.tags.sup);
        let mut fmt = text_format_for_style(style, palette, base_font_size);
        if compact_ui && !style.tags.sub && !style.tags.sup {
            fmt.line_height = Some((fmt.font_id.size * 1.12).max(10.0));
        }
        job.append(text, 0.0, fmt);
        combined.push_str(text);
        let len_ch = text.chars().count();
        spans.push((char_cursor, char_cursor + len_ch, style.tags));
        char_cursor += len_ch;
    }

    let indented = wrapping::indent_first_row(ui, &mut job);
    let mut galley = ui.fonts(|f| f.layout_job(job));
    let icon_fits = followed_by_icon
        && galley
            .rows
            .last()
            .is_some_and(|row| row.rect.right() + INLINE_ICON_SIZE <= avail_w);
    // The horizontal layout already centers a single unindented row beside an
    // icon. After a wrap we must reserve the height on the final row ourselves.
    let allocate_rows = indented || (followed_by_icon && (galley.rows.len() > 1 || !icon_fits));
    let last_height = if allocate_rows && icon_fits {
        INLINE_ICON_SIZE
    } else {
        0.
    };
    if has_script || last_height > 0. {
        let base_row_h = if compact_ui {
            (base_font_size * 1.12).max(10.0)
        } else {
            ui.fonts(|f| f.row_height(&FontId::proportional(base_font_size)))
        };
        wrapping::normalize_rows(
            &mut galley,
            base_row_h,
            &section_is_sub,
            &section_is_sup,
            last_height,
        );
    }
    let (galley_pos, lbl_resp) = wrapping::allocate(ui, &galley, allocate_rows);
    let rect = lbl_resp.rect;
    if ui.is_rect_visible(rect) && spans.iter().any(|(_, _, tags)| tags.shaky) {
        shaky::animate(ui.ctx(), &mut galley, |index| spans[index].2.shaky);
    }
    ui.painter()
        .galley(galley_pos, galley.clone(), palette.text_primary);

    crate::unit_convert::show_measurement_hover_on_galley(
        ui, &lbl_resp, galley_pos, &galley, &combined, palette,
    );
    crate::unit_convert::capture_rclick_length_measurement(
        ui, &lbl_resp, galley_pos, &galley, &combined,
    );

    atoms.push(SelectableAtom::RichText {
        rect,
        galley_pos,
        galley: Some(galley),
        text: combined,
        spans,
    });

    lbl_resp
}

/// Build a wrapped `LayoutJob` galley for a single line of inline BBCode (e.g. a collapse
/// title), starting from a bold base style so `[color]`/`[i]`/etc. apply on top. The caller
/// positions the returned galley manually.
pub fn layout_inline_bbcode_title(
    ui: &Ui,
    bbcode: &str,
    inherited: TextStyleState,
    palette: &ThemePalette,
    base_font_size: f32,
    max_width: f32,
) -> std::sync::Arc<egui::text::Galley> {
    let nodes = BBCodeParser::standard().parse(bbcode);
    let mut base = TextStyleState::default();
    base.tags.color = inherited.tags.color;
    base.tags.bold = true;
    base.tags.shaky = inherited.tags.shaky;
    let mut shaky = ShakySections::default();
    let mut items = Vec::new();
    flatten_inline_items(&nodes, base, &mut items);

    let mut job = LayoutJob::default();
    job.wrap.max_width = max_width;
    for item in items {
        match item {
            InlineItem::TextSpan { text, style } => {
                if !text.is_empty() {
                    if style.tags.shaky {
                        shaky.mark(&job);
                    }
                    let fmt = text_format_for_style(style, palette, base_font_size);
                    job.append(text, 0.0, fmt);
                }
            }
            InlineItem::Newline => {
                job.append(
                    " ",
                    0.0,
                    text_format_for_style(base, palette, base_font_size),
                );
            }
            InlineItem::Widget { .. } => {}
        }
    }
    shaky.layout(ui.ctx(), job)
}

#[cfg(test)]
#[path = "inline_layout_tests.rs"]
mod tests;
