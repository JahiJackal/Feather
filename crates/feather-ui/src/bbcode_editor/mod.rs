//! Standalone Profile & Guestbook BBCode Editor modal with live Standard-mode preview.

mod preview;
mod state;
mod storage;
#[cfg(test)]
mod tests;
mod ui;
mod works_ui;

pub use state::BbcodeEditorState;
pub use ui::show_bbcode_editor_modal;

/// Filename for locally saved BBCode drafts inside Feather's data directory.
pub const WORKS_FILENAME: &str = "bbcode_works.json";

/// F-List profile description character limit.
pub const PROFILE_CHAR_LIMIT: usize = 50_000;

/// Target surface being drafted and previewed in the BBCode Editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditorTarget {
    #[default]
    Profile,
    Guestbook,
}

impl EditorTarget {
    pub const ALL: [EditorTarget; 2] = [EditorTarget::Profile, EditorTarget::Guestbook];

    pub fn label(self) -> &'static str {
        match self {
            Self::Profile => "Profile",
            Self::Guestbook => "Guestbook",
        }
    }

    pub fn preview_subtitle(self) -> &'static str {
        match self {
            Self::Profile => "Profile Description",
            Self::Guestbook => "Guestbook Post",
        }
    }

    pub fn input_hint(self) -> &'static str {
        match self {
            Self::Profile => {
                "Write your profile BBCode here ([heading], [big], [center], [right], [collapse=Title], [hr]...)"
            }
            Self::Guestbook => {
                "Write your guestbook BBCode here ([big], [small], [center], [right], [quote], [hr]...)"
            }
        }
    }
}
