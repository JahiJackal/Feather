use super::storage::{self, SavedWork};
use super::EditorTarget;
use crate::bbcode::editor::Toolbar;
use crate::bbcode_render::PreparedText;
use chrono::Local;
use fchat_bbcode::BBCodeParser;
use uuid::Uuid;

pub(super) struct DraftSnapshot {
    pub(super) text: String,
    title: String,
    target: EditorTarget,
    work_id: Option<String>,
}

pub struct BbcodeEditorState {
    pub draft: String,
    pub target: EditorTarget,
    pub toolbar: Toolbar,
    /// Title input for the active or next saved work.
    pub title_input: String,
    /// ID of the currently loaded saved work, if any.
    pub active_work_id: Option<String>,
    /// Locally persisted works sorted by most recently updated.
    pub saved_works: Vec<SavedWork>,
    pub works_loaded: bool,
    pub(super) load_error: Option<String>,
    /// Whether the collapsible Saved Works panel is open.
    pub show_saved_panel: bool,
    /// Filter query inside the Saved Works panel.
    pub saved_filter: String,
    /// Saved work ID awaiting inline delete confirmation.
    pub confirm_delete_id: Option<String>,
    /// Previous draft snapshot so Clear, New, Load, or Load My Profile can be undone in one click.
    pub(super) undo_draft: Option<DraftSnapshot>,
    /// Set when the user clicks "Load My Profile" and we are waiting for the profile fetch.
    pub pending_profile_load: bool,
    /// Transient status banner `(message, is_error, expires_at_secs)`.
    pub status: Option<(String, bool, f64)>,
    cached_source: String,
    cached_preview: Option<PreparedText>,
}

impl Default for BbcodeEditorState {
    fn default() -> Self {
        Self {
            draft: String::new(),
            target: EditorTarget::Profile,
            toolbar: Toolbar::default(),
            title_input: String::new(),
            active_work_id: None,
            saved_works: Vec::new(),
            works_loaded: false,
            load_error: None,
            show_saved_panel: false,
            saved_filter: String::new(),
            confirm_delete_id: None,
            undo_draft: None,
            pending_profile_load: false,
            status: None,
            cached_source: String::new(),
            cached_preview: None,
        }
    }
}

impl BbcodeEditorState {
    pub fn ensure_loaded(&mut self) {
        if !self.works_loaded && self.load_error.is_none() {
            self.load_from(&storage::works_path());
        }
    }

    pub(super) fn load_from(&mut self, path: &std::path::Path) {
        match storage::load_works_from(path) {
            Ok(works) => {
                self.saved_works = works;
                self.works_loaded = true;
                self.load_error = None;
            }
            Err(error) => {
                self.works_loaded = false;
                self.load_error = Some(error);
            }
        }
    }

    /// Return the parsed & prepared Standard-mode preview, reparsing only when `draft` changes.
    pub(super) fn prepared_preview(&mut self) -> &PreparedText {
        if self.cached_preview.is_none() || self.cached_source != self.draft {
            let nodes = BBCodeParser::standard().parse(&self.draft);
            self.cached_source.clone_from(&self.draft);
            self.cached_preview = Some(PreparedText::new(&nodes));
        }
        self.cached_preview.as_ref().expect("preview initialized")
    }

    fn switch_draft(&mut self, next: DraftSnapshot) {
        self.pending_profile_load = false;
        self.confirm_delete_id = None;
        let current = DraftSnapshot {
            text: std::mem::replace(&mut self.draft, next.text),
            title: std::mem::replace(&mut self.title_input, next.title),
            target: std::mem::replace(&mut self.target, next.target),
            work_id: std::mem::replace(&mut self.active_work_id, next.work_id),
        };
        if !current.text.is_empty() || !current.title.is_empty() || current.work_id.is_some() {
            self.undo_draft = Some(current);
        }
    }

    pub(super) fn replace_draft(&mut self, next: String) {
        if self.draft != next {
            self.switch_draft(DraftSnapshot {
                text: next,
                title: self.title_input.clone(),
                target: self.target,
                work_id: self.active_work_id.clone(),
            });
        }
    }

    pub(super) fn restore_undo(&mut self) -> bool {
        let Some(mut prev) = self.undo_draft.take() else {
            return false;
        };
        // A deleted work can still be recovered as an unsaved draft.
        prev.work_id = prev
            .work_id
            .filter(|id| self.saved_works.iter().any(|w| &w.id == id));
        self.switch_draft(prev);
        true
    }

