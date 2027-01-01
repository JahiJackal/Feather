//! A single native control occupies the exact slot allocated by the current page.
//! Keep the conversation identity independent of mutable text and screen coordinates.
use crate::{
    chat::{MUTED, PANEL},
    rich::TEXT,
};
use egui::{vec2, Align2, FontId, Rect, Sense, Ui};

#[derive(Clone)]
pub enum Prompt {
    Demo(String),
    Login,
    Filter(String),
    People(String),
    Search(usize, String),
    Characters(String),
    Private,
    IconSearch(String),
    IconEdit {
        mosaic: bool,
        text: String,
    },
    Members {
        key: String,
        query: String,
    },
    Highlights {
        key: String,
        users: bool,
        text: String,
    },
    PairCode(String),
    StatusMessage(String),
    Memo(String),
    Message {
        key: String,
        draft: String,
    },
}

impl Prompt {
    pub fn fields(&self) -> (&str, &str, &str) {
        match self {
            Self::Demo(draft) | Self::Message { draft, .. } => {
                ("message", "Write a message…", draft)
            }
            Self::Login => ("login", "", ""),
            Self::Characters(query) => ("filter", "Filter characters", query),
            Self::Filter(query) => ("filter", "Search channels and rooms", query),
            Self::Search(7, query) => ("filter", "Filter by name or status", query),
            Self::Search(_, query) => ("filter", "Find an option", query),
            Self::People(query) => ("filter", "Search by name", query),
            Self::Members { query, .. } => ("filter", "Find a member", query),
            Self::Highlights { users, text, .. } => (
                "memo",
                if *users {
                    "Names separated by commas"
                } else {
                    "Words separated by commas"
                },
                text,
            ),
            Self::IconSearch(query) => ("filter", "Search eicons or mosaics", query),
            Self::IconEdit { mosaic, text } => (
                "memo",
                if *mosaic {
                    "Mosaic BBCode"
                } else {
                    "Category name"
                },
                text,
            ),
            Self::Private => ("private", "Character name", ""),
            Self::PairCode(code) => ("pair", "Six-digit code", code),
            Self::StatusMessage(text) => ("status", "Status message (BBCode supported)", text),
            Self::Memo(text) => ("memo", "Private note about this character", text),
        }
    }

    pub fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Search(a, _), Self::Search(b, _)) => a == b,
            (Self::IconEdit { mosaic, .. }, Self::IconEdit { mosaic: other, .. }) => {
                mosaic == other
            }
            (
                Self::Highlights { key, users, .. },
                Self::Highlights {
                    key: other,
                    users: kind,
                    ..
                },
            ) => key == other && users == kind,
            (Self::Members { key, .. }, Self::Members { key: other, .. })
            | (Self::Message { key, .. }, Self::Message { key: other, .. }) => key == other,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }

    pub fn place(self, ui: &mut Ui) -> Field {
        let (kind, hint, draft) = self.fields();
        let height = if (kind == "message" || kind == "status")
            && ui.ctx().screen_rect().height() >= 310.0
        {
            104.0
        } else if kind == "memo" && ui.ctx().screen_rect().height() >= 310.0 {
            84.0
        } else {
            52.0
        };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // Placeholder during attachment and in host layout tests.
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
        painter.rect_filled(rect, 14, PANEL);
        painter.text(
            rect.left_center() + vec2(14.0, 0.0),
            Align2::LEFT_CENTER,
            if draft.is_empty() {
                hint
            } else {
                draft.lines().next().unwrap_or_default()
            },
            FontId::proportional(16.0),
            if draft.is_empty() { MUTED } else { TEXT },
        );
        Field {
            owner: None,
            prompt: self,
            rect,
            choice: None,
        }
    }
}

pub struct Field {
    pub owner: Option<u64>,
    pub prompt: Prompt,
    pub rect: Rect,
    pub choice: Option<(String, i32)>,
}

impl Field {
    pub fn same_target(&self, other: &Self) -> bool {
        self.owner == other.owner && self.prompt.same_target(&other.prompt)
    }

    pub fn login() -> Self {
        Self {
            owner: None,
            prompt: Prompt::Login,
            rect: Rect::ZERO,
            choice: None,
        }
    }

    pub fn pixels(&self, scale: f32) -> [i32; 4] {
        let rect = self.rect;
        [rect.left(), rect.top(), rect.width(), rect.height()].map(|v| (v * scale).round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_destination_changes_replace_the_native_editor() {
        let message = |key: &str, text: &str| Prompt::Message {
            key: key.into(),
            draft: text.into(),
        };
        assert!(message("a", "").same_target(&message("a", "edited")));
        assert!(!message("a", "").same_target(&message("b", "")));
        assert!(!Prompt::People("".into()).same_target(&Prompt::Filter("".into())));
        assert_eq!(
            Field {
                owner: None,
                prompt: Prompt::Private,
                choice: None,
                rect: Rect::from_min_size(egui::pos2(14., 38.), vec2(300., 52.))
            }
            .pixels(2.5),
            [35, 95, 750, 130]
        );
    }
}
