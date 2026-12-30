use super::{editing, view};
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use egui::{Id, Response, TextEdit, Ui, Vec2};

pub enum Input {
    Status,
    Ad {
        preview: bool,
    },
    Standard {
        size: Vec2,
        hint: &'static str,
    },
    Chat {
        size: Vec2,
        console: bool,
        sending_ads: bool,
    },
}

impl Input {
    pub fn show(
        self,
        ui: &mut Ui,
        id: Id,
        draft: &mut String,
        general: &mut Preferences,
        palette: &ThemePalette,
        session: Option<&fchat_core::ChatSession>,
        images: &mut crate::media::ImageCache,
    ) -> Response {
        let (mut output, _) = self.show_with_paste(ui, id, draft, general, palette, images);
        if let Some(choice) =
            super::completion::show(&output, draft, session, general, images, false)
        {
            choice.apply(&mut output.response, draft);
        }
        output.response
    }

    /// Also report a menu paste without text so chat can try an image.
    pub fn show_with_paste(
        self,
        ui: &mut Ui,
        id: Id,
        draft: &mut String,
        general: &mut Preferences,
        palette: &ThemePalette,
        images: &mut crate::media::ImageCache,
    ) -> (egui::text_edit::TextEditOutput, bool) {
        let mode = view::mode(ui.ctx());
        let parser = match self {
            Self::Standard { .. } => fchat_bbcode::BBCodeParser::standard(),
            _ => fchat_bbcode::BBCodeParser::chat()
                .with_disallowed(general.disallowed_tags.clone()),
        };
        let rich = mode == view::Mode::Wysiwyg;
        ui.data_mut(|d| d.insert_temp(id.with("bbcode_parser"), parser.clone()));
        let before = TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range());
        let caret = before
            .filter(|r| r.primary.index == r.secondary.index && ui.memory(|m| m.has_focus(id)))
            .map(|r| r.primary.index);
        let mut tiles = Vec::new();
        let spellcheck =
            general.spellcheck_enabled && !matches!(self, Self::Chat { console: true, .. });
        let mut layouter = |ui: &Ui, text: &str, width: f32| {
            let cursor = crate::spellcheck::active_edit_cursor(ui.ctx(), id, text);
            let job = crate::spellcheck::build_spellcheck_layout_job(
                ui,
                text,
                width,
                palette,
                spellcheck,
                &general.custom_dictionary,
                cursor,
            );
            view::layout(ui, job, &parser, mode, palette, caret, &mut tiles)
        };
        let mut buffer = editing::Buffer {
            draft,
            parser: &parser,
            rich,
            caret,
        };
        let edit = TextEdit::multiline(&mut buffer)
            .id(id)
            .layouter(&mut layouter);
        // egui collapses the cursor range on any pointer press, including a
        // right-click inside selected BBCode. Keep it for the context menu.
        let selection = if ui.input(|i| i.pointer.secondary_pressed()) {
            TextEdit::load_state(ui.ctx(), id).and_then(|state| state.cursor.char_range())
        } else {
            None
        };
        let mut output = match self {
            Self::Status => edit
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .hint_text("Write your status message (BBCode supported, Ctrl+Enter to update)..."),
            Self::Ad { preview } => edit
                .desired_rows(if preview { 9 } else { 16 })
                .desired_width(f32::INFINITY)
                .hint_text("Write your RP ad here (BBCode supported, Ctrl+Enter to save)..."),
            Self::Standard { size, hint } => edit
                .frame(false)
                .desired_width(size.x)
                .min_size(size)
                .hint_text(hint),
            Self::Chat {
                size,
                console,
                sending_ads,
            } => {
                let modifiers = if general.enter_send {
                    egui::Modifiers::SHIFT
                } else {
                    egui::Modifiers::NONE
                };
                edit.frame(false)
                    .desired_width(size.x)
                    .min_size(size)
                    .return_key(Some(egui::KeyboardShortcut::new(
                        modifiers,
                        egui::Key::Enter,
                    )))
                    .hint_text(if console {
                        "Type a /command (e.g. /join Frontpage, /uptime)..."
                    } else if sending_ads {
                        "Write your Roleplay Ad (LRP)..."
                    } else {
                        "Type a message or /command..."
                    })
            }
        }
        .show(ui);
        if let Some(range) = selection.filter(|_| output.response.hovered()) {
            let a = range.primary.index;
            let b = range.secondary.index;
            if let Some(pos) = output.response.interact_pointer_pos() {
                let click = output
                    .galley
                    .cursor_from_pos(pos - output.galley_pos)
                    .ccursor
                    .index;
                if a != b && (a.min(b)..=a.max(b)).contains(&click) {
                    output.state.cursor.set_char_range(Some(range));
                    output.state.clone().store(ui.ctx(), id);
                }
            }
        }
        if rich {
            editing::snap(&mut output, before, draft, &parser);
        }
        if mode != view::Mode::Bare {
            view::paint_tiles(
                ui,
                &output,
                &tiles,
                images,
                general.animated_eicons,
                palette,
            );
        }
        let mut mosaic = None;
        let (changed, new_word, paste_without_text) = super::menu::attach_text_edit_context_menu(
            ui.ctx(),
            &output,
            draft,
            spellcheck,
            &general.custom_dictionary,
            |code| mosaic = Some(code),
        );
        if let Some(code) = mosaic {
            crate::chat::eicon_picker::save_mosaic(general, code);
        }
        if let Some(word) = new_word {
            general.custom_dictionary.push(word);
        }
        if changed {
            output.response.mark_changed();
        }
        (output, paste_without_text)
    }
}
