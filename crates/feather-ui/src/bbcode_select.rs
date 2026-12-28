//! Cross-span & eicon drag-selection with exact BBCode reconstruction for `render_bbcode`.

#[path = "bbcode/drag_selection.rs"]
mod drag_selection;
pub use drag_selection::finish_bbcode_selection;
use egui::{Galley, Pos2, Rect};
use fchat_bbcode::BBCodeColor;
use std::sync::Arc;

/// Active BBCode formatting tags around a text span (used to reconstruct exact BBCode on copy).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StyleTags {
    pub bold: bool,
    pub italic: bool,
    pub shaky: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub sub: bool,
    pub sup: bool,
    pub big: bool,
    pub small: bool,
    pub heading: bool,
    pub quote: bool,
    pub spoiler: bool,
    pub color: Option<BBCodeColor>,
}

impl StyleTags {
    fn open_tags(&self) -> String {
        let mut s = String::new();
        if self.quote {
            s.push_str("[quote]");
        }
        if self.spoiler {
            s.push_str("[spoiler]");
        }
        if self.heading {
            s.push_str("[heading]");
        }
        if let Some(c) = self.color {
            s.push_str(&format!("[color={}]", c.as_str()));
        }
        if self.big {
            s.push_str("[big]");
        }
        if self.small {
            s.push_str("[small]");
        }
        if self.sup {
            s.push_str("[sup]");
        }
        if self.sub {
            s.push_str("[sub]");
        }
        if self.bold {
            s.push_str("[b]");
        }
        if self.italic {
            s.push_str("[i]");
        }
        if self.shaky {
            s.push_str("[i=shaky]");
        }
        if self.underline {
            s.push_str("[u]");
        }
        if self.strikethrough {
            s.push_str("[s]");
        }
        s
    }

    fn close_tags(&self) -> String {
        let mut s = String::new();
        if self.strikethrough {
            s.push_str("[/s]");
        }
        if self.underline {
            s.push_str("[/u]");
        }
        if self.italic {
            s.push_str("[/i]");
        }
        if self.shaky {
            s.push_str("[/i]");
        }
        if self.bold {
            s.push_str("[/b]");
        }
        if self.sub {
            s.push_str("[/sub]");
        }
        if self.sup {
            s.push_str("[/sup]");
        }
        if self.small {
            s.push_str("[/small]");
        }
        if self.big {
            s.push_str("[/big]");
        }
        if self.color.is_some() {
            s.push_str("[/color]");
        }
        if self.heading {
            s.push_str("[/heading]");
        }
        if self.spoiler {
            s.push_str("[/spoiler]");
        }
        if self.quote {
            s.push_str("[/quote]");
        }
        s
    }
}

/// A single rendered unit inside a `render_bbcode` scope in reading order.
pub enum SelectableAtom {
    #[cfg_attr(not(test), allow(dead_code))]
    Text {
        rect: Rect,
        galley_pos: Pos2,
        galley: Option<Arc<Galley>>,
        text: String,
        tags: StyleTags,
    },
    /// Multi-style inline text run laid out in a single `LayoutJob` so closing tags like `[/b]`
    /// never force a line break while still preserving exact per-span BBCode on copy.
    RichText {
        rect: Rect,
        galley_pos: Pos2,
        galley: Option<Arc<Galley>>,
        text: String,
        spans: Vec<(usize, usize, StyleTags)>,
    },
    /// Non-splittable inline element (`[eicon]`, `[icon]`, `[user]`, `[url]`, `[session]`, `[hr]`).
    Atomic {
        rect: Rect,
        bbcode: String,
    },
    Newline,
}

