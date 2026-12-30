//! Persistent local storage (`bbcode_works.json`) for saved BBCode Editor works.

use super::{EditorTarget, WORKS_FILENAME};
use serde::{Deserialize, Serialize};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWork {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub target: EditorTarget,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub updated_at: i64,
}

pub fn works_path() -> PathBuf {
    fchat_storage::default_data_dir().join(WORKS_FILENAME)
}

pub fn load_works_from(path: &Path) -> Result<Vec<SavedWork>, String> {
    let raw = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Could not read {}: {e}", path.display())),
    };
    let mut works = serde_json::from_slice::<Vec<SavedWork>>(&raw)
        .map_err(|e| format!("Invalid {}: {e}", path.display()))?;
    let mut ids = std::collections::HashSet::new();
    if works
        .iter()
        .any(|w| w.id.trim().is_empty() || !ids.insert(&w.id))
    {
        return Err(format!(
            "Missing or duplicate work ID in {}",
            path.display()
        ));
    }
    sort_works(&mut works);
    Ok(works)
}

pub fn save_works_to(
    path: &Path,
    previous: &[SavedWork],
    works: &[SavedWork],
) -> Result<(), String> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let write_error = |e: io::Error| format!("Could not save {}: {e}", path.display());
    std::fs::create_dir_all(dir).map_err(write_error)?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(write_error)?;
    serde_json::to_writer_pretty(&mut file, works)
        .map_err(|e| format!("Could not serialize saved works: {e}"))?;
    file.as_file().sync_all().map_err(write_error)?;
    // Refuse to replace a damaged or externally changed library, even after a successful load.
    if load_works_from(path)? != previous {
        return Err("Saved Works changed on disk. Copy your draft and restart Feather.".into());
    }
    file.persist(path).map_err(|e| write_error(e.error))?;
    Ok(())
}

pub fn sort_works(works: &mut [SavedWork]) {
    works.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
}
