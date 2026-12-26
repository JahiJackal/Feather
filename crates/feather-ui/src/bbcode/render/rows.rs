use super::*;
pub(super) fn padding(align: egui::Align, width: f32, used: f32) -> f32 {
    (width - used).max(0.0) * align.to_factor()
}

// Text-only lines use LayoutJob alignment. Mixed rows need a single offset for
// the entire group so an icon and its caption stay next to each other.
pub(super) fn widget_rows(
    ui: &Ui,
    items: &[Item],
    align: egui::Align,
    size: f32,
    palette: &ThemePalette,
) -> Vec<(usize, Option<f32>)> {
    if align == egui::Align::Min || !items.iter().any(|x| matches!(x, Item::Widget(..))) {
        return Vec::new();
    }
    let width = ui.available_width();
    let mut rows = Vec::new();
    let (mut start, mut used, mut i) = (0, 0.0, 0);
    let mut mixed = false;
    while i < items.len() {
        let first = i;
        let w = match &items[i] {
            Item::Text(..) => {
                let mut job = egui::text::LayoutJob::default();
                while let Some(Item::Text(text, style)) = items.get(i) {
                    let fmt =
                        crate::bbcode::inline_layout::text_format_for_style(*style, palette, size);
                    job.append(text, 0.0, fmt);
                    i += 1;
                }
                ui.fonts(|f| f.layout_job(job)).size().x
            }
            Item::Widget(node, style) => {
                i += 1;
                match node {
                    BBCodeNode::Icon(_) => 40.0,
                    BBCodeNode::EIcon(_) => 50.0,
                    BBCodeNode::VisualiserCompare { .. } => width.min(crate::visualiser::embed::MAX_WIDTH),
                    BBCodeNode::Url { label, domain, .. } => {
                        ui.painter()
                            .layout_no_wrap(
                                format!("{label} [{domain}]"),
                                egui::FontId::proportional(size * style.scale),
                                palette.text_primary,
                            )
                            .size()
                            .x
                    }
                    _ => return Vec::new(),
                }
            }
            Item::Container(..) => return Vec::new(),
        };
        if used > 0.0 && used + w > width {
            rows.push((start, mixed.then(|| padding(align, width, used))));
            mixed = false;
            start = first;
            used = 0.0;
        }
        mixed |= matches!(items[first], Item::Widget(..));
        used += w;
    }
    rows.push((start, mixed.then(|| padding(align, width, used))));
    rows
}
