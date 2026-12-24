use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use egui::{Id, Response, TextEdit, Ui, Vec2};

pub enum Input {
    Status,
    Ad {
        preview: bool,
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
    ) -> Response {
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
            ui.fonts(|fonts| fonts.layout_job(job))
        };
        let edit = TextEdit::multiline(draft).id(id).layouter(&mut layouter);
        let output = match self {
            Self::Status => edit
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .hint_text("Write your status message (BBCode supported, Ctrl+Enter to update)..."),
            Self::Ad { preview } => edit
                .desired_rows(if preview { 9 } else { 16 })
                .desired_width(f32::INFINITY)
                .hint_text("Write your RP ad here (BBCode supported, Ctrl+Enter to save)..."),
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
        let (changed, new_word) = crate::spellcheck::attach_text_edit_context_menu(
            ui.ctx(),
            &output,
            draft,
            spellcheck,
            &general.custom_dictionary,
            true,
        );
        if let Some(word) = new_word {
            general.custom_dictionary.push(word);
        }
        let mut response = output.response;
        if changed {
            response.mark_changed();
        }
        response
    }
}
