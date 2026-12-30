//! GitHub Releases update checker, changelog viewer, and in-app self-update modal.

mod changelog;
pub mod install;
mod whats_new;
mod windows_zip;

use crate::fonts::bold_font_family;
use crate::modals::show_centered_modal;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Stroke, Vec2};
use fchat_protocol::CLIENT_VERSION;
use serde::Deserialize;
use std::path::PathBuf;
use std::time::Instant;

const GITHUB_OWNER: &str = "JahiJackal";
const GITHUB_REPO: &str = "Feather";

/// Re-check GitHub Releases automatically every 4 hours while Feather stays open.
pub const PERIODIC_UPDATE_CHECK_SECS: u64 = 4 * 60 * 60;

#[derive(Debug, Clone)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub title: String,
    pub changelog: std::sync::Arc<str>,
    pub html_url: String,
    pub published_date: Option<String>,
    pub assets: Vec<ReleaseAsset>,
    pub sha256sums_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateInstallPhase {
    #[default]
    Idle,
    BackingUp,
    Downloading {
        downloaded: u64,
        total: u64,
    },
    Verifying,
    Installing,
    ReadyToRestart {
        relaunch_path: PathBuf,
    },
    Failed(String),
}

impl UpdateInstallPhase {
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::BackingUp | Self::Downloading { .. } | Self::Verifying | Self::Installing
        )
    }
}

#[derive(Debug, Default)]
pub struct UpdateCheckerState {
    whats_new: whats_new::WhatsNew,
    pub checking: bool,
    pub available: Option<ReleaseInfo>,
    pub modal_open: bool,
    /// Feedback shown in Settings after a manual check ("You're up to date!" or error).
    pub manual_status: Option<(String, bool)>,
    pub install_phase: UpdateInstallPhase,
    pub last_checked: Option<Instant>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

/// Parse a semver string like `"v0.7.0"` or `"0.6.1-beta"` into `(major, minor, patch)`.
pub fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let clean = s.trim().trim_start_matches(|c| c == 'v' || c == 'V');
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

/// Returns `true` if `latest_tag` is strictly newer than `current_version`.
pub fn is_newer_version(current_version: &str, latest_tag: &str) -> bool {
    match (parse_semver(current_version), parse_semver(latest_tag)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Query GitHub Releases for the latest release of `JahiJackal/Feather`.
/// When `ignore_version` is `true`, returns the latest release even if it matches or is older than
/// the currently running version (used by Dev Tools to test in-app self-updates end-to-end).
pub async fn check_latest_github_release_with_options(
    ignore_version: bool,
) -> Result<Option<ReleaseInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Feather/{CLIENT_VERSION}"))
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let url = format!("https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest");
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", resp.status()));
    }

    let gh: GhRelease = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GitHub release: {e}"))?;

    if !ignore_version && !is_newer_version(CLIENT_VERSION, &gh.tag_name) {
        return Ok(None);
    }

    let raw_changelog_url = format!(
        "https://raw.githubusercontent.com/{GITHUB_OWNER}/{GITHUB_REPO}/{}/CHANGELOG.md",
        gh.tag_name
    );
    let curated = match client.get(&raw_changelog_url).send().await {
        Ok(r) if r.status().is_success() => r
            .text()
            .await
            .ok()
            .and_then(|md| changelog::between(&md, CLIENT_VERSION, &gh.tag_name)),
        _ => None,
    };

    let changelog = curated
        .or_else(|| {
            gh.body
                .map(|b| b.trim().to_string())
                .filter(|b| !b.is_empty())
        })
        .unwrap_or_else(|| "See the GitHub release page for full release notes.".to_string());

    let published_date = gh
        .published_at
        .as_deref()
        .and_then(|s| s.split('T').next())
        .map(String::from);

    let title = gh
        .name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| format!("Feather {}", gh.tag_name));

    let assets: Vec<ReleaseAsset> = gh
        .assets
        .into_iter()
        .map(|a| ReleaseAsset {
            name: a.name,
            browser_download_url: a.browser_download_url,
            size: a.size,
        })
        .collect();

    let sha256sums_url = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.browser_download_url.clone());

    Ok(Some(ReleaseInfo {
        tag_name: gh.tag_name,
        title,
        changelog: changelog.into(),
        html_url: gh.html_url,
        published_date,
        assets,
        sha256sums_url,
    }))
}

pub enum UpdateModalAction {
    None,
    OpenUrl(String),
    SkipVersion(String),
    StartSelfUpdate {
        release: ReleaseInfo,
        target: install::InstallTarget,
        asset: ReleaseAsset,
    },
    RestartNow(PathBuf),
}

