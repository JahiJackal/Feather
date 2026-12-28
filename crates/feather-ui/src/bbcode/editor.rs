//! Shared formatting tools. The caller owns its draft, text edit and submit behavior.
mod colors;
pub mod completion;
mod input;
mod menu;
pub use input::Input;
pub mod eicon;

mod selection;
use crate::icons::{toolbar_glyph_button, toolbar_icon_button, IconKind};
use crate::theme::ThemePalette;
use egui::{Context, Id, Key, Modifiers, RichText, Ui};
use fchat_bbcode::BBCodeColor;
use selection::wrap_selection_with_bbcode;
pub use selection::{intercept_bbcode_url_paste, is_pasteable_url};

pub struct Toolbar {
    pub preview: bool,
    color_query: Option<String>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self {
            preview: true,
            color_query: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Wrap(&'static str, &'static str),
    Colors,
    Color(BBCodeColor),
    Eicon,
    Preview,
    Submit,
}

#[derive(Default)]
pub struct Outcome {
    pub changed: bool,
    pub open_picker: bool,
    pub submit: bool,
}

enum Face {
    Glyph(&'static str),
    Icon(IconKind),
}

use Action::Wrap;
use Face::{Glyph, Icon};

// The smile button opens the picker while its shortcut wraps the selection.
#[rustfmt::skip]
const TOOLS: &[(Key, Face, &str, Action)] = &[
    (Key::B, Glyph("B"), "Bold (Ctrl+B)", Wrap("[b]", "[/b]")),
    (Key::I, Glyph("I"), "Italic (Ctrl+I)", Wrap("[i]", "[/i]")),
    (Key::U, Glyph("U"), "Underline (Ctrl+U)", Wrap("[u]", "[/u]")),
    (Key::S, Glyph("S"), "Strikethrough (Ctrl+S)", Wrap("[s]", "[/s]")),
    (Key::D, Icon(IconKind::Eyedropper), "Text color (Ctrl+D)", Action::Colors),
    (Key::ArrowUp, Glyph("x²"), "Superscript (Ctrl+Up)", Wrap("[sup]", "[/sup]")),
    (Key::ArrowDown, Glyph("x₂"), "Subscript (Ctrl+Down)", Wrap("[sub]", "[/sub]")),
    (Key::L, Icon(IconKind::Link), "Insert URL (Ctrl+L)", Wrap("[url=]", "[/url]")),
    (Key::R, Icon(IconKind::User), "Character link (Ctrl+R)", Wrap("[user]", "[/user]")),
    (Key::O, Icon(IconKind::UserCircle), "Character avatar (Ctrl+O)", Wrap("[icon]", "[/icon]")),
    (Key::E, Icon(IconKind::Smile), "Eicon picker (Ctrl+E inserts tags)", Action::Eicon),
    (Key::K, Icon(IconKind::EyeSlash), "Spoiler (Ctrl+K)", Wrap("[spoiler]", "[/spoiler]")),
    (Key::N, Icon(IconKind::Ban), "NoParse (Ctrl+N)", Wrap("[noparse]", "[/noparse]")),
];

impl Toolbar {
    pub fn chat() -> Self {
        Self {
            preview: false,
            ..Self::default()
        }
    }

    pub fn picking_color(&self) -> bool {
        self.color_query.is_some()
    }

    pub fn cancel_color(&mut self, ctx: &Context, id: Id) -> bool {
        if self.color_query.take().is_some() {
            ctx.memory_mut(|m| m.request_focus(id));
            true
        } else {
            false
        }
    }

    pub fn begin(
        &mut self,
        ui: &mut Ui,
        id: Id,
        palette: &ThemePalette,
        allow_submit: bool,
    ) -> Option<Action> {
        if let Some(query) = &mut self.color_query {
            let (choice, cancel) = colors::show(ui, query, palette);
            if cancel {
                self.cancel_color(ui.ctx(), id);
                return None;
            }
            return choice.map(Action::Color);
        }
        if !ui.memory(|m| m.has_focus(id)) {
            return None;
        }
        ui.input_mut(|input| {
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::P) {
                return Some(Action::Preview);
            }
            if !input.modifiers.command_only() {
                return None;
            }
            if allow_submit && input.consume_key(Modifiers::COMMAND, Key::Enter) {
                return Some(Action::Submit);
            }
            if input.consume_key(Modifiers::COMMAND, Key::E) {
                return Some(Wrap("[eicon]", "[/eicon]"));
            }
            TOOLS.iter().find_map(|(key, _, _, action)| {
                input
                    .consume_key(Modifiers::COMMAND, *key)
                    .then_some(*action)
            })
        })
    }

