//! Shared formatting tools. The caller owns its draft, text edit and submit behavior.
mod colors;
pub mod completion;
mod editing;
mod formatting;
mod input;
mod menu;
mod view;
mod view_blocks;
pub use input::Input;
pub(crate) use view::selector as view_selector;
pub mod eicon;

mod selection;
use crate::icons::{toolbar_glyph_button, toolbar_icon_button, IconKind};
use crate::theme::ThemePalette;
use egui::{Context, Id, Key, Modifiers, RichText, Ui};
use fchat_bbcode::BBCodeColor;
use selection::{insert_bbcode, wrap_selection_with_bbcode};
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
    Insert(&'static str),
    Colors,
    Color(BBCodeColor),
    DefaultColor,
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

#[rustfmt::skip]
const STANDARD_TOOLS: &[(Option<&str>, Face, &str, Action)] = &[
    (Some("heading"), Glyph("H"), "Heading ([heading])", Wrap("[heading]", "[/heading]")),
    (Some("big"), Glyph("A+"), "Big text ([big])", Wrap("[big]", "[/big]")),
    (Some("small"), Glyph("A-"), "Small text ([small])", Wrap("[small]", "[/small]")),
    (Some("left"), Icon(IconKind::AlignLeft), "Align left ([left])", Wrap("[left]", "[/left]")),
    (Some("center"), Icon(IconKind::AlignCenter), "Center text ([center])", Wrap("[center]", "[/center]")),
    (Some("right"), Icon(IconKind::AlignRight), "Align right ([right])", Wrap("[right]", "[/right]")),
    (Some("justify"), Icon(IconKind::AlignJustify), "Justify text ([justify])", Wrap("[justify]", "[/justify]")),
    (Some("indent"), Icon(IconKind::Indent), "Indent ([indent])", Wrap("[indent]", "[/indent]")),
    (Some("quote"), Icon(IconKind::Quote), "Quote box ([quote])", Wrap("[quote]", "[/quote]")),
    (None, Icon(IconKind::CollapseBox), "Collapsible section ([collapse=Title])", Wrap("[collapse=]", "[/collapse]")),
    (None, Icon(IconKind::HorizontalRule), "Horizontal divider ([hr])", Action::Insert("[hr]")),
    (None, Icon(IconKind::ImageUpload), "Profile inline image ([img=ID]alt[/img])", Wrap("[img=]", "[/img]")),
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
            return choice;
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

    pub fn buttons(
        &self,
        ui: &mut Ui,
        id: Id,
        draft: &str,
        palette: &ThemePalette,
    ) -> Option<Action> {
        let mut clicked = None;
        let styles = formatting::active(ui.ctx(), id, draft);
        let bg = palette.button_hover_bg();
        let fg = palette.text_primary;
        let rest = palette.text_muted;
        for (key, face, tooltip, action) in TOOLS {
            if *key == Key::L {
                ui.separator();
            }
            let active = match key {
                Key::B => styles.bold,
                Key::I => styles.italic,
                Key::U => styles.underline,
                Key::S => styles.strikethrough,
                Key::D => styles.color.is_some() || self.picking_color(),
                _ => false,
            };
            let response = match face {
                Icon(icon) => {
                    toolbar_icon_button(ui, *icon, tooltip, active, rest, bg, palette.accent, fg)
                }
                Glyph(label) => {
                    let text =
                        RichText::new(*label).color(if active { egui::Color32::WHITE } else { fg });
                    let glyph = match key {
                        Key::B => text.family(crate::fonts::bold_font_family()).size(14.5),
                        Key::I => text.family(crate::fonts::italic_font_family()).size(14.5),
                        Key::U => text.underline().size(14.),
                        Key::S => text.strikethrough().size(14.),
                        _ => text.size(13.).color(rest),
                    };
                    toolbar_glyph_button(ui, glyph, tooltip, bg, active.then_some(palette.accent))
                }
            };
            if *key == Key::D {
                if let Some(color) = styles.color {
                    let (r, g, b) = color.rgb(palette.dark);
                    ui.painter().circle(
                        response.rect.right_bottom() - egui::vec2(5., 5.),
                        4.5,
                        egui::Color32::from_rgb(r, g, b),
                        egui::Stroke::new(1.0_f32, palette.panel_bg),
                    );
                }
            }
            if response.clicked() {
                clicked = Some(*action);
            }
        }
        clicked
    }

    pub fn standard_buttons(
        &self,
        ui: &mut Ui,
        id: Id,
        draft: &str,
        palette: &ThemePalette,
    ) -> Option<Action> {
        let mut clicked = None;
        let styles = formatting::active(ui.ctx(), id, draft);
        let bg = palette.button_hover_bg();
        let fg = palette.text_primary;
        let rest = palette.text_muted;
        for (idx, (tag, face, tooltip, action)) in STANDARD_TOOLS.iter().enumerate() {
            if idx == 3 || idx == 8 {
                ui.separator();
            }
            let active = match *tag {
                Some("heading") => styles.heading,
                Some("big") => styles.big,
                Some("small") => styles.small,
                Some("left") => styles.align == Some(view::AlignKind::Left),
                Some("center") => styles.align == Some(view::AlignKind::Center),
                Some("right") => styles.align == Some(view::AlignKind::Right),
                Some("justify") => styles.align == Some(view::AlignKind::Justify),
                Some("indent") => styles.indent,
                Some("quote") => styles.quote,
                _ => false,
            };
            let response = match face {
                Icon(icon) => {
                    toolbar_icon_button(ui, *icon, tooltip, active, rest, bg, palette.accent, fg)
                }
                Glyph(label) => {
                    let text =
                        RichText::new(*label).color(if active { egui::Color32::WHITE } else { fg });
                    let glyph = match *tag {
                        Some("heading") => text.family(crate::fonts::bold_font_family()).size(14.0),
                        _ => text
                            .size(12.5)
                            .color(if active { egui::Color32::WHITE } else { rest }),
                    };
                    toolbar_glyph_button(ui, glyph, tooltip, bg, active.then_some(palette.accent))
                }
            };
            if response.clicked() {
                clicked = Some(*action);
            }
        }
        ui.separator();
        let shaky_active = styles.shaky;
        if ui
            .add(
                egui::Button::new(
                    RichText::new("Shaky")
                        .small()
                        .strong()
                        .color(if shaky_active {
                            egui::Color32::WHITE
                        } else {
                            palette.accent_hover
                        }),
                )
                .fill(if shaky_active {
                    palette.accent
                } else {
                    egui::Color32::TRANSPARENT
                })
                .frame(shaky_active)
                .corner_radius(6.0)
                .min_size(egui::Vec2::new(0., 26.)),
            )
            .on_hover_text(
                "Shake text ([i=shaky] — Feather)\nOther F-Chat clients render this as ordinary italics.",
            )
            .clicked()
        {
            clicked = Some(Wrap("[i=shaky]", "[/i]"));
        }
        clicked
    }

    pub fn apply(&mut self, ctx: &Context, id: Id, draft: &mut String, action: Action) -> Outcome {
        let mut out = Outcome::default();
        let was_picking = self.color_query.take().is_some();
        if let Some(changed) = formatting::apply(ctx, id, draft, action) {
            out.changed = changed;
            return out;
        }
        match action {
            Action::DefaultColor => {}
            Wrap(open, close) => {
                wrap_selection_with_bbcode(ctx, id, draft, open, close);
                out.changed = true;
            }
            Action::Insert(snippet) => {
                insert_bbcode(ctx, id, draft, snippet);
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
            .allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 26.),
                egui::Layout::right_to_left(egui::Align::Min),
                |ui| {
                    view_selector(ui, id, palette);
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.with_layout(
                        egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                        |ui| self.buttons(ui, id, draft, palette),
                    )
                    .inner
                },
            )
            .inner;
        let outcome = click
            .or(shortcut)
            .map(|a| self.apply(ui.ctx(), id, draft, a))
            .unwrap_or_default();
        intercept_bbcode_url_paste(ui.ctx(), id, draft);
        outcome
    }

    /// Two-row formatting bar for Standard BBCode (profiles & guestbooks):
    /// shared chat buttons + input view selector on row 1, profile/guestbook tags on row 2.
    pub fn modal_standard(
        &mut self,
        ui: &mut Ui,
        id: Id,
        draft: &mut String,
        palette: &ThemePalette,
    ) -> Outcome {
        // Ensure active-style checks and Rich Text toggles use the Standard parser even before
        // `Input::Standard` lays out on the first frame.
        ui.data_mut(|d| {
            d.insert_temp(
                id.with("bbcode_parser"),
                fchat_bbcode::BBCodeParser::standard(),
            )
        });
        let shortcut = self.begin(ui, id, palette, false);
        let row1 = ui
            .allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 26.),
                egui::Layout::right_to_left(egui::Align::Min),
                |ui| {
                    view_selector(ui, id, palette);
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.with_layout(
                        egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                        |ui| self.buttons(ui, id, draft, palette),
                    )
                    .inner
                },
            )
            .inner;
        ui.add_space(2.);
        let row2 = ui
            .horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                self.standard_buttons(ui, id, draft, palette)
            })
            .inner;
        let outcome = row1
            .or(row2)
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
