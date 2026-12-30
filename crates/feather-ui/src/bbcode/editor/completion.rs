//! Inline eicon and character suggestions for the focused BBCode editor.
mod people;
use crate::media::ImageCache;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditOutput;
use egui::{Align2, Area, EventFilter, Frame, Key, Modifiers, Order, Response, TextEdit};
use fchat_core::ChatSession;
use fchat_storage::{CharacterSettings, GeneralSettings};
use std::ops::Range;

const OPEN: &str = "[eicon]";
const CLOSE: &str = "[/eicon]";

#[derive(Debug, PartialEq)]
struct Target {
    range: Range<usize>,
    close: &'static str,
}

/// The editor counts characters, while the replacement uses UTF-8 byte offsets.
fn body(text: &str, caret: usize) -> Option<Target> {
    if !text.contains(']') {
        return None;
    }
    let byte = text
        .char_indices()
        .nth(caret)
        .map_or(text.len(), |(i, _)| i);
    let start = text[..byte].rfind(']')? + 1;
    let end = byte + text[byte..].find('[')?;
    if text[start..end].contains(['[', ']', '\n', '\r']) {
        return None;
    }
    for (open, close) in [(OPEN, CLOSE), ("[icon]", "[/icon]"), ("[user]", "[/user]")] {
        if text[..start]
            .get(start.saturating_sub(open.len())..)
            .is_some_and(|s| s.eq_ignore_ascii_case(open))
            && text
                .get(end..end + close.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(close))
        {
            return Some(Target {
                range: start..end,
                close,
            });
        }
    }
    None
}

fn matches<'a>(
    query: &str,
    character: Option<&'a CharacterSettings>,
    general: &'a GeneralSettings,
) -> Vec<&'a str> {
    let query = query.trim().to_lowercase();
    let frequent = query
        .is_empty()
        .then_some(character)
        .flatten()
        .into_iter()
        .flat_map(|ch| {
            ch.eicon_usage
                .iter()
                .map(|(name, _)| name)
                .chain(&ch.recent_eicons)
        });
    let pins = frequent
        .chain(
            character
                .into_iter()
                .flat_map(|ch| ch.favorite_eicons.iter()),
        )
        .chain(&general.pinned_eicons)
        .chain(general.eicon_categories.iter().flat_map(|c| &c.eicons));
    let mut result: Vec<&str> = Vec::new();
    for name in pins {
        let name = name.trim();
        if name.is_empty() || name.contains(['[', ']', '\n', '\r']) {
            continue;
        }
        let key = name.to_lowercase();
        if key == query {
            result.insert(0, name);
            result.truncate(5);
            break;
        }
        if result.len() < 5
            && key.starts_with(&query)
            && !result.iter().any(|s| s.to_lowercase() == key)
        {
            result.push(name);
            if query.is_empty() && result.len() == 5 {
                break;
            }
        }
    }
    result
}

pub struct Choice {
    range: Range<usize>,
    close_len: usize,
    name: String,
}

impl Choice {
    pub fn apply(self, response: &mut Response, draft: &mut String) {
        let caret =
            draft[..self.range.start].chars().count() + self.name.chars().count() + self.close_len;
        draft.replace_range(self.range, &self.name);
        let mut state = TextEdit::load_state(&response.ctx, response.id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(caret))));
        state.store(&response.ctx, response.id);
        response.mark_changed();
        response.request_focus();
        response.ctx.request_repaint();
    }
}

pub fn show(
    output: &TextEditOutput,
    text: &str,
    session: Option<&ChatSession>,
    general: &GeneralSettings,
    images: &mut ImageCache,
    in_chat: bool,
) -> Option<Choice> {
    let response = &output.response;
    let ctx = &response.ctx;
    let popup = response.id.with("bbcode_completion");
    // TextEdit surrenders focus on mouse-down, before the button receives mouse-up.
    if !response.has_focus() {
        let press = ctx.input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        if !response.lost_focus()
            || press.and_then(|p| ctx.layer_id_at(p)).map(|l| l.id) != Some(popup)
        {
            return None;
        }
        response.request_focus();
    }
    let cursor = output.state.cursor.char_range()?;
    if cursor.primary.index != cursor.secondary.index {
        return None;
    }
    let Target { range, close } = body(text, cursor.primary.index)?;
    let query = &text[range.clone()];
    let names = if close == CLOSE {
        matches(query, session.map(|s| &s.char_settings), general)
    } else if let Some(session) = session {
        people::matches(query, session, in_chat)
    } else {
        Vec::new()
    };
    let first = *names.first()?;
    // egui decides focus traversal at the start of the next frame.
    ctx.memory_mut(|m| {
        m.set_focus_lock_filter(
            response.id,
            EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
    let choice = |name: &str| Choice {
        range: range.clone(),
        close_len: close.len(),
        name: name.to_owned(),
    };
    let tab = ctx.input_mut(|i| i.modifiers.is_none() && i.consume_key(Modifiers::NONE, Key::Tab));
    if tab && close == CLOSE {
        return Some(choice(first));
    }
    let caret = output
        .galley
        .pos_from_ccursor(cursor.primary)
        .translate(output.galley_pos.to_vec2());
    let above = caret.top() > ctx.screen_rect().center().y;
    let (pivot, pos) = if above {
        (Align2::LEFT_BOTTOM, caret.left_top())
    } else {
        (Align2::LEFT_TOP, caret.left_bottom())
    };
    let mut clicked = None;
    Area::new(popup)
        .order(Order::Foreground)
        .movable(false)
        .pivot(pivot)
        .fixed_pos(pos)
        .default_width(380.0)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                if close != CLOSE {
                    clicked = people::rows(ui, &names, query, tab, images).map(choice);
                    return;
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.weak("Tab");
                    for name in names {
                        let (rect, button) =
                            ui.allocate_exact_size(egui::vec2(64., 68.), egui::Sense::click());
                        let visuals = ui.style().interact_selectable(&button, name == first);
                        ui.painter().rect_filled(rect, 4., visuals.weak_bg_fill);
                        let url = fchat_protocol::eicon_url(name, general.animated_eicons);
                        let center = rect.center_top() + egui::vec2(0., 26.);
                        if let Some(tex) = images.get_or_load(ctx, &url) {
                            egui::Image::new((tex.id(), egui::Vec2::splat(46.))).paint_at(
                                ui,
                                egui::Rect::from_center_size(center, egui::Vec2::splat(46.)),
                            );
                        }
                        ui.painter().with_clip_rect(rect.shrink(1.)).text(
                            rect.center_bottom() - egui::vec2(0., 2.),
                            Align2::CENTER_BOTTOM,
                            name,
                            egui::TextStyle::Small.resolve(ui.style()),
                            visuals.text_color(),
                        );
                        if button.on_hover_text(name).clicked() {
                            clicked = Some(choice(name));
                        }
                    }
                });
            });
        });
    clicked
}

