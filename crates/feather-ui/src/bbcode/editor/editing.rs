//! Source-aware editing for the hidden-tag view.
use super::view::{content, Content};
use egui::text::{CCursor, CCursorRange};
use egui::{text_edit::TextEditOutput, TextBuffer};
use fchat_bbcode::BBCodeParser;
use std::ops::Range;

pub(super) struct Buffer<'a> {
    pub draft: &'a mut String,
    pub parser: &'a BBCodeParser,
    pub rich: bool,
    pub caret: Option<usize>,
}

struct Pair {
    open: Range<usize>,
    close: Range<usize>,
    atomic: bool,
}

fn pairs(text: &str, parser: &BBCodeParser, caret: Option<usize>) -> Vec<Pair> {
    if !text.contains('[') {
        return Vec::new();
    }
    let caret = caret.map(|n| text.char_indices().nth(n).map_or(text.len(), |(i, _)| i));
    let mut offsets = vec![0; text.len() + 1];
    for (n, (i, _)) in text.char_indices().enumerate() {
        offsets[i] = n;
    }
    offsets[text.len()] = text.chars().count();
    let mut result = Vec::new();
    for tag in parser.source_tags(text) {
        if tag.is_unclosed() {
            continue;
        }
        let open = offsets[tag.open.start]..offsets[tag.open.end];
        if tag.is_self_closing() {
            result.push(Pair {
                open: open.clone(),
                close: open.end..open.end,
                atomic: true,
            });
            continue;
        }
        let close = offsets[tag.close.start]..offsets[tag.close.end];
        match content(text, &tag, caret) {
            Content::Widget => result.push(Pair {
                open: open.start..close.end,
                close: close.end..close.end,
                atomic: true,
            }),
            Content::Address(param) | Content::CollapseTitle(param) => {
                result.push(Pair {
                    open: open.start..offsets[param],
                    close: open.end - 1..open.end,
                    atomic: false,
                });
                result.push(Pair {
                    open: open.end..open.end,
                    close,
                    atomic: false,
                });
            }
            Content::Text => result.push(Pair {
                atomic: open.end == close.start,
                open,
                close,
            }),
        }
    }
    result
}

pub(super) fn snap(
    output: &mut TextEditOutput,
    before: Option<CCursorRange>,
    draft: &str,
    parser: &BBCodeParser,
) {
    let Some(mut range) = output.state.cursor.char_range() else {
        return;
    };
    let caret = before
        .filter(|r| r.primary.index == r.secondary.index)
        .map(|r| r.primary.index);
    let tags = pairs(draft, parser, caret);
    let old = range;
    for cursor in [&mut range.primary, &mut range.secondary] {
        for tag in &tags {
            for span in [&tag.open, &tag.close] {
                if span.start < cursor.index && cursor.index < span.end {
                    cursor.index = if before.is_some_and(|r| r.primary.index > cursor.index) {
                        span.start
                    } else {
                        span.end
                    };
                }
            }
        }
    }
    if range != old {
        output.state.cursor.set_char_range(Some(range));
        output
            .state
            .clone()
            .store(&output.response.ctx, output.response.id);
        output.response.ctx.request_repaint();
    }
}

impl TextBuffer for Buffer<'_> {
    fn is_mutable(&self) -> bool {
        true
    }
    fn as_str(&self) -> &str {
        self.draft
    }
    fn insert_text(&mut self, text: &str, index: usize) -> usize {
        self.draft.insert_text(text, index)
    }
    fn delete_char_range(&mut self, range: Range<usize>) {
        self.delete_selected_ccursor_range([CCursor::new(range.start), CCursor::new(range.end)]);
    }
    fn replace_with(&mut self, text: &str) {
        self.draft.replace_with(text);
    }
    fn delete_selected_ccursor_range(&mut self, [min, max]: [CCursor; 2]) -> CCursor {
        if min.index == max.index {
            return min;
        }
        let mut start = min.index;
        let mut end = max.index.min(self.draft.chars().count());
        if start >= end {
            return min;
        }
        if !self.rich || !self.draft.contains('[') {
            self.draft.delete_char_range(start..end);
            return min;
        }
        let tags = pairs(self.draft, self.parser, self.caret);
        // Walk past invisible delimiters to the nearest visible character.
        if end == start + 1 {
            let back = self.caret == Some(end);
            loop {
                let Some(pair) = tags
                    .iter()
                    .find(|p| p.open.contains(&start) || p.close.contains(&start))
                else {
                    break;
                };
                if pair.atomic {
                    start = pair.open.start;
                    end = pair.close.end;
                    break;
                }
                let span = if pair.open.contains(&start) {
                    &pair.open
                } else {
                    &pair.close
                };
                if back {
                    if span.start == 0 {
                        return CCursor::new(0);
                    }
                    end = span.start;
                    start = end - 1;
                } else {
                    start = span.end;
                    end = start + 1;
                    if start >= self.draft.chars().count() {
                        return CCursor::new(start);
                    }
                }
            }
        }
        // Preserve the other half of a partially selected formatting pair.
        let mut keep = Vec::new();
        for tag in &tags {
            if start <= tag.open.start && end >= tag.close.end {
                continue;
            }
            for span in [&tag.open, &tag.close] {
                if start < span.end && end > span.start {
                    keep.push(start.max(span.start)..end.min(span.end));
                }
            }
        }
        keep.sort_by_key(|r| r.start);
        let retained: String = keep.into_iter().map(|r| self.draft.char_range(r)).collect();
        self.draft.delete_char_range(start..end);
        self.draft.insert_text(&retained, start);
        CCursor::new(start)
    }
}
