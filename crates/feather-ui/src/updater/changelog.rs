use super::parse_semver;
use crate::fonts::bold_font_family;
use crate::media::{fit_media_size, ImageCache, MediaStatus};
use crate::theme::ThemePalette;
use egui::{RichText, ScrollArea, Stroke};

/// Keep release headings and dates in the file's newest-first order.
/// Dev Tools can also preview a single same-version or older release.
pub(super) fn between(md: &str, from: &str, to: &str) -> Option<String> {
    let start = parse_semver(from)?;
    let end = parse_semver(to)?;
    let mut notes = String::new();
    let mut include = false;
    let mut target_section = false;
    let mut found_end = false;
    for line in md.lines() {
        if let Some(header) = line.strip_prefix("## [") {
            let version = header.split_once(']').and_then(|(v, _)| parse_semver(v));
            target_section = version == Some(end);
            include = version.is_some_and(|v| v == end || (start < v && v < end));
        } else if target_section && !line.trim().is_empty() && line.trim() != "---" {
            found_end = true;
        }
        if include && line.trim() != "---" {
            notes.push_str(line);
            notes.push('\n');
        }
    }
    found_end.then_some(notes)
}

pub(super) fn show(
    ui: &mut egui::Ui,
    images: &mut ImageCache,
    md: &str,
    tag: &str,
    footer: f32,
    palette: &ThemePalette,
) {
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(8.0)
        .inner_margin(14)
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(("release_notes", tag))
                .auto_shrink([false, false])
                .max_height((ui.available_height() - footer).max(40.0))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 12.0).max(1.0));
                    render_markdown_changelog(ui, images, md, tag, palette);
                });
        });
}

/// Clean lightweight markdown renderer for GitHub / Keep-a-Changelog release notes.
fn render_markdown_changelog(
    ui: &mut egui::Ui,
    images: &mut ImageCache,
    md: &str,
    tag: &str,
    palette: &ThemePalette,
) {
    ui.spacing_mut().item_spacing.y = 4.0;
    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            ui.add_space(3.0);
            continue;
        }
        if let Some((src, alt)) = picture(trimmed) {
            draw_picture(ui, images, src, alt, tag, palette);
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            ui.add_space(4.0);
            ui.label(
                RichText::new(h)
                    .family(bold_font_family())
                    .size(16.0)
                    .color(palette.accent_hover),
            );
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            if let Some((version, date)) = h.strip_prefix('[').and_then(|s| s.split_once(']')) {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Feather {version}"))
                            .family(bold_font_family())
                            .size(20.0)
                            .color(palette.text_primary),
                    );
                    ui.label(
                        RichText::new(date.trim_start_matches(" - ")).color(palette.text_muted),
                    );
                });
                ui.separator();
                continue;
            }
            ui.label(
                RichText::new(h)
                    .family(bold_font_family())
                    .size(20.0)
                    .color(palette.text_primary),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            let indent = if raw_line.starts_with("  ") {
                16.0
            } else {
                4.0
            };
            ui.horizontal_top(|ui| {
                ui.add_space(indent);
                ui.label(RichText::new("•").color(palette.accent_hover));
                render_inline_bold_text(ui, item, palette);
            });
        } else {
            render_inline_bold_text(ui, trimmed, palette);
        }
    }
}

fn render_inline_bold_text(ui: &mut egui::Ui, line: &str, palette: &ThemePalette) {
    let mut job = egui::text::LayoutJob::default();
    let normal_fmt = egui::TextFormat {
        font_id: egui::FontId::proportional(13.0),
        color: palette.text_primary,
        ..Default::default()
    };
    let bold_fmt = egui::TextFormat {
        font_id: egui::FontId::new(13.0, bold_font_family()),
        color: palette.text_primary,
        ..Default::default()
    };
    let code_fmt = egui::TextFormat {
        font_id: egui::FontId::monospace(12.0),
        color: palette.accent_hover,
        ..Default::default()
    };

    let mut bold = false;
    for part in line.split("**") {
        if bold {
            job.append(part, 0.0, bold_fmt.clone());
        } else {
            let mut in_code = false;
            for cpart in part.split('`') {
                job.append(
                    cpart,
                    0.0,
                    if in_code {
                        code_fmt.clone()
                    } else {
                        normal_fmt.clone()
                    },
                );
                in_code = !in_code;
            }
        }
        bold = !bold;
    }
    ui.add(egui::Label::new(job).wrap());
}

fn picture(line: &str) -> Option<(&str, &str)> {
    if let Some(md) = line.strip_prefix("![") {
        let (alt, src) = md.strip_suffix(')')?.split_once("](")?;
        return Some((src, alt));
    }
    let html = line.strip_prefix("<img ")?;
    let attr = |key: &str| {
        let value = html.split_once(key)?.1;
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        Some(value[1..].split_once(quote)?.0)
    };
    Some((attr("src=")?, attr("alt=").unwrap_or_default()))
}

