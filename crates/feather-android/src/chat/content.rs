use super::{paint_body, Body, LogMessageType, Message, MessageAction, Ui};
use crate::media::Media;
use fchat_bbcode::mosaic::Mosaic;

pub(super) enum Block {
    Text(Body),
    Tiles(String),
}

/// Split at explicit line boundaries, never at a soft wrap. Keep markup around a
/// run intact if splitting could expose a hidden spoiler or change a link.
pub(super) fn blocks(source: &str, action: bool, revealed: bool) -> Vec<Block> {
    let text = |s: &str| {
        Block::Text(if action {
            Body::parse_action(s, revealed)
        } else {
            Body::parse(s, revealed)
        })
    };
    let lower = source.to_ascii_lowercase();
    if !lower.contains("[eicon]") || lower.contains("[spoiler") || lower.contains("[url") {
        return vec![text(source)];
    }
    let lines: Vec<_> = source.lines().collect();
    let mut result = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < lines.len() {
        let candidate = |s: &str| {
            s.trim_start()
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("[eicon]"))
        };
        if !candidate(lines[i]) {
            i += 1;
            continue;
        }
        let top = i;
        while i < lines.len() && candidate(lines[i]) {
            i += 1;
        }
        let group = lines[top..i].join("\n");
        if let Some(m) = Mosaic::parse(&group) {
            if top > start {
                result.push(text(&lines[start..top].join("\n")));
            }
            result.push(Block::Tiles(m.bbcode()));
            start = i;
        }
    }
    if start == 0 {
        return vec![text(source)];
    }
    if start < lines.len() {
        result.push(text(&lines[start..].join("\n")));
    }
    result
}

impl Message {
    pub(super) fn content(
        &mut self,
        ui: &mut Ui,
        mut media: Option<&mut Media>,
        embeds: bool,
    ) -> MessageAction {
        let mut action = MessageAction::None;
        let mut toggle = false;
        let mut next_card = 0;
        for block in &mut self.blocks {
            match block {
                Block::Tiles(code) => {
                    if let (Some(cache), Some(mosaic)) = (media.as_deref_mut(), Mosaic::parse(code))
                    {
                        let w = mosaic.rows.iter().map(Vec::len).max().unwrap_or(1).max(1) as f32;
                        let side = (ui.available_width() / w).min(64.);
                        let size = egui::vec2(side * w, side * mosaic.rows.len() as f32);
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        crate::eicons::paint_mosaic(ui, cache, &mosaic, rect);
                        if response.clicked() {
                            action = MessageAction::Mosaic(code.clone());
                        }
                    }
                }
                Block::Text(body) => {
                    let offline = media.is_none();
                    let (link, clicked) = paint_body(ui, body, media.as_deref_mut(), offline);
                    if let Some(link) = link {
                        action = MessageAction::Link(link);
                    }
                    toggle |= clicked;
                    if let (true, Some(cache)) = (embeds, media.as_deref_mut()) {
                        if let Some(url) = crate::media::embeds::cards(
                            ui,
                            cache,
                            body,
                            &mut self.collapsed,
                            &mut next_card,
                        ) {
                            action = MessageAction::Image(url);
                        }
                    }
                }
            }
        }
        if toggle {
            self.revealed = !self.revealed;
            self.blocks = blocks(
                &self.source,
                self.kind == LogMessageType::Action,
                self.revealed,
            );
            self.collapsed = 0;
            ui.ctx().request_repaint();
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_rows_form_a_mosaic_but_never_escape_a_spoiler_or_link() {
        let tiles = "[eicon]top[/eicon]\n[eicon]bottom[/eicon]";
        let source = format!("caption\n{tiles}\n🪶");
        assert!(
            matches!(blocks(&source, false, false).as_slice(), [Block::Text(_), Block::Tiles(code), Block::Text(_)] if code == tiles)
        );
        for wrapped in [
            format!("[spoiler]\n{tiles}\n[/spoiler]"),
            format!("[url=https://example.org]\n{tiles}\n[/url]"),
            format!("text {tiles}"),
        ] {
            assert!(matches!(
                blocks(&wrapped, false, false).as_slice(),
                [Block::Text(_)]
            ));
        }
    }
}