/// Render the centered "Update Available & Changelog" modal with optional one-click self-update.
pub fn render_update_modal(
    ctx: &egui::Context,
    data_dir: &std::path::Path,
    images: &mut crate::media::ImageCache,
    state: &mut UpdateCheckerState,
    connected_chars_count: usize,
    palette: &ThemePalette,
) -> UpdateModalAction {
    if connected_chars_count > 0 {
        state.whats_new.on_login(data_dir, CLIENT_VERSION);
    }
    if state.whats_new.show(ctx, images, palette) || !state.modal_open {
        return UpdateModalAction::None;
    }
    let Some(rel) = state.available.clone() else {
        state.modal_open = false;
        return UpdateModalAction::None;
    };

    let self_update_target = install::detect_install_target(&rel);
    let mut action = UpdateModalAction::None;
    let mut open = true;
    let mut close_clicked = false;
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() * 0.82).clamp(640.0, 860.0);
    let modal_h = (screen.height() * 0.86).clamp(440.0, 820.0);

    show_centered_modal(
        ctx,
        "fchat_rs_update_modal",
        format!("Update Available — {}", rel.title),
        [modal_w, modal_h],
        palette,
        &mut open,
        |ui| {
            // Version badge header
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(
                    palette.success.r(),
                    palette.success.g(),
                    palette.success.b(),
                    26,
                ))
                .stroke(Stroke::new(1.0_f32, palette.success))
                .corner_radius(7.0)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("v{CLIENT_VERSION}  →  {}", rel.tag_name))
                                .family(bold_font_family())
                                .size(14.5)
                                .color(palette.success),
                        );
                        if let Some(date) = &rel.published_date {
                            ui.label(
                                RichText::new(format!("•  Released {date}"))
                                    .small()
                                    .color(palette.text_muted),
                            );
                        }
                    });
                });

            ui.add_space(10.0);
            let footer = if matches!(state.install_phase, UpdateInstallPhase::Idle) {
                52.0
            } else {
                112.0
            };
            changelog::show(ui, images, &rel.changelog, &rel.tag_name, footer, palette);

            // Live download / verify / install progress or restart banner
            match &state.install_phase {
                UpdateInstallPhase::Idle => {}
                UpdateInstallPhase::BackingUp => {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Creating pre-update backup of settings...")
                                .small()
                                .color(palette.text_muted),
                        );
                    });
                }
                UpdateInstallPhase::Downloading { downloaded, total } => {
                    ui.add_space(8.0);
                    let frac = if *total > 0 {
                        (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let dl_mb = *downloaded as f64 / (1024.0 * 1024.0);
                    let tot_mb = *total as f64 / (1024.0 * 1024.0);
                    let label = if *total > 0 {
                        format!(
                            "Downloading update... {dl_mb:.1} / {tot_mb:.1} MB ({:.0}%)",
                            frac * 100.0
                        )
                    } else {
                        format!("Downloading update... {dl_mb:.1} MB")
                    };
                    ui.add(egui::ProgressBar::new(frac).text(label).animate(true));
                }
                UpdateInstallPhase::Verifying => {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Verifying SHA-256 checksum...")
                                .small()
                                .color(palette.text_muted),
                        );
                    });
                }
                UpdateInstallPhase::Installing => {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Applying update...")
                                .small()
                                .color(palette.text_muted),
                        );
                    });
                }
                UpdateInstallPhase::ReadyToRestart { .. } => {
                    ui.add_space(8.0);
                    let msg = if connected_chars_count > 0 {
                        format!(
                            "Update installed! Restart Feather to finish ({connected_chars_count} connected character{} will disconnect).",
                            if connected_chars_count == 1 { "" } else { "s" }
                        )
                    } else {
                        "Update installed! Restart Feather to run the new version.".to_string()
                    };
                    ui.label(
                        RichText::new(msg)
                            .small()
                            .family(bold_font_family())
                            .color(palette.success),
                    );
                }
                UpdateInstallPhase::Failed(err) => {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("Update failed: {err}"))
                            .small()
                            .color(palette.danger),
                    );
                }
            }

            ui.add_space(10.0);
            let is_busy = state.install_phase.is_busy();
            ui.horizontal(|ui| {
                if let UpdateInstallPhase::ReadyToRestart { relaunch_path } = &state.install_phase {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("↻ Restart Feather Now")
                                    .family(bold_font_family())
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.success)
                            .min_size(Vec2::new(175.0, 30.0)),
                        )
                        .clicked()
                    {
                        action = UpdateModalAction::RestartNow(relaunch_path.clone());
                    }
                } else if let Some((target, asset)) = self_update_target {
                    let btn_txt = if matches!(state.install_phase, UpdateInstallPhase::Failed(_)) {
                        "↻ Retry Download & Install"
                    } else {
                        "⬇ Download & Install"
                    };
                    if ui
                        .add_enabled(
                            !is_busy,
                            egui::Button::new(
                                RichText::new(btn_txt)
                                    .family(bold_font_family())
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.accent)
                            .min_size(Vec2::new(175.0, 30.0)),
                        )
                        .clicked()
                    {
                        action = UpdateModalAction::StartSelfUpdate {
                            release: rel.clone(),
                            target,
                            asset,
                        };
                    }
                    if ui.button("🌐 Release Page").clicked() {
                        action = UpdateModalAction::OpenUrl(rel.html_url.clone());
                    }
                } else {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("🌐 Open Release Page")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.accent)
                            .min_size(Vec2::new(165.0, 30.0)),
                        )
                        .clicked()
                    {
                        action = UpdateModalAction::OpenUrl(rel.html_url.clone());
                    }
                }

                if ui
                    .add_enabled(!is_busy, egui::Button::new("Remind Me Later"))
                    .clicked()
                {
                    close_clicked = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !is_busy,
                            egui::Button::new(
                                RichText::new("Skip This Version")
                                    .small()
                                    .color(palette.text_muted),
                            ),
                        )
                        .clicked()
                    {
                        action = UpdateModalAction::SkipVersion(rel.tag_name.clone());
                        close_clicked = true;
                    }
                });
            });
        },
    );

    if (!open || close_clicked || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
        && !state.install_phase.is_busy()
    {
        state.modal_open = false;
    }

    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_comparison() {
        assert!(is_newer_version("0.6.0", "v0.7.0"));
        assert!(is_newer_version("0.6.0", "v0.6.1"));
        assert!(is_newer_version("0.6.0", "1.0.0"));
        assert!(!is_newer_version("0.6.0", "v0.6.0"));
        assert!(!is_newer_version("0.6.0", "v0.5.9"));
    }
}