impl SelectableAtom {
    fn char_len(&self) -> usize {
        match self {
            Self::Text { text, .. } | Self::RichText { text, .. } => text.chars().count(),
            Self::Atomic { .. } => 1,
            Self::Newline => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct SelPoint {
    atom: usize,
    offset: usize,
}

#[derive(Debug, Clone, Default)]
struct GlobalBBCodeSelection {
    scope_id: String,
    anchor: SelPoint,
    focus: SelPoint,
    dragging: bool,
    press_pos: Pos2,
    active: bool,
    cached_bbcode: String,
    cached_full_bbcode: String,
}

fn sel_state_id() -> egui::Id {
    egui::Id::new("fchat_rs_global_bbcode_selection")
}

/// Return the currently selected BBCode text if `scope_id` holds an active non-empty selection.
pub fn active_selection_bbcode(ctx: &egui::Context, scope_id: &str) -> Option<String> {
    ctx.data(|d| {
        let st = d.get_temp::<GlobalBBCodeSelection>(sel_state_id())?;
        if st.active && st.scope_id == scope_id && !st.cached_bbcode.is_empty() {
            Some(st.cached_bbcode)
        } else {
            None
        }
    })
}

/// Return the full reconstructed BBCode for `scope_id` (cached from the previous frame).
pub fn cached_full_bbcode(ctx: &egui::Context, scope_id: &str) -> Option<String> {
    ctx.data(|d| {
        let st = d.get_temp::<GlobalBBCodeSelection>(sel_state_id())?;
        if st.scope_id == scope_id && !st.cached_full_bbcode.is_empty() {
            Some(st.cached_full_bbcode)
        } else {
            None
        }
    })
}

fn char_slice(s: &str, start_ch: usize, end_ch: usize) -> &str {
    let mut start_b = s.len();
    let mut end_b = s.len();
    for (ci, (bi, _)) in s.char_indices().enumerate() {
        if ci == start_ch {
            start_b = bi;
        }
        if ci == end_ch {
            end_b = bi;
            break;
        }
    }
    if start_ch == 0 {
        start_b = 0;
    }
    if start_b > end_b {
        ""
    } else {
        &s[start_b..end_b]
    }
}

/// Reconstruct exact BBCode for the slice between `start` and `end`, coalescing adjacent
/// text spans with identical `StyleTags` so the output stays clean and minimal.
fn serialize_atoms_range(atoms: &[SelectableAtom], a: SelPoint, b: SelPoint) -> String {
    let (start, end) = if a <= b { (a, b) } else { (b, a) };
    if start == end || atoms.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    let mut pending_tags: Option<StyleTags> = None;
    let mut pending_text = String::new();

    let flush_text = |out: &mut String, pt: &mut Option<StyleTags>, buf: &mut String| {
        if !buf.is_empty() {
            if let Some(tags) = *pt {
                out.push_str(&tags.open_tags());
                out.push_str(buf);
                out.push_str(&tags.close_tags());
            } else {
                out.push_str(buf);
            }
            buf.clear();
        }
        *pt = None;
    };

    let last_atom = end.atom.min(atoms.len().saturating_sub(1));
    for (idx, atom) in atoms.iter().enumerate().take(last_atom + 1).skip(start.atom) {
        let local_start = if idx == start.atom { start.offset } else { 0 };
        let local_end = if idx == end.atom {
            end.offset.min(atom.char_len())
        } else {
            atom.char_len()
        };
        if local_start >= local_end {
            continue;
        }

        match atom {
            SelectableAtom::Text { text, tags, .. } => {
                let slice = char_slice(text, local_start, local_end);
                if slice.is_empty() {
                    continue;
                }
                if pending_tags == Some(*tags) {
                    pending_text.push_str(slice);
                } else {
                    flush_text(&mut out, &mut pending_tags, &mut pending_text);
                    pending_tags = Some(*tags);
                    pending_text.push_str(slice);
                }
            }
            SelectableAtom::RichText { text, spans, .. } => {
                for &(sp_start, sp_end, tags) in spans {
                    let s0 = sp_start.max(local_start);
                    let s1 = sp_end.min(local_end);
                    if s0 >= s1 {
                        continue;
                    }
                    let slice = char_slice(text, s0, s1);
                    if slice.is_empty() {
                        continue;
                    }
                    if pending_tags == Some(tags) {
                        pending_text.push_str(slice);
                    } else {
                        flush_text(&mut out, &mut pending_tags, &mut pending_text);
                        pending_tags = Some(tags);
                        pending_text.push_str(slice);
                    }
                }
            }
            SelectableAtom::Atomic { bbcode, .. } => {
                flush_text(&mut out, &mut pending_tags, &mut pending_text);
                out.push_str(bbcode);
            }
            SelectableAtom::Newline => {
                flush_text(&mut out, &mut pending_tags, &mut pending_text);
                out.push('\n');
            }
        }
    }
    flush_text(&mut out, &mut pending_tags, &mut pending_text);
    out
}

/// Reconstruct the complete BBCode of all recorded atoms in reading order.
pub fn serialize_all_atoms(atoms: &[SelectableAtom]) -> String {
    if atoms.is_empty() {
        return String::new();
    }
    let last = atoms.len() - 1;
    serialize_atoms_range(
        atoms,
        SelPoint { atom: 0, offset: 0 },
        SelPoint {
            atom: last,
            offset: atoms[last].char_len(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialize_mixed_bbcode_and_eicons_preserves_formatting() {
        let bold = StyleTags {
            bold: true,
            ..Default::default()
        };
        let red_italic = StyleTags {
            italic: true,
            color: Some(BBCodeColor::Red),
            ..Default::default()
        };

        let atoms = vec![
            SelectableAtom::Text {
                rect: Rect::NOTHING,
                galley_pos: Pos2::ZERO,
                galley: None,
                text: "Hello ".into(),
                tags: StyleTags::default(),
            },
            SelectableAtom::Text {
                rect: Rect::NOTHING,
                galley_pos: Pos2::ZERO,
                galley: None,
                text: "bold ".into(),
                tags: bold,
            },
            SelectableAtom::Text {
                rect: Rect::NOTHING,
                galley_pos: Pos2::ZERO,
                galley: None,
                text: "world".into(),
                tags: bold,
            },
            SelectableAtom::Atomic {
                rect: Rect::NOTHING,
                bbcode: "[eicon]party[/eicon]".into(),
            },
            SelectableAtom::Newline,
            SelectableAtom::Text {
                rect: Rect::NOTHING,
                galley_pos: Pos2::ZERO,
                galley: None,
                text: "fire!".into(),
                tags: red_italic,
            },
        ];

        // Full selection coalesces adjacent identical bold spans and keeps eicon + newline + color+italic
        let full = serialize_all_atoms(&atoms);
        assert_eq!(
            full,
            "Hello [b]bold world[/b][eicon]party[/eicon]\n[color=red][i]fire![/i][/color]"
        );

        // Partial slice starting mid-"Hello " through mid-"fire!"
        let partial = serialize_atoms_range(
            &atoms,
            SelPoint { atom: 0, offset: 3 },
            SelPoint { atom: 5, offset: 4 },
        );
        assert_eq!(
            partial,
            "lo [b]bold world[/b][eicon]party[/eicon]\n[color=red][i]fire[/i][/color]"
        );
    }
}

pub(crate) fn clear_selection(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<GlobalBBCodeSelection>(sel_state_id()));
}
