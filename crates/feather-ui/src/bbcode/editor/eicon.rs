use crate::modals::{ActiveModal, ModalStates};
use egui::{Context, Id};
use fchat_core::ChatSession;

pub const STATUS_INPUT_ID: &str = "status_switcher_bbcode_input";
pub const AD_INPUT_ID: &str = "ad_center_bbcode_input";

pub fn chat_id(modals: &ModalStates, key: &str) -> Id {
    modals.widget_id(("chat_input", key))
}

pub fn open(modals: &mut ModalStates) {
    modals.return_to_modal = (modals.active != ActiveModal::None).then_some(modals.active);
    modals.active = ActiveModal::EIconPicker;
}

pub fn pick(
    ctx: &Context,
    modals: &mut ModalStates,
    session: Option<&mut ChatSession>,
    name: &str,
    keep_open: bool,
) {
    let snippet = format!("[eicon]{name}[/eicon]");
    match modals.return_to_modal {
        Some(ActiveModal::StatusSwitcher) => insert(
            ctx,
            modals.widget_id(STATUS_INPUT_ID),
            &mut modals.status_msg_draft,
            &snippet,
            keep_open,
        ),
        Some(ActiveModal::AdCenter) => insert(
            ctx,
            modals.widget_id(AD_INPUT_ID),
            &mut modals.ad_edit_content,
            &snippet,
            keep_open,
        ),
        None => {
            if let Some(sess) = session {
                let key = sess.selected_key.clone();
                insert(
                    ctx,
                    chat_id(modals, &key),
                    sess.active_conversation_mut().entered_text_mut(),
                    &snippet,
                    keep_open,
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
    fn picks_stay_in_the_opening_editor() {
        let ctx = Context::default();
        let mut modals = ModalStates::default();
        for editor in [ActiveModal::AdCenter, ActiveModal::StatusSwitcher] {
            modals.active = editor;
            open(&mut modals);
            assert_eq!(modals.return_to_modal, Some(editor));
            pick(&ctx, &mut modals, None, "cat", true);
            pick(&ctx, &mut modals, None, "dog", false);
        }
        let expected = "[eicon]cat[/eicon][eicon]dog[/eicon]";
        assert_eq!(modals.ad_edit_content, expected);
        assert_eq!(modals.status_msg_draft, expected);
    }
}