    pub(super) fn is_active_work_dirty(&self) -> bool {
        let Some(id) = self.active_work_id.as_deref() else {
            return false;
        };
        let Some(work) = self.saved_works.iter().find(|w| w.id == id) else {
            return false;
        };
        work.content != self.draft
            || work.target != self.target
            || work.title != self.title_input.trim()
    }

    fn resolved_title(&self) -> String {
        let trimmed = self.title_input.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
        format!(
            "{} — {}",
            self.target.label(),
            Local::now().format("%b %-d %H:%M")
        )
    }

    /// Save into the active work (updating in place) or create a new entry if none is active.
    pub(super) fn save_work(&mut self, as_new: bool, now_secs: f64) {
        let path = storage::works_path();
        self.save_work_at(as_new, now_secs, &path);
    }

    pub(super) fn save_work_at(&mut self, as_new: bool, now_secs: f64, path: &std::path::Path) {
        if !self.works_loaded {
            return;
        }
        let title = self.resolved_title();
        let id = self
            .active_work_id
            .clone()
            .filter(|_| !as_new)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let mut works = self.saved_works.clone();
        works.retain(|w| w.id != id);
        works.push(SavedWork {
            id: id.clone(),
            title: title.clone(),
            target: self.target,
            content: self.draft.clone(),
            updated_at: Local::now().timestamp(),
        });
        storage::sort_works(&mut works);
        if let Err(error) = storage::save_works_to(path, &self.saved_works, &works) {
            self.set_status(error, true, now_secs + 5.0);
            return;
        }
        self.saved_works = works;
        self.active_work_id = Some(id);
        self.title_input = title.clone();
        self.confirm_delete_id = None;
        self.set_status(format!("✓ Saved \"{title}\""), false, now_secs + 3.0);
    }

    pub(super) fn load_work(&mut self, id: &str, now_secs: f64) -> bool {
        let Some(work) = self.saved_works.iter().find(|w| w.id == id).cloned() else {
            return false;
        };
        self.switch_draft(DraftSnapshot {
            text: work.content,
            title: work.title.clone(),
            target: work.target,
            work_id: Some(work.id),
        });
        self.set_status(format!("Loaded \"{}\"", work.title), false, now_secs + 3.0);
        true
    }

    pub(super) fn delete_work(&mut self, id: &str, now_secs: f64) -> bool {
        let path = storage::works_path();
        self.delete_work_at(id, now_secs, &path)
    }

    pub(super) fn delete_work_at(
        &mut self,
        id: &str,
        now_secs: f64,
        path: &std::path::Path,
    ) -> bool {
        let Some(pos) = self.saved_works.iter().position(|w| w.id == id) else {
            return false;
        };
        if !self.works_loaded {
            return false;
        }
        let mut works = self.saved_works.clone();
        let removed = works.remove(pos);
        if let Err(error) = storage::save_works_to(path, &self.saved_works, &works) {
            self.set_status(error, true, now_secs + 5.0);
            return false;
        }
        self.saved_works = works;
        if self.active_work_id.as_deref() == Some(id) {
            self.active_work_id = None;
        }
        self.confirm_delete_id = None;
        self.set_status(
            format!("Deleted \"{}\"", removed.title),
            false,
            now_secs + 3.0,
        );
        true
    }

    pub(super) fn start_new_work(&mut self, now_secs: f64) {
        self.switch_draft(DraftSnapshot {
            text: String::new(),
            title: String::new(),
            target: self.target,
            work_id: None,
        });
        self.set_status("Started a new blank draft", false, now_secs + 2.5);
    }

    pub(super) fn set_status(&mut self, msg: impl Into<String>, is_error: bool, expires_at: f64) {
        self.status = Some((msg.into(), is_error, expires_at));
    }

    pub(super) fn active_status(&mut self, now_secs: f64) -> Option<(&str, bool)> {
        if self
            .status
            .as_ref()
            .is_some_and(|(_, _, until)| now_secs >= *until)
        {
            self.status = None;
        }
        self.status.as_ref().map(|(m, err, _)| (m.as_str(), *err))
    }

    pub fn release_cached_preview(&mut self) {
        self.cached_preview = None;
        self.cached_source.clear();
    }
}