#[cfg(test)]
pub(crate) fn test_session(dir: &std::path::Path) -> ChatSession {
    ChatSession::new(
        String::new(),
        String::new(),
        "Alice".into(),
        String::new(),
        fchat_storage::LogStore::new(dir),
        fchat_storage::SettingsStore::new(dir),
        fchat_core::GlobalAdCoordinator::new(),
        fchat_core::SharedServerState::new(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Id, PointerButton};

    #[test]
    fn only_the_current_complete_pair_matches() {
        let text = "🐾[EICON]猫a[/EICON][eicon][/eicon]";
        for i in 8..=10 {
            assert_eq!(&text[body(text, i).unwrap().range], "猫a");
        }
        for i in [0, 7, 11, 18, 24, 26] {
            assert_eq!(body(text, i), None);
        }
        assert_eq!(&text[body(text, 25).unwrap().range], "");
        assert_eq!(body("[eicon]foo[b]bar[/eicon]", 9), None);
        assert_eq!(body("[eicon]foo", 9), None);
        assert_eq!(body("[icon]Ann[/user]", 7), None);
        assert_eq!(body("[USER]Ann[/user]", 7).unwrap().range, 6..9);
    }

    #[test]
    fn empty_shows_five_frequent_then_typing_filters_distinct_pins() {
        let mut character = CharacterSettings::default();
        character.eicon_usage = (1..=6).rev().map(|i| (format!("cat{i}"), i)).collect();
        character.favorite_eicons = vec!["Cat".into(), "dog".into()];
        let mut general = GeneralSettings::default();
        general.pinned_eicons = vec!["CAT".into(), "catfish".into()];
        general.eicon_categories.push(fchat_storage::EiconCategory {
            eicons: vec!["caterpillar".into()],
            ..Default::default()
        });
        assert_eq!(
            matches("", Some(&character), &general),
            ["cat6", "cat5", "cat4", "cat3", "cat2"]
        );
        assert_eq!(
            matches("CA", Some(&character), &general),
            ["Cat", "catfish", "caterpillar"]
        );
        assert!(matches("fox", Some(&character), &general).is_empty());
        assert_eq!(
            matches("ca", None, &general),
            ["CAT", "catfish", "caterpillar"]
        );
    }

    #[test]
    fn tab_and_click_replace_the_name_and_continue_after_the_closing_tag() {
        let ctx = Context::default();
        let id = Id::new("editor");
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.clone());
        let mut session = test_session(&dir);
        session.char_settings.favorite_eicons = vec!["cat".into(), "cow".into()];
        session.bookmark_list = vec!["cat".into(), "cow".into()];
        let general = GeneralSettings::default();
        for (open, close) in [(OPEN, CLOSE), ("[icon]", "[/icon]"), ("[user]", "[/user]")] {
            for click in [false, true] {
                let mut draft = "🐾!".to_owned();
                let mut state = egui::text_edit::TextEditState::default();
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(1))));
                state.store(&ctx, id);
                super::super::selection::wrap_selection_with_bbcode(
                    &ctx, id, &mut draft, open, close,
                );
                let mut frame = |events| {
                    ctx.run(
                        egui::RawInput {
                            events,
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let mut output = TextEdit::multiline(&mut draft).id(id).show(ui);
                                if let Some(choice) =
                                    show(&output, &draft, Some(&session), &general, &mut images, true)
                                {
                                    choice.apply(&mut output.response, &mut draft);
                                    assert!(output.response.changed());
                                }
                            });
                        },
                    )
                };
                frame(vec![]);
                frame(vec![Event::Text("c".into())]);
                let result = frame(vec![]);
                if click {
                    let pos = result
                        .shapes
                        .iter()
                        .find_map(|s| match &s.shape {
                            egui::Shape::Text(t) if t.galley.text() == "cow" => {
                                Some(t.pos + t.galley.size() * 0.5)
                            }
                            _ => None,
                        })
                        .unwrap();
                    frame(vec![Event::PointerMoved(pos)]);
                    for pressed in [true, false] {
                        frame(vec![Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }]);
                    }
                } else {
                    frame(vec![Event::Key {
                        key: Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }]);
                }
                frame(vec![Event::Text("x".into())]);
                let name = if click { "cow" } else { "cat" };
                assert_eq!(draft, format!("🐾{open}{name}{close}x!"));
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