    pub fn buttons(&self, ui: &mut Ui, palette: &ThemePalette) -> Option<Action> {
        let mut clicked = None;
        let bg = palette.button_hover_bg();
        let fg = palette.text_primary;
        let rest = palette.text_muted;
        for (key, face, tooltip, action) in TOOLS {
            if *key == Key::L {
                ui.separator();
            }
            let response = match face {
                Icon(icon) => toolbar_icon_button(
                    ui,
                    *icon,
                    tooltip,
                    *action == Action::Colors && self.picking_color(),
                    rest,
                    bg,
                    palette.accent,
                    fg,
                ),
                Glyph(label) => {
                    let text = RichText::new(*label).color(fg);
                    let glyph = match key {
                        Key::B => text.strong().size(14.5),
                        Key::I => text.family(crate::fonts::italic_font_family()).size(14.5),
                        Key::U => text.underline().size(14.),
                        Key::S => text.strikethrough().size(14.),
                        _ => text.size(13.).color(rest),
                    };
                    toolbar_glyph_button(ui, glyph, tooltip, bg)
                }
            };
            if response.clicked() {
                clicked = Some(*action);
            }
        }
        ui.separator();
        if toolbar_icon_button(
            ui,
            IconKind::Eye,
            "Toggle BBCode preview (Ctrl+Shift+P)",
            self.preview,
            rest,
            bg,
            palette.accent,
            fg,
        )
        .clicked()
        {
            clicked = Some(Action::Preview);
        }
        clicked
    }

    pub fn apply(&mut self, ctx: &Context, id: Id, draft: &mut String, action: Action) -> Outcome {
        let mut out = Outcome::default();
        let was_picking = self.color_query.take().is_some();
        match action {
            Wrap(open, close) => {
                wrap_selection_with_bbcode(ctx, id, draft, open, close);
                out.changed = true;
            }
            Action::Color(c) => {
                wrap_selection_with_bbcode(
                    ctx,
                    id,
                    draft,
                    &format!("[color={}]", c.as_str()),
                    "[/color]",
                );
                out.changed = true;
            }
            Action::Preview => self.preview = !self.preview,
            Action::Eicon => out.open_picker = true,
            Action::Submit => out.submit = true,
            Action::Colors => {
                self.color_query = (!was_picking).then(String::new);
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
        out
    }

    pub fn modal(
        &mut self,
        ui: &mut Ui,
        id: Id,
        draft: &mut String,
        palette: &ThemePalette,
    ) -> Outcome {
        let shortcut = self.begin(ui, id, palette, true);
        let click = ui
            .horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                self.buttons(ui, palette)
            })
            .inner;
        let outcome = click
            .or(shortcut)
            .map(|a| self.apply(ui.ctx(), id, draft, a))
            .unwrap_or_default();
        intercept_bbcode_url_paste(ui.ctx(), id, draft);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_storage::ThemeKind;

    fn shortcut(key: Key, shift: bool, allow_submit: bool) -> Option<Action> {
        let ctx = Context::default();
        let id = Id::new("editor");
        let modifiers = Modifiers {
            ctrl: true,
            command: true,
            shift,
            ..Default::default()
        };
        let input = egui::RawInput {
            modifiers,
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let mut action = None;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.memory_mut(|m| m.request_focus(id));
                let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
                action = Toolbar::default().begin(ui, id, &palette, allow_submit);
            });
        });
        action
    }

    #[test]
    fn editors_share_shortcuts_but_chat_owns_enter() {
        for modal in [true, false] {
            assert_eq!(
                shortcut(Key::E, false, modal),
                Some(Wrap("[eicon]", "[/eicon]"))
            );
            assert_eq!(shortcut(Key::P, true, modal), Some(Action::Preview));
            assert_eq!(shortcut(Key::B, false, modal), Some(Wrap("[b]", "[/b]")));
            assert_eq!(
                shortcut(Key::Enter, false, modal),
                modal.then_some(Action::Submit)
            );
        }
    }

    #[test]
    fn canceling_color_preserves_draft_and_independent_previews() {
        let ctx = Context::default();
        let id = Id::new("draft");
        let mut draft = "hello".to_owned();
        let mut editor = Toolbar::default();
        let chat = Toolbar::chat();
        editor.apply(&ctx, id, &mut draft, Action::Colors);
        assert!(editor.cancel_color(&ctx, id));
        assert!(!editor.picking_color());
        assert_eq!(draft, "hello");
        assert!(editor.preview);
        assert!(!chat.preview);
        editor.apply(&ctx, id, &mut draft, Action::Color(BBCodeColor::Blue));
        editor.apply(&ctx, id, &mut draft, Wrap("[b]", "[/b]"));
        assert_eq!(draft, "hello[color=blue][b][/b][/color]");
    }
}
