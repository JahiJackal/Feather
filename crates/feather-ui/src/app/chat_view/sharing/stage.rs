use super::*;
use crate::visualiser::comparison::dm::Participant;
use egui::{pos2, vec2, Rect, UiBuilder};

/// Overlay controls use the same UI layer as the stage. Register them after
/// the drag surface so buttons win hit testing without covering the chat.
pub(super) fn overlay(ui: &mut Ui, id: usize, area: Rect, body: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(UiBuilder::new().id_salt(("overlay", id)).max_rect(area));
    child.set_clip_rect(area.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing = vec2(4., 3.);
    child.spacing_mut().button_padding = vec2(5., 3.);
    egui::Frame::popup(child.style())
        .shadow(egui::Shadow::NONE)
        .corner_radius(7.)
        .inner_margin(6.)
        .show(&mut child, body);
}

const GRIP: f32 = 9.;

fn card_height(rect: Rect) -> f32 {
    if rect.width() < 530. {
        88.
    } else {
        65.
    }
}

impl Panel {
    fn stage_area(
        &mut self,
        ui: &mut Ui,
        palette: &crate::theme::ThemePalette,
    ) -> (Rect, egui::Response) {
        if self.floating {
            // The window owns both resize axes. Keep the docked height for later.
            return ui.allocate_exact_size(ui.available_size(), egui::Sense::drag());
        }
        let room = ui.available_height();
        let maximum = (room - 285.).max(315.).min((room - 205.).max(196.));
        let size = vec2(ui.available_width(), maximum * self.height_fraction);
        let (id, mut stage) = ui.allocate_space(size);
        let mut edge = stage;
        edge.min.y = stage.bottom() - GRIP;
        stage.max.y = edge.top();
        let pan = ui.interact(stage, id, egui::Sense::drag());
        let grip = ui
            .interact(edge, id.with("height"), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text("Drag to resize the visualiser");
        if grip.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            if let Some(pos) = grip.interact_pointer_pos() {
                self.height_fraction =
                    ((pos.y + GRIP * 0.5 - stage.top()) / maximum).clamp(0.33, 1.);
                ui.ctx().request_repaint();
            }
        }
        let color = if grip.hovered() || grip.dragged() {
            palette.accent
        } else {
            palette.text_muted
        };
        ui.painter().rect_filled(
            egui::Rect::from_center_size(edge.center(), vec2(54., 3.)),
            2.,
            color,
        );
        (stage, pan)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn active(
        &mut self,
        ui: &mut Ui,
        s: &mut Sharing,
        names: [&str; 2],
        images: &mut crate::media::ImageCache,
        general: &fchat_storage::GeneralSettings,
        palette: &crate::theme::ThemePalette,
        due: Option<Instant>,
    ) {
        let (rect, response) = self.stage_area(ui, palette);
        let card_h = card_height(rect);
        let compact = rect.height() < card_h + 135.;
        let mut canvas = rect;
        if !compact {
            canvas.max.y -= card_h - 9.;
        }
        if response.dragged() {
            self.pan = zoom::pan_stage_by_delta(canvas, self.zoom, self.pan, response.drag_delta());
        }
        let heights = s.heights();
        let initial = s.initial_heights();
        let people = std::array::from_fn(|i| {
            let height = ui.ctx().animate_value_with_time(
                ui.id().with(("height", s.session_id(), i)),
                heights[i] as f32,
                if self.animate { 0.55 } else { 0. },
            );
            Participant {
                character: &self.people[i].data,
                view: self.people[i].view,
                scale: height as f64 / initial[i],
            }
        });
        let scene = Comparison::for_dm(
            people,
            s.reference(),
            self.pictures,
            ui.visuals().dark_mode,
            general,
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(
            rect,
            6.,
            if ui.visuals().dark_mode {
                egui::Color32::BLACK
            } else {
                egui::Color32::WHITE
            },
        );
        crate::visualiser::comparison::dm::mark_visible(ui.ctx());
        scene.prepare(ui.ctx(), images, None, None).paint(
            &ui.painter_at(canvas),
            zoom::virtual_stage_rect(canvas, self.zoom, self.pan),
            None,
            None,
        );
        if compact {
            let button = Rect::from_min_size(rect.min + vec2(5., 5.), vec2(78., 26.));
            let mut layer = ui.new_child(UiBuilder::new().max_rect(rect));
            let pip =
                Rect::from_min_size(pos2(rect.right() - 140., rect.top() + 5.), vec2(135., 26.));
            let caption = if self.floating {
                "Dock"
            } else {
                "Picture in Picture"
            };
            if layer.put(pip, egui::Button::new(caption)).clicked() {
                self.toggle_floating();
            }
            if layer.put(button, egui::Button::new("Controls")).clicked() {
                self.controls_open = !self.controls_open;
            }
            if s.due().is_some()
                && layer
                    .put(button.translate(vec2(0., 26.)), egui::Button::new("Undo"))
                    .clicked()
            {
                s.undo();
            }
            let mut open = self.controls_open;
            egui::Window::new("Visualiser controls")
                .id(ui.id().with("compact_controls"))
                .default_pos(rect.left_bottom() + vec2(0., GRIP + 3.))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    let width = rect.width().min(600.);
                    // Reserve preview space so repeated clicks stay on the same button.
                    let height = card_h + 185.;
                    let (area, _) =
                        ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
                    self.stage_controls(ui, area, s, names, palette, due);
                });
            self.controls_open = open;
        } else {
            self.controls_open = false;
            self.stage_controls(ui, rect, s, names, palette, due);
        }
    }

    fn stage_controls(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        s: &mut Sharing,
        names: [&str; 2],
        palette: &crate::theme::ThemePalette,
        due: Option<Instant>,
    ) {
        let w = rect.width();
        let narrow = w < 530.;
        let card_h = card_height(rect);
        let mut canvas = rect;
        canvas.max.y -= card_h - 9.;
        let card_w = ((w - 18.) * 0.5)
            .min(if narrow { 202. } else { 268. })
            .max(1.);
        // Keep the buttons stationary while the figures animate. The left
        // ruler shifts the centre of the plot 44 points to the right.
        let middle = (rect.center().x + 44.).min(rect.right() - card_w - 8.);
        for i in 0..2 {
            let left = if i == 0 {
                middle - card_w - 3.
            } else {
                middle + 3.
            };
            let area = Rect::from_min_size(
                pos2(left, rect.bottom() - card_h),
                vec2(card_w, card_h - 2.),
            );
            overlay(ui, i, area, |ui| {
                ui.set_width((card_w - 15.).max(1.));
                self.figure_controls(ui, s, i, if i == 0 { "You" } else { names[i] }, narrow);
            });
        }
        self.camera_controls(ui, canvas, rect, middle + card_w + 3., palette);
        self.toolbar(ui, rect, s, names, due);
    }
}
