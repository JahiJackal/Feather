use super::{is_pasteable_url, selection, view};
use crate::spellcheck::{
    extract_checkable_words, is_word_correct, read_clipboard_text, suggest_corrections,
};
use egui::text::{CCursor, CCursorRange};
use egui::RichText;

fn char_idx_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// Attach a classic Cut / Copy / Paste / Select All + Spellcheck Suggestions right-click context
/// menu to a `TextEditOutput`. Returns whether the draft changed, any new dictionary entry,
/// and whether Paste found no text.
pub(super) fn attach_text_edit_context_menu(
    ctx: &egui::Context,
    output: &egui::text_edit::TextEditOutput,
    buf: &mut String,
    spellcheck_enabled: bool,
    custom_dict: &[String],
    mut save_mosaic: impl FnMut(String),
) -> (bool, Option<String>, bool) {
    let text_edit_id = output.response.id;
    let rclick_idx_key = text_edit_id.with("spellcheck_rclick_char_idx");

    // Capture the exact character index under the cursor on the frame the user right-clicks
    if output.response.secondary_clicked() {
        if let Some(click_pos) = ctx.input(|i| i.pointer.interact_pos()) {
            let local = click_pos - output.galley_pos;
            let ccursor = output.galley.cursor_from_pos(local);
            let char_idx = ccursor.ccursor.index.min(buf.chars().count());
            ctx.data_mut(|d| d.insert_temp(rclick_idx_key, char_idx));
        }
    }

    let mut changed = false;
    let mut paste_without_text = false;
    let mut new_word = None;

    output.response.context_menu(|ui| {
        ui.set_min_width(175.0);

        // 1. Spellcheck suggestions if the right-click landed on a misspelled word
        if spellcheck_enabled {
            let click_char: Option<usize> = ctx.data(|d| d.get_temp(rclick_idx_key));
            if let Some(cidx) = click_char {
                let clicked_word = extract_checkable_words(buf)
                    .into_iter()
                    .find(|sp| cidx >= sp.char_start && cidx <= sp.char_end);
                if let Some(span) = clicked_word {
                    let word = buf[span.byte_start..span.byte_end].to_string();
                    if !is_word_correct(&word, custom_dict) {
                        let suggestions = suggest_corrections(&word, 6);
                        if suggestions.is_empty() {
                            ui.label(
                                RichText::new("No spelling suggestions")
                                    .small()
                                    .family(crate::fonts::italic_font_family())
                                    .weak(),
                            );
                        } else {
                            for sug in suggestions {
                                if ui.button(RichText::new(&sug).strong()).clicked() {
                                    buf.replace_range(span.byte_start..span.byte_end, &sug);
                                    let new_char_pos = span.char_start + sug.chars().count();
                                    let mut state = egui::TextEdit::load_state(ctx, text_edit_id)
                                        .unwrap_or_default();
                                    state.cursor.set_char_range(Some(CCursorRange::one(
                                        CCursor::new(new_char_pos),
                                    )));
                                    state.store(ctx, text_edit_id);
                                    ctx.memory_mut(|m| m.request_focus(text_edit_id));
                                    changed = true;
                                    ui.close_menu();
                                }
                            }
                        }
                        if ui
                            .button(format!("+ Add \"{word}\" to dictionary"))
                            .clicked()
                        {
                            let norm = word.replace('\u{2019}', "'");
                            if !custom_dict.iter().any(|w| w.eq_ignore_ascii_case(&norm)) {
                                new_word = Some(norm);
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                    }
                }
            }
        }

        // 2. Classic Cut / Copy / Paste / Select All
        let total_chars = buf.chars().count();
        let sel_range = output.state.cursor.char_range().map(|r| {
            let a = r.primary.index.min(total_chars);
            let b = r.secondary.index.min(total_chars);
            (a.min(b), a.max(b))
        });
        let has_selection = sel_range.is_some_and(|(a, b)| b > a);
        if let Some((a, b)) = sel_range.filter(|(a, b)| b > a) {
            let selected = &buf[char_idx_to_byte(buf, a)..char_idx_to_byte(buf, b)];
            if let Some(code) = crate::chat::eicon_picker::save_mosaic_button(ui, selected) {
                save_mosaic(code);
            }
        }

        if ui
            .add_enabled(has_selection, egui::Button::new("Cut"))
            .clicked()
        {
            if let Some((a, b)) = sel_range {
                let ba = char_idx_to_byte(buf, a);
                let bb = char_idx_to_byte(buf, b);
                ctx.copy_text(buf[ba..bb].to_string());
                selection::delete(ctx, text_edit_id, buf, a..b);
                let mut state = egui::TextEdit::load_state(ctx, text_edit_id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(a))));
                state.store(ctx, text_edit_id);
                ctx.memory_mut(|m| m.request_focus(text_edit_id));
                changed = true;
            }
            ui.close_menu();
        }

        if ui
            .add_enabled(has_selection, egui::Button::new("Copy"))
            .clicked()
        {
            if let Some((a, b)) = sel_range {
                let ba = char_idx_to_byte(buf, a);
                let bb = char_idx_to_byte(buf, b);
                ctx.copy_text(buf[ba..bb].to_string());
            }
            ui.close_menu();
        }

        if ui.button("Paste").clicked() {
            if let Some(pasted) = read_clipboard_text() {
                let (a, b) = sel_range.unwrap_or_else(|| {
                    let fallback = ctx
                        .data(|d| d.get_temp::<usize>(rclick_idx_key))
                        .unwrap_or(total_chars)
                        .min(total_chars);
                    (fallback, fallback)
                });
                let ba = char_idx_to_byte(buf, a);
                let bb = char_idx_to_byte(buf, b);
                let rich = view::mode(ctx) == view::Mode::Wysiwyg;
                let link = is_pasteable_url(&pasted);
                let insertion = if link {
                    let trimmed = pasted.trim();
                    let selected_text = &buf[ba..bb];
                    if rich {
                        let escaped = trimmed.replace('[', "%5B").replace(']', "%5D");
                        if a == b {
                            format!("[url]{escaped}[/url]")
                        } else {
                            selection::format_range(
                                ctx,
                                text_edit_id,
                                buf,
                                a..b,
                                &format!("[url={escaped}]"),
                                "[/url]",
                            )
                        }
                    } else if selected_text.is_empty() {
                        format!("[url={trimmed}][/url]")
                    } else {
                        format!("[url={trimmed}]{selected_text}[/url]")
                    }
                } else {
                    pasted
                };
                let new_cursor = if !rich && insertion.ends_with("[/url]") && a == b {
                    a + insertion.chars().count() - "[/url]".len()
                } else {
                    a + insertion.chars().count()
                };
                if rich && !link {
                    selection::delete(ctx, text_edit_id, buf, a..b);
                    buf.insert_str(ba, &insertion);
                } else {
                    buf.replace_range(ba..bb, &insertion);
                }
                let mut state = egui::TextEdit::load_state(ctx, text_edit_id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(new_cursor))));
                state.store(ctx, text_edit_id);
                ctx.memory_mut(|m| m.request_focus(text_edit_id));
                changed = true;
            } else {
                paste_without_text = true;
            }
            ui.close_menu();
        }

        ui.separator();

        if ui
            .add_enabled(total_chars > 0, egui::Button::new("Select All"))
            .clicked()
        {
            let mut state = egui::TextEdit::load_state(ctx, text_edit_id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(total_chars),
            )));
            state.store(ctx, text_edit_id);
            ctx.memory_mut(|m| m.request_focus(text_edit_id));
            ui.close_menu();
        }
    });

    (changed, new_word, paste_without_text)
}
