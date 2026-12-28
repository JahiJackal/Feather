use crate::bbcode::inline_layout::{
    flatten_inline_items, text_format_for_style, InlineItem, ShakySections, TextStyleState,
};
use crate::theme::ThemePalette;
use egui::{
    text::{LayoutJob, TextFormat},
    Color32, FontId, Stroke,
};
use fchat_bbcode::BBCodeNode;

pub(super) fn layout_wrapped_line(
    ctx: &egui::Context,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = max_width.max(40.0);
    job.append(
        text,
        0.0,
        TextFormat {
            font_id,
            color,
            ..Default::default()
        },
    );
    ctx.fonts(|f| f.layout_job(job))
}

pub(super) fn layout_status(
    ctx: &egui::Context,
    nodes: &[BBCodeNode],
    palette: &ThemePalette,
    base_size: f32,
    max_width: f32,
) -> (std::sync::Arc<egui::Galley>, Vec<String>) {
    let mut shaky = ShakySections::default();
    let mut items = Vec::new();
    flatten_inline_items(nodes, TextStyleState::default(), &mut items);

    let mut job = LayoutJob::default();
    job.wrap.max_width = max_width.max(40.0);
    let mut eicons = Vec::new();

    for item in items {
        match item {
            InlineItem::TextSpan { text, style } => {
                if style.tags.shaky {
                    shaky.mark(&job);
                }
                job.append(text, 0.0, text_format_for_style(style, palette, base_size));
            }
            InlineItem::Newline => {
                job.append(
                    "\n",
                    0.0,
                    TextFormat {
                        font_id: FontId::proportional(base_size),
                        color: palette.text_primary,
                        ..Default::default()
                    },
                );
            }
            InlineItem::Widget { node, style } => match node {
                BBCodeNode::Url { label, domain, .. } => {
                    let col = Color32::from_rgb(0x5c, 0xa8, 0xff);
                    job.append(
                        &format!("{label} [{domain}]"),
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional((base_size * style.scale).max(9.0)),
                            color: col,
                            underline: Stroke::new(1.0_f32, col),
                            ..Default::default()
                        },
                    );
                }
                BBCodeNode::User(u) => {
                    job.append(
                        u,
                        0.0,
                        TextFormat {
                            font_id: FontId::new(
                                base_size,
                                crate::fonts::text_family(true, style.tags.italic),
                            ),
                            color: palette.accent_hover,
                            ..Default::default()
                        },
                    );
                }
                BBCodeNode::Channel { title, .. } => {
                    job.append(
                        &format!("#{title}"),
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional(base_size * 0.94),
                            color: Color32::from_rgb(0x88, 0xc8, 0xff),
                            ..Default::default()
                        },
                    );
                }
                BBCodeNode::VisualiserCompare { summary, .. } => {
                    job.append(
                        summary,
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional(base_size * 0.94),
                            color: palette.accent_hover,
                            ..Default::default()
                        },
                    );
                }
                BBCodeNode::EIcon(name) => {
                    if eicons.len() < 8 {
                        eicons.push(name.clone());
                    }
                }
                BBCodeNode::Spoiler(_) => {
                    job.append(
                        "[spoiler]",
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional(base_size * 0.9),
                            color: palette.warning,
                            ..Default::default()
                        },
                    );
                }
                _ => {}
            },
        }
    }

    (shaky.layout(ctx, job), eicons)
}
