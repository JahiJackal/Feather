//! WYSIWYG toolbar state and inline style toggles. The draft is the source
//! of truth, including empty pairs waiting for their first typed character.
use super::{selection, view, Action};
use crate::bbcode_select::StyleTags;
use egui::text::{CCursor, CCursorRange};
use egui::{Context, Id, TextBuffer, TextEdit};
use fchat_bbcode::SourceTag;
use std::ops::Range;

struct Run {
    bytes: Range<usize>,
    stack: Vec<usize>,
    selected: bool,
}

struct Document {
    tags: Vec<SourceTag>,
    runs: Vec<Run>,
    active: StyleTags,
}

fn text_only(tag: &SourceTag) -> bool {
    matches!(
        tag.name.as_str(),
        "noparse" | "icon" | "eicon" | "user" | "url" | "channel" | "session"
    )
}

impl Document {
    fn read(ctx: &Context, id: Id, draft: &str) -> Self {
        let range = selection::selection(ctx, id, draft);
        let mut start = draft.byte_index_from_char_index(range.start);
        let mut end = draft.byte_index_from_char_index(range.end);
        let tags = selection::parser(ctx, id).source_tags(draft);
        let mut events = Vec::new();
        for (i, tag) in tags.iter().enumerate() {
            if tag.close.is_empty() {
                continue;
            }
            // Treat a fully selected link, icon or literal block as a unit.
            // New formatting has to surround it, never enter its raw body.
            if start < end && start <= tag.open.end && end >= tag.close.start && text_only(tag) {
                start = start.min(tag.open.start);
                end = end.max(tag.close.end);
                continue;
            }
            events.push((tag.open.start, i, true));
            events.push((tag.close.start, i, false));
        }
        events.sort_by_key(|e| e.0);
        let mut runs = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        let mut active: Option<StyleTags> = None;
        let mut pos = 0;
        for (next, index, opening) in
            events
                .into_iter()
                .chain(std::iter::once((draft.len(), tags.len(), false)))
        {
            // A caret exactly between adjacent tags has its own insertion style.
            let mut push = |bytes: Range<usize>, selected: bool| {
                if selected {
                    let style = stack
                        .iter()
                        .fold(view::Style::default(), |s, &i| s.inside(&tags[i], draft))
                        .text
                        .tags;
                    if let Some(common) = &mut active {
                        common.bold &= style.bold;
                        common.italic &= style.italic;
                        common.underline &= style.underline;
                        common.strikethrough &= style.strikethrough;
                        if common.color != style.color {
                            common.color = None;
                        }
                    } else {
                        active = Some(style);
                    }
                }
                runs.push(Run {
                    bytes,
                    stack: stack.clone(),
                    selected,
                });
            };
            let left = start.clamp(pos, next);
            let right = end.clamp(pos, next);
            if pos < left {
                push(pos..left, false);
            }
            if left < right || (start == end && (pos..=next).contains(&start)) {
                push(left..right, true);
            } else if pos == next
                && stack
                    .last()
                    .is_some_and(|&i| tags[i].open.end == pos && tags[i].close.start == pos)
            {
                // Preserve unrelated empty tags and metadata verbatim.
                push(pos..pos, false);
            }
            if right < next {
                push(right..next, false);
            }
            if index == tags.len() {
                break;
            }
            if opening {
                stack.push(index);
                pos = tags[index].open.end;
            } else {
                stack.pop();
                pos = tags[index].close.end;
            }
        }
        Self {
            tags,
            runs,
            active: active.unwrap_or_default(),
        }
    }
}

pub(super) fn active(ctx: &Context, id: Id, draft: &str) -> StyleTags {
    if view::mode(ctx) != view::Mode::Wysiwyg || !draft.contains('[') {
        return StyleTags::default();
    }
    Document::read(ctx, id, draft).active
}

pub(super) fn apply(ctx: &Context, id: Id, draft: &mut String, action: Action) -> Option<bool> {
    if view::mode(ctx) != view::Mode::Wysiwyg {
        return None;
    }
    let name = match action {
        Action::Wrap("[b]", _) => "b",
        Action::Wrap("[i]", _) => "i",
        Action::Wrap("[u]", _) => "u",
        Action::Wrap("[s]", _) => "s",
        Action::Color(_) | Action::DefaultColor => "color",
        _ => return None,
    };
    let doc = Document::read(ctx, id, draft);
    if let Action::Color(color) = action {
        if doc.active.color == Some(color) {
            ctx.memory_mut(|m| m.request_focus(id));
            return Some(false);
        }
    }
    let remove = match name {
        "b" => doc.active.bold,
        "i" => doc.active.italic,
        "u" => doc.active.underline,
        "s" => doc.active.strikethrough,
        _ => action == Action::DefaultColor,
    };
    let open = match action {
        Action::Color(c) => format!("[color={}]", c.as_str()),
        _ => format!("[{name}]"),
    };
    let close = format!("[/{name}]");
    let new = doc.tags.len();
    let mut output = String::new();
    let mut previous: Vec<usize> = Vec::new();
    let mut first = None;
    let mut last = 0;
    // Transition between stacks at text boundaries. Closing inner styles
    // first keeps nested tags balanced when an outer style is switched off.
    for mut run in doc.runs.into_iter().chain(std::iter::once(Run {
        bytes: 0..0,
        stack: vec![],
        selected: false,
    })) {
        if run.selected {
            let mut found = false;
            for &i in &run.stack {
                let tag = &doc.tags[i];
                // Don't insert literal markup in a raw body or split a tag
                // carrying a hidden payload (such as a ping or comparison).
                if text_only(tag)
                    || draft[tag.close.clone()].contains('=')
                    || (tag.name == "i"
                        && draft[tag.open.clone()].contains('=')
                        && !view::Style::default().inside(tag, draft).text.tags.shaky)
                {
                    return Some(false);
                }
            }
            run.stack.retain(|&i| {
                let tag = &doc.tags[i];
                if tag.name != name {
                    return true;
                }
                let style = view::Style::default().inside(tag, draft).text.tags;
                if style.shaky || (name == "color" && style.color.is_none()) {
                    return true;
                }
                found = true;
                !remove && name != "color"
            });
            if !remove && (!found || name == "color") {
                run.stack.push(new);
            }
        }
        let common = previous
            .iter()
            .zip(&run.stack)
            .take_while(|(a, b)| a == b)
            .count();
        for &i in previous[common..].iter().rev() {
            output.push_str(if i == new {
                &close
            } else {
                &draft[doc.tags[i].close.clone()]
            });
        }
        for &i in &run.stack[common..] {
            output.push_str(if i == new {
                &open
            } else {
                &draft[doc.tags[i].open.clone()]
            });
        }
        if run.selected {
            first.get_or_insert(output.len());
        }
        output.push_str(&draft[run.bytes]);
        if run.selected {
            last = output.len();
        }
        previous = run.stack;
    }
    let Some(first) = first else {
        return Some(false);
    };
    let start = CCursor::new(output[..first].chars().count());
    let end = CCursor::new(output[..last].chars().count());
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    let reversed = state.cursor.char_range().is_some_and(|r| !r.is_sorted());
    state.cursor.set_char_range(Some(if reversed {
        CCursorRange::two(end, start)
    } else {
        CCursorRange::two(start, end)
    }));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
    ctx.request_repaint();
    let changed = output != *draft;
    *draft = output;
    Some(changed)
}
