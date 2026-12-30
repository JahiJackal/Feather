use super::view::{mode, Mode};
use egui::text::{CCursor, CCursorRange};
use egui::{Context, Id, TextBuffer, TextEdit};

/// Returns true if a pasted string is a single valid URL (`http(s)://`, `ftp(s)://`, `irc://`).
pub fn is_pasteable_url(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) || trimmed.contains('"') {
        return false;
    }
    let low = trimmed.to_ascii_lowercase();
    let after = if let Some(r) = low.strip_prefix("https://") {
        r
    } else if let Some(r) = low.strip_prefix("http://") {
        r
    } else if let Some(r) = low.strip_prefix("ftps://") {
        r
    } else if let Some(r) = low.strip_prefix("ftp://") {
        r
    } else if let Some(r) = low.strip_prefix("irc://") {
        r
    } else {
        return false;
    };
    let host = after.split('/').next().unwrap_or("");
    host.contains('.') && !host.starts_with('.') && !host.ends_with('.')
}

pub(super) fn selection(ctx: &Context, id: Id, draft: &str) -> std::ops::Range<usize> {
    let len = draft.chars().count();
    let Some(range) = TextEdit::load_state(ctx, id).and_then(|s| s.cursor.char_range()) else {
        return len..len;
    };
    let a = range.primary.index.min(len);
    let b = range.secondary.index.min(len);
    a.min(b)..a.max(b)
}

pub(super) fn parser(ctx: &Context, id: Id) -> fchat_bbcode::BBCodeParser {
    ctx.data(|d| d.get_temp(id.with("bbcode_parser")))
        .unwrap_or_default()
}

/// Leave any delimiters whose partner is outside the selection in place.
/// For instance, italicizing the end of a bold run and the next word
/// should produce two italic runs, never crossed tags.
pub(super) fn format_range(
    ctx: &Context,
    id: Id,
    buf: &str,
    range: std::ops::Range<usize>,
    open: &str,
    close: &str,
) -> String {
    let mut start = buf.byte_index_from_char_index(range.start);
    let end = buf.byte_index_from_char_index(range.end);
    let mut boundaries = Vec::new();
    for pair in parser(ctx, id).source_tags(buf) {
        if pair.is_unclosed()
            || pair.is_self_closing()
            || (start <= pair.open.start && pair.close.end <= end)
        {
            continue;
        }
        for span in [pair.open, pair.close] {
            if start <= span.start && span.end <= end {
                boundaries.push(span);
            }
        }
    }
    boundaries.sort_by_key(|s| s.start);
    let mut result = String::new();
    for span in boundaries.into_iter().chain(std::iter::once(end..end)) {
        if span.start > start {
            result.push_str(open);
            result.push_str(&buf[start..span.start]);
            result.push_str(close);
        }
        start = span.end;
        result.push_str(&buf[span]);
    }
    result
}

pub(super) fn delete(ctx: &Context, id: Id, draft: &mut String, range: std::ops::Range<usize>) {
    if mode(ctx) == Mode::Wysiwyg && !range.is_empty() {
        super::editing::Buffer {
            draft,
            parser: &parser(ctx, id),
            rich: true,
            caret: None,
        }
        .delete_char_range(range);
    } else {
        draft.delete_char_range(range);
    }
}

pub(super) fn replace(
    ctx: &Context,
    id: Id,
    draft: &mut String,
    text: &str,
    caret: usize,
    focus: bool,
) {
    replace_inner(ctx, id, draft, text, caret, focus, false);
}

fn replace_inner(
    ctx: &Context,
    id: Id,
    draft: &mut String,
    text: &str,
    caret: usize,
    focus: bool,
    wrapped: bool,
) {
    let range = selection(ctx, id, draft);
    let start = range.start;
    if wrapped {
        draft.delete_char_range(range);
    } else {
        delete(ctx, id, draft, range);
    }
    draft.insert_text(text, start);
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::new(start + caret))));
    TextEdit::store_state(ctx, id, state);
    if focus {
        ctx.memory_mut(|m| m.request_focus(id));
    }
}