fn picture_url(src: &str, tag: &str) -> Option<String> {
    let root = format!(
        "https://raw.githubusercontent.com/{}/{}/",
        super::GITHUB_OWNER,
        super::GITHUB_REPO
    );
    let path = src.strip_prefix("./").unwrap_or(src);
    let path = if path.starts_with("assets/changelog/") {
        format!("{tag}/{path}")
    } else {
        src.strip_prefix(&root)?.to_owned()
    };
    let (_, asset) = path.split_once("/assets/changelog/")?;
    if path.contains("..")
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
        || !matches!(
            asset.rsplit_once('.')?.1,
            "png" | "jpg" | "jpeg" | "webp" | "gif"
        )
    {
        return None;
    }
    Some(format!("{root}{path}"))
}

fn draw_picture(
    ui: &mut egui::Ui,
    images: &mut ImageCache,
    src: &str,
    alt: &str,
    tag: &str,
    palette: &ThemePalette,
) {
    let description = if alt.is_empty() {
        "Release screenshot"
    } else {
        alt
    };
    let Some(url) = picture_url(src, tag) else {
        ui.colored_label(palette.text_muted, description);
        return;
    };
    let width = ui.available_width();
    let size = fit_media_size(
        images.known_media_size(&url).unwrap_or([720, 320]),
        width,
        460.0,
    );
    let rect = egui::Rect::from_min_size(ui.next_widget_position(), egui::vec2(width, size.y));
    if !ui.is_rect_visible(rect) {
        ui.allocate_space(rect.size());
        return;
    }
    match images.get_or_load_media(ui.ctx(), &url) {
        MediaStatus::Ready { texture, .. } => {
            let bounds = egui::Rect::from_center_size(rect.center(), size);
            if ui
                .put(
                    bounds,
                    egui::Image::new((texture.id(), size))
                        .corner_radius(6.0)
                        .sense(egui::Sense::click()),
                )
                .on_hover_text(format!("{description}\nOpen full image in browser"))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
        MediaStatus::Loading => {
            ui.allocate_space(rect.size());
            egui::Spinner::new().paint_at(
                ui,
                egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(24.0)),
            );
        }
        MediaStatus::NotMedia => {
            ui.colored_label(palette.text_muted, description);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_excludes_start_unreleased_and_future() {
        let md = "## [Unreleased]\ndraft\n## [0.11.0]\nfuture\n## [0.10.1] - today\npatch\n---\n## [0.10.0]\nminor\n## [0.9.9]\nold";
        assert_eq!(
            between(md, "0.9.9", "v0.10.1").unwrap(),
            "## [0.10.1] - today\npatch\n## [0.10.0]\nminor\n"
        );
        assert_eq!(
            between(md, "0.10.0", "v0.10.0").unwrap(),
            "## [0.10.0]\nminor\n"
        );
        assert!(between(md, "0.9.9", "v0.12.0").is_none());
    }

    #[test]
    fn screenshots_use_release_tag_or_pinned_repository_url() {
        let (src, alt) = picture("![Editor](assets/changelog/v1/editor.png)").unwrap();
        assert_eq!(alt, "Editor");
        let url = picture_url(src, "v1").unwrap();
        assert_eq!(url, "https://raw.githubusercontent.com/JahiJackal/Feather/v1/assets/changelog/v1/editor.png");
        let html = format!(r#"<img src="{url}" width="740" alt="Preview">"#);
        let (src, alt) = picture(&html).unwrap();
        assert_eq!(alt, "Preview");
        assert_eq!(picture_url(src, "v2"), Some(url));
        assert!(picture_url("https://example.org/image.png", "v1").is_none());
        assert!(picture_url("assets/changelog/../secret.png", "v1").is_none());
    }

    #[test]
    fn viewer_paints_cached_picture_at_fitted_aspect_ratio() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut images = ImageCache::new(
            reqwest::Client::new(),
            runtime.handle().clone(),
            dir.path().into(),
        );
        let url = picture_url("assets/changelog/test.png", "v1").unwrap();
        images.insert_test_texture(&ctx, &url, [1200, 600]);
        let id = images.get_or_load(&ctx, &url).unwrap().id();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 480.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(
                        ui,
                        &mut images,
                        "![Preview](assets/changelog/test.png)",
                        "v1",
                        52.,
                        &palette,
                    );
                });
            },
        );
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        let bounds = primitives
            .iter()
            .find_map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == id => {
                    Some(mesh.calc_bounds())
                }
                _ => None,
            })
            .unwrap();
        assert!(bounds.width() < 640. && bounds.width() > 500.);
        assert!((bounds.aspect_ratio() - 2.).abs() < 0.02);
    }
}
