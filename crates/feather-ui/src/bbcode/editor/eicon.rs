use crate::modals::{ActiveModal, ModalStates};
use egui::{Context, Id};
use fchat_core::ChatSession;

pub const STATUS_INPUT_ID: &str = "status_switcher_bbcode_input";
pub const AD_INPUT_ID: &str = "ad_center_bbcode_input";
pub const BBCODE_EDITOR_INPUT_ID: &str = "bbcode_editor_input";

pub fn chat_id(modals: &ModalStates, key: &str) -> Id {
    modals.widget_id(("chat_input", key))
}

pub fn open(modals: &mut ModalStates) {
    modals.return_to_modal = (modals.active != ActiveModal::None).then_some(modals.active);
    modals.active = ActiveModal::EIconPicker;
    modals.eicon_focus_pending = true;
    modals.eicon_scroll_reset_pending = true;
    modals.eicon_mosaics_tab = false;
    modals.eicon_categories = Default::default();
}

pub fn pick(
    ctx: &Context,
    modals: &mut ModalStates,
    session: Option<&mut ChatSession>,
    name: &str,
    keep_open: bool,
) {
    let snippet = format!("[eicon]{name}[/eicon]");
    edit_draft(modals, session, |id, draft| {
        insert(ctx, id, draft, &snippet, keep_open)
    });
}

pub fn append_mosaic(
    ctx: &Context,
    modals: &mut ModalStates,
    session: Option<&mut ChatSession>,
    code: &str,
) {
    edit_draft(modals, session, |id, draft| {
        if !draft.ends_with('\n') {
            draft.push('\n');
        }
        draft.push_str(code);
        let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(draft.chars().count()),
            )));
        state.store(ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
    });
}

fn edit_draft(
    modals: &mut ModalStates,
    session: Option<&mut ChatSession>,
    edit: impl FnOnce(Id, &mut String),
) {
    match modals.return_to_modal {
        Some(ActiveModal::StatusSwitcher) => edit(
            modals.widget_id(STATUS_INPUT_ID),
            &mut modals.status_msg_draft,
        ),
        Some(ActiveModal::AdCenter) => {
            edit(modals.widget_id(AD_INPUT_ID), &mut modals.ad_edit_content)
        }
        Some(ActiveModal::BbcodeEditor) => {
            edit(Id::new(BBCODE_EDITOR_INPUT_ID), &mut modals.bbcode_editor.draft)
        }
        None => {
            if let Some(sess) = session {
                let key = sess.selected_key.clone();
                edit(
                    chat_id(modals, &key),
                    sess.active_conversation_mut().entered_text_mut(),
                );
                sess.notify_pm_input_changed(&key);
            }
        }
        _ => {}
    }
}

fn insert(ctx: &Context, id: Id, draft: &mut String, snippet: &str, keep_open: bool) {
    super::selection::replace(ctx, id, draft, snippet, snippet.chars().count(), !keep_open);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::text::{CCursor, CCursorRange};
    use egui::TextEdit;

    #[test]
    fn replace_unicode_selection_then_insert_next_to_previous_pick() {
        let ctx = Context::default();
        let id = Id::new(STATUS_INPUT_ID);
        let mut state = egui::text_edit::TextEditState::default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(3), CCursor::new(1))));
        TextEdit::store_state(&ctx, id, state);
        let mut draft = String::from("🌙ab!");
        insert(&ctx, id, &mut draft, "[eicon]cat[/eicon]", true);
        insert(&ctx, id, &mut draft, "[eicon]dog[/eicon]", false);
        assert_eq!(draft, "🌙[eicon]cat[/eicon][eicon]dog[/eicon]!");
    }

    #[test]
    fn mosaics_ignore_selections_and_start_on_a_fresh_line() {
        let ctx = Context::default();
        let mut modals = ModalStates::default();
        let id = modals.widget_id(STATUS_INPUT_ID);
        let code = "[eicon]a[/eicon]\n[eicon]b[/eicon]";
        for (draft, prefix) in [
            ("", "\n"),
            ("\n", "\n"),
            ("🌙abc", "🌙abc\n"),
            ("abc\n", "abc\n"),
        ] {
            modals.active = ActiveModal::StatusSwitcher;
            modals.status_msg_draft = draft.into();
            let mut state = egui::text_edit::TextEditState::default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(2))));
            TextEdit::store_state(&ctx, id, state);
            open(&mut modals);
            append_mosaic(&ctx, &mut modals, None, code);
            assert_eq!(modals.status_msg_draft, format!("{prefix}{code}"));
            let range = TextEdit::load_state(&ctx, id)
                .unwrap()
                .cursor
                .char_range()
                .unwrap();
            assert_eq!(range.primary.index, range.secondary.index);
            assert_eq!(range.primary.index, modals.status_msg_draft.chars().count());
        }
    }

    #[test]
    fn picks_stay_in_the_opening_editor() {
        let ctx = Context::default();
        let mut modals = ModalStates::default();
        for editor in [
            ActiveModal::AdCenter,
            ActiveModal::StatusSwitcher,
            ActiveModal::BbcodeEditor,
        ] {
            modals.active = editor;
            open(&mut modals);
            assert_eq!(modals.return_to_modal, Some(editor));
            pick(&ctx, &mut modals, None, "cat", true);
            pick(&ctx, &mut modals, None, "dog", false);
        }
        let expected = "[eicon]cat[/eicon][eicon]dog[/eicon]";
        assert_eq!(modals.ad_edit_content, expected);
        assert_eq!(modals.status_msg_draft, expected);
        assert_eq!(modals.bbcode_editor.draft, expected);
    }
}
