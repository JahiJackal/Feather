use super::*;
use crate::media::{fit_media_size, MediaStatus};
use crate::profile::gallery_tabs::{resolve_selected_gallery, SelectedGallery};
use egui::{vec2, Rect, Stroke, StrokeKind};
use fchat_protocol::{gallery_image_url, gallery_thumb_url, CharacterImage};

impl FpmSettingsUiState {
    pub(super) fn show_gallery(
        &mut self,
        ctx: &egui::Context,
        field: ImageField,
        profile: Option<&CharacterProfile>,
        loading: bool,
        images: &mut ImageCache,
        p: &ThemePalette,
        actions: &mut Vec<ModalAction>,
    ) {
        let mut open = true;
        let mut close = false;
        let title = format!("Choose a picture  ·  {}", field.title());
        show_centered_modal(
            ctx,
            "metadata_gallery",
            title,
            [840., 610.],
            p,
            &mut open,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    close = ui.button("Cancel").clicked();
                    if let Some(name) = &self.owner {
                        ui.strong(format!("{name}’s gallery"));
                        if ui
                            .add_enabled(!loading, egui::Button::new("Refresh"))
                            .clicked()
                        {
                            actions.push(ModalAction::FetchProfile(name.clone()));
                        }
                    }
                    if loading {
                        ui.spinner();
                    }
                });
                let Some(profile) = profile else {
                    ui.label(if loading {"Loading gallery…"}else{"Gallery unavailable. Refresh your profile or go back and paste an image URL."});
                    return;
                };
                if profile.images.is_empty() {
                    ui.label("This gallery is empty. Go back to paste a direct image URL.");
                    return;
                }
                let mut album = resolve_selected_gallery(
                    &profile.galleries,
                    self.album.or(Some(SelectedGallery::All)),
                );
                if profile.galleries.len() > 1 {
                    let current = profile
                        .galleries
                        .iter()
                        .find(|g| album == SelectedGallery::Gallery(g.id));
                    egui::ComboBox::from_id_salt("album")
                        .selected_text(current.map(|g| g.name.as_str()).unwrap_or("All pictures"))
                        .width(220.)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut album,
                                SelectedGallery::All,
                                format!("All pictures ({})", profile.images.len()),
                            );
                            for g in &profile.galleries {
                                ui.selectable_value(
                                    &mut album,
                                    SelectedGallery::Gallery(g.id),
                                    format!("{} ({})", g.name, g.count),
                                );
                            }
                        });
                }
                self.album = Some(album);
                let pics: Vec<_> = profile
                    .images
                    .iter()
                    .filter(|pic| match album {
                        SelectedGallery::All => true,
                        SelectedGallery::Gallery(id) => pic.gallery_id == Some(id),
                    })
                    .collect();
                ui.small("Click a picture to use its full-size link. Anyone who reads your metadata can open that link.");
                if pics.is_empty() {
                    ui.label("No pictures in this album.");
                    return;
                }
                let url = field.value(&mut self.draft);
                let width = ui.available_width() - 20.;
                let cols = (width / 142.).floor().max(1.) as usize;
                let size = (width / cols as f32 - 8.).floor();
                let row_height = size + 23.;
                egui::ScrollArea::vertical()
                    .id_salt(("metadata_pics", field, album))
                    .show_rows(ui, row_height, pics.len().div_ceil(cols), |ui, rows| {
                        for row in rows {
                            let (line, _) = ui
                                .allocate_exact_size(vec2(width, row_height), egui::Sense::hover());
                            for (col, pic) in pics[row * cols..].iter().take(cols).enumerate() {
                                let rect = Rect::from_min_size(
                                    line.min + vec2((size + 8.) * col as f32, 0.),
                                    vec2(size, row_height),
                                );
                                let response = ui
                                    .interact(
                                        rect,
                                        ui.id().with(("pic", pic.id)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let full = gallery_image_url(pic.id, &pic.extension);
                                let selected = *url == full;
                                let border = if selected {
                                    p.success
                                } else if response.hovered() {
                                    p.accent_hover
                                } else {
                                    p.border
                                };
                                ui.painter().rect_filled(rect, 6., p.sidebar_bg);
                                thumbnail(
                                    ui,
                                    images,
                                    pic,
                                    Rect::from_min_size(rect.min, vec2(size, size)).shrink(5.),
                                    p,
                                );
                                let caption = if selected {
                                    "Selected".to_string()
                                } else {
                                    format!("{} × {}", pic.width, pic.height)
                                };
                                ui.painter().text(
                                    rect.center_bottom() - vec2(0., 13.),
                                    egui::Align2::CENTER_CENTER,
                                    caption,
                                    egui::FontId::proportional(12.),
                                    p.text_primary,
                                );
                                ui.painter().rect_stroke(
                                    rect,
                                    6.,
                                    Stroke::new(
                                        if selected || response.hovered() {
                                            2.0_f32
                                        } else {
                                            1.0_f32
                                        },
                                        border,
                                    ),
                                    StrokeKind::Inside,
                                );
                                if response.clicked() {
                                    *url = full;
                                    close = true;
                                }
                                if !pic.description.is_empty() {
                                    response.on_hover_text(&pic.description);
                                }
                            }
                        }
                    });
            },
        );
        if close || !open {
            self.gallery = None;
        }
    }
}

pub(super) fn thumbnail(
    ui: &Ui,
    images: &mut ImageCache,
    pic: &CharacterImage,
    rect: Rect,
    p: &ThemePalette,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let url = gallery_thumb_url(pic.id, &pic.extension);
    match images.get_or_load_media(ui.ctx(), &url) {
        MediaStatus::Ready { texture, size, .. } => {
            let size = fit_media_size(size, rect.width(), rect.height());
            egui::Image::new((texture.id(), size))
                .corner_radius(4.)
                .paint_at(ui, Rect::from_center_size(rect.center(), size));
        }
        status => {
            let message = if matches!(status, MediaStatus::Loading) {
                "…"
            } else {
                if rect.width() < 70. {
                    "—"
                } else {
                    "No preview"
                }
            };
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                message,
                egui::FontId::proportional(11.),
                p.text_muted,
            );
        }
    }
}
