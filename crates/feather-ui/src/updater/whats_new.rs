use super::{changelog, install, is_newer_version, parse_semver};
use crate::{media::ImageCache, modals::show_centered_modal, theme::ThemePalette};
use fchat_protocol::CLIENT_VERSION;
use std::{fs, io::Write, path::Path};

const HISTORY: &str = include_str!("../../../../CHANGELOG.md");
const MARKER: &str = "last_login_version";

#[derive(Debug, Default)]
pub(super) enum WhatsNew {
    #[default]
    Waiting,
    Open {
        previous: String,
        notes: String,
    },
    Done,
}

impl WhatsNew {
    pub(super) fn on_login(&mut self, dir: &Path, current: &str) {
        if !matches!(self, Self::Waiting) {
            return;
        }
        *self = Self::Done;
        let marker = dir.join(MARKER);
        // A prior login takes precedence if several updates happened between logins.
        let saved = fs::read_to_string(&marker).ok();
        if saved.as_deref() == Some(current) {
            return;
        }
        let previous = saved.filter(|v| parse_semver(v).is_some()).or_else(|| {
            let receipt = install::load_update_receipt(dir)?;
            (parse_semver(&receipt.tag) == parse_semver(current)).then_some(receipt.from_version)
        });
        if let Err(err) = save_version(dir, current) {
            tracing::warn!("Could not save last login version: {err}");
        }
        if let Some(previous) = previous.filter(|v| is_newer_version(v, current)) {
            let notes = changelog::between(HISTORY, &previous, current).unwrap_or_else(|| {
                format!("Feather v{current} is installed. Release notes are unavailable.")
            });
            *self = Self::Open { previous, notes };
        }
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        images: &mut ImageCache,
        palette: &ThemePalette,
    ) -> bool {
        let Self::Open { previous, notes } = self else {
            return false;
        };
        let mut open = true;
        let mut done = false;
        show_centered_modal(
            ctx,
            "feather_whats_new",
            "What's new?",
            [860.0, 800.0],
            palette,
            &mut open,
            |ui| {
                ui.colored_label(
                    palette.success,
                    format!("Updated from v{previous} to v{CLIENT_VERSION}"),
                );
                ui.add_space(6.0);
                changelog::show(
                    ui,
                    images,
                    notes,
                    &format!("v{CLIENT_VERSION}"),
                    52.0,
                    palette,
                );
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    done = ui
                        .add(
                            egui::Button::new("Continue to chat").min_size(egui::vec2(144.0, 30.0)),
                        )
                        .clicked();
                });
            },
        );
        if !open || done || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            *self = Self::Done;
        }
        true
    }
}

fn save_version(dir: &Path, version: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(version.as_bytes())?;
    file.persist(dir.join(MARKER))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn login(dir: &Path, version: &str) -> WhatsNew {
        let mut state = WhatsNew::default();
        state.on_login(dir, version);
        state
    }

    #[test]
    fn fresh_login_then_manual_jump_shows_once_across_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        assert!(matches!(login(path, "0.14.0"), WhatsNew::Done));
        let WhatsNew::Open { notes, .. } = login(path, "0.14.2") else {
            panic!("missing upgrade")
        };
        assert!(notes.contains("## [0.14.2]"));
        assert!(notes.contains("## [0.14.1]"));
        assert!(!notes.contains("## [0.14.0]"));
        assert!(matches!(login(path, "0.14.2"), WhatsNew::Done));
        assert!(matches!(login(path, "0.14.1"), WhatsNew::Done));
    }

    #[test]
    fn first_upgrade_uses_only_matching_receipt_and_keeps_it_for_diagnostics() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        install::save_update_receipt(
            path,
            &install::UpdateReceipt {
                tag: "v0.14.2".into(),
                from_version: "0.13.0".into(),
                from_pid: 1,
                asset_name: String::new(),
                asset_sha256: String::new(),
                installed_at: String::new(),
                target_path: String::new(),
            },
        );
        assert!(matches!(login(path, "0.14.2"), WhatsNew::Open { .. }));
        assert!(matches!(login(path, "0.14.2"), WhatsNew::Done));
        assert!(install::load_update_receipt(path).is_some());
        fs::remove_file(path.join(MARKER)).unwrap();
        assert!(matches!(login(path, "0.14.1"), WhatsNew::Done));
    }
}
