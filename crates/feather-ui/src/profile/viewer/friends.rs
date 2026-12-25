use super::ProfileView;
use crate::icons::{paint_icon, IconKind};
use crate::media::ImageCache;
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use egui::{ScrollArea, Sense, Ui, Vec2};
use uuid::Uuid;

/// One public list per character tab. A late response after navigation or
/// refresh must never replace the list for a newer request.
#[derive(Default)]
pub(crate) struct FriendsState {
    pub(super) character_id: u64,
    request_id: Uuid,
    result: Option<Result<Vec<String>, String>>,
}

impl FriendsState {
    fn request(&mut self, character_id: u64, actions: &mut Vec<ModalAction>) {
        self.character_id = character_id;
        self.request_id = Uuid::new_v4();
        self.result = None;
        actions.push(ModalAction::FetchProfileFriends {
            character_id,
            request_id: self.request_id,
        });
    }

    pub(crate) fn complete(&mut self, request_id: Uuid, result: Result<Vec<String>, String>) {
        if self.request_id == request_id {
            self.result = Some(result);
        }
    }
}

impl ProfileView<'_> {
    pub(super) fn friends(&mut self, ui: &mut Ui, height: f32) {
        let state = &mut self.modals.profile_friends;
        if state.character_id != self.prof.id {
            state.request(self.prof.id, self.actions);
        }
        match &state.result {
            None => {
                ui.spinner();
            }
            Some(Err(error)) => {
                ui.colored_label(self.palette.danger, error);
                if ui.button("Retry").clicked() {
                    state.request(self.prof.id, self.actions);
                }
            }
            Some(Ok(names)) if names.is_empty() => {
                ui.label("No friends to display.");
            }
            Some(Ok(names)) => grid(
                ui,
                height,
                self.prof.id,
                names,
                self.images,
                self.palette,
                self.actions,
            ),
        }
    }
}

fn grid(
    ui: &mut Ui,
    height: f32,
    id: u64,
    names: &[String],
    images: &mut ImageCache,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    const GAP: f32 = 6.;
    const SIDE: f32 = 64.;
    let scroll = ui.spacing().scroll;
    let width =
        (ui.available_width() - scroll.allocated_width().max(scroll.bar_width + 2.)).max(1.);
    let columns = (((width + GAP) / (SIDE + GAP)).floor() as usize).max(1);
    let side = ((width + GAP) / columns as f32 - GAP)
        .floor()
        .clamp(1., 80.);
    ui.spacing_mut().item_spacing = Vec2::splat(GAP);
    ScrollArea::vertical()
        .id_salt(("profile_friends", id))
        .max_height(height)
        .auto_shrink([false, false])
        .show_rows(ui, side, names.len().div_ceil(columns), |ui, rows| {
            for row in rows {
                ui.horizontal(|ui| {
                    let start = row * columns;
                    for name in &names[start..(start + columns).min(names.len())] {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        if let Some(texture) =
                            images.get_or_load(ui.ctx(), &fchat_protocol::avatar_url(name))
                        {
                            egui::Image::new((texture.id(), rect.size()))
                                .corner_radius(5.)
                                .paint_at(ui, rect);
                        } else {
                            ui.painter().rect_filled(rect, 5., palette.sidebar_bg);
                            paint_icon(
                                ui.painter(),
                                rect.center(),
                                side * 0.55,
                                IconKind::User,
                                palette.text_muted,
                            );
                        }
                        if response.hovered() {
                            ui.painter().rect_stroke(
                                rect,
                                5.,
                                (2., palette.accent_hover),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            actions.push(ModalAction::OpenProfile(name.clone()));
                        }
                    }
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_results_cannot_replace_a_new_list() {
        let mut state = FriendsState::default();
        let mut actions = vec![];
        state.request(1, &mut actions);
        let first = state.request_id;
        state.request(2, &mut actions);
        state.complete(first, Ok(vec!["Alice".into()]));
        assert!(state.result.is_none());
        state.complete(state.request_id, Ok(vec!["Bob".into()]));
        assert_eq!(state.result.unwrap().unwrap(), ["Bob"]);
    }
}
