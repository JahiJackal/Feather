use super::ChatSession;
use fchat_bbcode::{BBCodeNode, BBCodeParser};

impl ChatSession {
    /// Count submitted eicons once, regardless of how they entered the draft.
    /// The caller saves the updated character settings.
    pub fn record_eicons(&mut self, text: &str) -> bool {
        if !text.contains('[') || !text.to_ascii_lowercase().contains("[eicon]") {
            return false;
        }
        let usage = &mut self.char_settings.eicon_usage;
        let mut changed = false;
        let mut pending = BBCodeParser::chat().parse(text);
        pending.reverse();
        while let Some(node) = pending.pop() {
            use BBCodeNode::*;
            match node {
                EIcon(name) => {
                    let count = usage
                        .iter()
                        .position(|(n, _)| n.eq_ignore_ascii_case(&name))
                        .map_or(1, |i| usage.remove(i).1.saturating_add(1));
                    let rank = usage.partition_point(|(_, n)| *n > count);
                    usage.insert(rank, (name, count));
                    changed = true;
                }
                Bold(children)
                | Italic(children)
                | Underline(children)
                | Strikethrough(children)
                | Sub(children)
                | Sup(children)
                | Spoiler(children)
                | Color { children, .. }
                | Big(children)
                | Small(children)
                | Heading(children)
                | Quote(children)
                | Center(children)
                | Right(children)
                | Indent(children)
                | Collapse { children, .. } => {
                    pending.extend(children.into_iter().rev());
                }
                _ => {}
            }
        }
        changed
    }
}
