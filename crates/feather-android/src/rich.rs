use egui::{
    text::LayoutJob, vec2, Color32, FontFamily, FontId, Rect, Sense, Stroke, TextFormat, Ui,
};
use fchat_bbcode::{BBCodeNode as Node, BBCodeParser};
use std::time::Duration;

pub const SKY: Color32 = Color32::from_rgb(107, 210, 255);
pub const TEXT: Color32 = Color32::from_rgb(226, 235, 249);
pub const AMBER: Color32 = Color32::from_rgb(255, 198, 109);
pub const CORAL: Color32 = Color32::from_rgb(255, 122, 138);

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, data) in [
        (
            "bold",
            include_bytes!("../../feather-ui/assets/fonts/NotoSans-Bold.ttf").as_slice(),
        ),
        (
            "italic",
            include_bytes!("../../feather-ui/assets/fonts/NotoSans-Italic.ttf").as_slice(),
        ),
        (
            "bold-italic",
            include_bytes!("../../feather-ui/assets/fonts/NotoSans-BoldItalic.ttf").as_slice(),
        ),
        (
            "emoji",
            include_bytes!("../../feather-ui/assets/fonts/NotoEmoji-Regular.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(data).into());
        let mut family = vec![name.to_owned()];
        family.extend(fallback.clone());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    for family in fonts.families.values_mut() {
        if !family.iter().any(|s| s == "emoji") {
            family.push("emoji".into());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn italic(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("italic".into()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Eicon(String),
    Url(String),
    User(String),
    Channel { id: String, title: String },
}

#[derive(Default)]
pub struct Body {
    pub job: LayoutJob,
    pub spoiler: bool,
    pub icons: Vec<(u32, String)>,
    pub links: Vec<(u32, Link)>,
}

impl Body {
    pub fn parse(source: &str, revealed: bool) -> Self {
        Self::parse_with(source, revealed, false, 17.0)
    }

    pub fn parse_action(source: &str, revealed: bool) -> Self {
        Self::parse_with(source, revealed, true, 17.0)
    }

    pub fn parse_compact(source: &str) -> Self {
        Self::parse_with(source, true, false, 14.0)
    }

    fn parse_with(source: &str, revealed: bool, base_italic: bool, size: f32) -> Self {
        let mut body = Self::default();
        let format = TextFormat {
            font_id: if base_italic {
                italic(size)
            } else {
                FontId::proportional(size)
            },
            color: TEXT,
            ..Default::default()
        };
        body.append(&BBCodeParser::chat().parse(source), format, revealed);
        body
    }

    fn append(&mut self, nodes: &[Node], parent: TextFormat, revealed: bool) {
        use Node::*;
        for node in nodes {
            let mut fmt = parent.clone();
            let children = match node {
                Bold(c) => {
                    fmt.font_id.family = make_bold(&fmt.font_id.family);
                    c
                }
                Italic(c) | Shaky(c) => {
                    fmt.font_id.family = make_italic(&fmt.font_id.family);
                    c
                }
                Underline(c) => {
                    fmt.underline = Stroke::new(1.0_f32, fmt.color);
                    c
                }
                Strikethrough(c) => {
                    fmt.strikethrough = Stroke::new(1.0_f32, fmt.color);
                    c
                }
                Sub(c) | Sup(c) => {
                    fmt.font_id.size = (fmt.font_id.size * 0.78).max(11.0);
                    fmt.valign = if matches!(node, Sup(_)) {
                        egui::Align::TOP
                    } else {
                        egui::Align::BOTTOM
                    };
                    c
                }
                Big(c) => {
                    fmt.font_id.size = (fmt.font_id.size * 1.25).min(24.0);
                    c
                }
                Small(c) => {
                    fmt.font_id.size = (fmt.font_id.size * 0.82).max(12.0);
                    c
                }
                Heading(c) => {
                    fmt.font_id.size = (fmt.font_id.size * 1.3).min(24.0);
                    fmt.font_id.family = make_bold(&fmt.font_id.family);
                    fmt.color = SKY;
                    if !self.job.text.is_empty() && !self.job.text.ends_with('\n') {
                        self.job.append("\n", 0.0, parent.clone());
                    }
                    self.append(c, fmt, revealed);
                    self.job.append("\n", 0.0, parent.clone());
                    continue;
                }
                Quote(c) | Indent(c) | Center(c) | Right(c) => {
                    if matches!(node, Quote(_)) {
                        fmt.background = Color32::from_rgb(28, 45, 74);
                    }
                    c
                }
                Hr => {
                    if !self.job.text.is_empty() && !self.job.text.ends_with('\n') {
                        self.job.append("\n", 0.0, parent.clone());
                    }
                    let mut rule = parent.clone();
                    rule.color = Color32::from_rgb(80, 108, 146);
                    self.job.append("────────────\n", 0.0, rule);
                    continue;
                }
                Collapse { title, children } => {
                    if !self.job.text.is_empty() && !self.job.text.ends_with('\n') {
                        self.job.append("\n", 0.0, parent.clone());
                    }
                    let mut header = parent.clone();
                    header.font_id.family = make_bold(&header.font_id.family);
                    header.color = SKY;
                    let label = if title.is_empty() { "Section" } else { title };
                    self.job.append(&format!("▸ {label}\n"), 0.0, header);
                    self.append(children, fmt, revealed);
                    if !self.job.text.ends_with('\n') {
                        self.job.append("\n", 0.0, parent.clone());
                    }
                    continue;
                }
                Color { color, children } => {
                    let (r, g, b) = color.rgb(true);
                    fmt.color = Color32::from_rgb(r, g, b);
                    children
                }
                Spoiler(c) => {
                    self.spoiler = true;
                    fmt.background = Color32::from_rgb(46, 69, 103);
                    if !revealed {
                        fmt.color = SKY;
                        self.job.append(" Tap to reveal ", 0.0, fmt);
                        continue;
                    }
                    c
                }
                _ => {
                    match node {
                        Text(s) | VisualiserCompare { summary: s, .. } => {
                            self.job.append(s, 0.0, fmt);
                        }
                        User(name) | Icon(name) => {
                            let section = self.job.sections.len() as u32;
                            self.links.push((section, Link::User(name.clone())));
                            fmt.color = SKY;
                            fmt.font_id.family = make_bold(&fmt.font_id.family);
                            self.job.append(name, 0.0, fmt);
                        }
                        Channel { id, title } => {
                            let section = self.job.sections.len() as u32;
                            self.links.push((
                                section,
                                Link::Channel {
                                    id: id.clone(),
                                    title: title.clone(),
                                },
                            ));
                            fmt.color = SKY;
                            fmt.font_id.family = make_bold(&fmt.font_id.family);
                            self.job.append(title, 0.0, fmt);
                        }
                        Url { href, label, .. } => {
                            let section = self.job.sections.len() as u32;
                            self.links.push((section, Link::Url(href.clone())));
                            fmt.color = SKY;
                            fmt.underline = Stroke::new(1.0_f32, SKY);
                            let display = if label.is_empty() { href } else { label };
                            self.job.append(display, 0.0, fmt);
                        }
                        InlineImage { alt, .. } => {
                            fmt.color = Color32::from_rgb(162, 184, 213);
                            let text = if alt.is_empty() {
                                "[Image]".to_owned()
                            } else {
                                format!("[Image: {alt}]")
                            };
                            self.job.append(&text, 0.0, fmt);
                        }
                        EIcon(s) => {
                            // Store the section, not a byte index. Each cell travels with
                            // its glyph through Unicode text, wrapping and line breaks.
                            self.icons.push((self.job.sections.len() as u32, s.clone()));
                            fmt = TextFormat {
                                font_id: FontId::new(40.0, FontFamily::Name("emoji".into())),
                                color: Color32::TRANSPARENT,
                                line_height: Some(44.0),
                                ..Default::default()
                            };
                            self.job.append("👋", 0.0, fmt);
                        }
                        _ => {}
                    }
                    continue;
                }
            };
            self.append(children, fmt, revealed);
        }
    }

    pub fn link_for_section(&self, section: u32) -> Option<&Link> {
        self.links
            .iter()
            .find(|(idx, _)| *idx == section)
            .map(|(_, link)| link)
    }
}

fn make_bold(family: &FontFamily) -> FontFamily {
    if *family == FontFamily::Name("italic".into()) {
        FontFamily::Name("bold-italic".into())
    } else if *family == FontFamily::Proportional {
        FontFamily::Name("bold".into())
    } else {
        family.clone()
    }
}

fn make_italic(family: &FontFamily) -> FontFamily {
    if *family == FontFamily::Name("bold".into()) {
        FontFamily::Name("bold-italic".into())
    } else if *family == FontFamily::Proportional {
        FontFamily::Name("italic".into())
    } else {
        family.clone()
    }
}

/// Paints a parsed BBCode body with inline animated eicons, clickable links, and spoilers.
/// Returns `(clicked_link, spoiler_toggled)`.
pub fn paint_body(
    ui: &mut Ui,
    body: &Body,
    mut media: Option<&mut crate::media::Media>,
    offline_wave: bool,
) -> (Option<Link>, bool) {
    let mut job = body.job.clone();
    job.wrap.max_width = ui.available_width().max(1.0);
    job.wrap.break_anywhere = false;
    let galley = ui.fonts(|f| f.layout_job(job));
    let sense = if body.spoiler || !body.links.is_empty() || !body.icons.is_empty() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
    if ui.is_rect_visible(rect) {
        ui.painter().galley(rect.min, galley.clone(), TEXT);
        if !body.icons.is_empty() {
            let mut icons = body.icons.iter().peekable();
            for row in &galley.rows {
                for glyph in &row.glyphs {
                    let Some((section, name)) = icons.peek() else {
                        break;
                    };
                    if glyph.section_index != *section {
                        continue;
                    }
                    icons.next();
                    let side = glyph.advance_width.min(row.height());
                    let center = rect.min
                        + vec2(glyph.pos.x + glyph.advance_width / 2.0, row.rect.center().y);
                    let cell = Rect::from_center_size(center, vec2(side, side));
                    if !ui.is_rect_visible(cell) {
                        continue;
                    }
                    if let Some(cache) = media.as_deref_mut() {
                        if cache.eicon(ui, name, cell) {
                            continue;
                        }
                    } else if offline_wave && name.eq_ignore_ascii_case("wave") {
                        wave(ui, cell);
                        continue;
                    }
                    crate::eicons::placeholder(ui, cell, name);
                }
            }
        }
    }
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let local = pos - rect.min;
            for row in &galley.rows {
                if local.y < row.rect.top() - 4.0 || local.y > row.rect.bottom() + 4.0 {
                    continue;
                }
                for glyph in &row.glyphs {
                    if local.x >= glyph.pos.x - 4.0
                        && local.x <= glyph.pos.x + glyph.advance_width + 4.0
                    {
                        if let Some((_, name)) = body
                            .icons
                            .iter()
                            .find(|(section, _)| *section == glyph.section_index)
                        {
                            return (Some(Link::Eicon(name.clone())), false);
                        }
                        if let Some(link) = body.link_for_section(glyph.section_index) {
                            return (Some(link.clone()), false);
                        }
                    }
                }
            }
        }
        if body.spoiler {
            return (None, true);
        }
    }
    (None, false)
}

fn wave(ui: &Ui, rect: Rect) {
    let hand = ui.painter().layout_no_wrap(
        "👋".into(),
        FontId::new(29.0, FontFamily::Name("emoji".into())),
        Color32::from_rgb(255, 209, 103),
    );
    let angle = (ui.input(|i| i.time) * 6.0).sin() as f32 * 0.32;
    let pivot = vec2(hand.size().x * 0.5, hand.size().y * 0.85);
    let origin =
        rect.center() - hand.size() * 0.5 + pivot - egui::emath::Rot2::from_angle(angle) * pivot;
    ui.painter()
        .add(egui::epaint::TextShape::new(origin, hand, TEXT).with_angle(angle));
    ui.ctx().request_repaint_after(Duration::from_millis(50));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_styles_and_unicode_icon_section() {
        let body = Body::parse("á[b][i]hi[/i][/b][eicon]wave[/eicon]", false);
        assert_eq!(body.job.text, "áhi👋");
        assert_eq!(body.icons, [(2, "wave".into())]);
        let fmt = &body.job.sections[1].format;
        assert_eq!(fmt.font_id.family, FontFamily::Name("bold-italic".into()));
    }

    #[test]
    fn spoilers_hide_their_entire_contents() {
        let source = "[spoiler]secret [eicon]wave[/eicon][/spoiler]";
        let body = Body::parse(source, false);
        assert!(body.spoiler && body.icons.is_empty());
        assert!(!body.job.text.contains("secret"));
        assert_eq!(Body::parse(source, true).job.text, "secret 👋");
    }

    #[test]
    fn chat_and_standard_bodies_record_clickable_links() {
        let body = Body::parse(
            "See [url=https://example.com]site[/url] by [user]Alice[/user] in [session=Lounge]adh-1[/session]",
            true,
        );
        assert_eq!(body.links.len(), 3);
        assert!(matches!(body.links[0].1, Link::Url(ref u) if u == "https://example.com"));
        assert!(matches!(body.links[1].1, Link::User(ref u) if u == "Alice"));
        assert!(
            matches!(body.links[2].1, Link::Channel { ref id, ref title } if id == "adh-1" && title == "Lounge")
        );
    }
}