/// Intercepts `Ctrl+V` paste of a URL inside a focused BBCode `TextEdit` and wraps it in
/// `[url=<url>]<selected>[/url]` (holding Shift pastes the raw URL instead, matching Horizon).
pub fn intercept_bbcode_url_paste(
    ctx: &egui::Context,
    text_edit_id: egui::Id,
    buf: &mut String,
) -> bool {
    if !ctx.memory(|m| m.has_focus(text_edit_id)) {
        return false;
    }
    let shift_held = ctx.input(|i| i.modifiers.shift);
    if shift_held {
        return false;
    }

    // Peek for a paste event containing a single URL
    let pasted_url: Option<String> = ctx.input(|i| {
        i.events.iter().find_map(|ev| match ev {
            egui::Event::Paste(text) if is_pasteable_url(text) => Some(text.trim().to_string()),
            _ => None,
        })
    });
    let Some(raw_url) = pasted_url else {
        return false;
    };

    let range = selection(ctx, text_edit_id, buf);
    if mode(ctx) == Mode::Wysiwyg
        && range.is_empty()
        && buf
            .char_range(range.start.saturating_sub(5)..range.start)
            .eq_ignore_ascii_case("[url]")
    {
        return false;
    }
    if range.is_empty()
        && buf
            .char_range(range.start.saturating_sub(5)..range.start)
            .eq_ignore_ascii_case("[url=")
    {
        return false;
    }

    // Consume the Paste event so egui doesn't also insert the raw URL
    ctx.input_mut(|i| {
        i.events.retain(|ev| !matches!(ev, egui::Event::Paste(_)));
    });

    let escaped = raw_url.replace('[', "%5B").replace(']', "%5D");
    if range.is_empty() && mode(ctx) == Mode::Wysiwyg {
        let link = format!("[url]{escaped}[/url]");
        replace(ctx, text_edit_id, buf, &link, link.chars().count(), true);
        return true;
    }
    wrap_selection_with_bbcode(
        ctx,
        text_edit_id,
        buf,
        &format!("[url={escaped}]"),
        "[/url]",
    );
    true
}

/// Insert a self-closing BBCode tag (e.g. `[hr]`) at the cursor, replacing any selection.
pub fn insert_bbcode(
    ctx: &egui::Context,
    text_edit_id: egui::Id,
    buf: &mut String,
    snippet: &str,
) {
    replace(ctx, text_edit_id, buf, snippet, snippet.chars().count(), true);
}

/// Wrap the current selection (or insert at cursor) inside a BBCode `TextEdit`,
/// placing the cursor cleanly between open/close tags if nothing was selected (or after close tag if wrapped).
pub fn wrap_selection_with_bbcode(
    ctx: &egui::Context,
    text_edit_id: egui::Id,
    buf: &mut String,
    open_tag: &str,
    close_tag: &str,
) {
    let range = selection(ctx, text_edit_id, buf);
    if mode(ctx) == Mode::Wysiwyg {
        // A second press at the end of a run exits formatting without
        // requiring the author to navigate through invisible brackets.
        if range.is_empty()
            && !close_tag.is_empty()
            && buf
                .char_range(range.end..range.end + close_tag.len())
                .eq_ignore_ascii_case(close_tag)
        {
            let mut state = TextEdit::load_state(ctx, text_edit_id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(
                    range.end + close_tag.len(),
                ))));
            state.store(ctx, text_edit_id);
            ctx.memory_mut(|m| m.request_focus(text_edit_id));
            return;
        }
        if range.is_empty() && open_tag == "[url=]" {
            replace(ctx, text_edit_id, buf, "[url][/url]", 5, true);
            return;
        }
    }
    let selected = buf.char_range(range.clone());
    let replacement = if mode(ctx) == Mode::Wysiwyg && !range.is_empty() {
        format_range(ctx, text_edit_id, buf, range, open_tag, close_tag)
    } else {
        format!("{open_tag}{selected}{close_tag}")
    };
    let caret = if open_tag.ends_with("=]") && !selected.is_empty() {
        replacement
            .find(open_tag)
            .map_or(0, |i| replacement[..i].chars().count())
            + open_tag.chars().count()
            - 1
    } else if open_tag.ends_with("=]") && open_tag != "[url=]" && selected.is_empty() {
        open_tag.chars().count() - 1
    } else if selected.is_empty() {
        open_tag.chars().count()
    } else {
        replacement.chars().count()
    };
    replace_inner(ctx, text_edit_id, buf, &replacement, caret, true, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasting_url_wraps_unicode_selection_once() {
        let ctx = Context::default();
        let id = Id::new("url");
        let mut draft = String::from("🌙猫");
        let input = egui::RawInput {
            events: vec![egui::Event::Paste("https://example.org/[a]".into())],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            ctx.memory_mut(|m| m.request_focus(id));
            let mut state = egui::text_edit::TextEditState::default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(1), CCursor::new(2))));
            TextEdit::store_state(ctx, id, state);
            assert!(intercept_bbcode_url_paste(ctx, id, &mut draft));
            assert!(!intercept_bbcode_url_paste(ctx, id, &mut draft));
        });
        assert_eq!(draft, "🌙[url=https://example.org/%5Ba%5D]猫[/url]");
    }
}
