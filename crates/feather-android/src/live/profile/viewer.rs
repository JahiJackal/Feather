use super::icons::{chevron, close_x, draw_browser_icon};
use crate::{
    chat::{MUTED, NAVY, PANEL},
    media::Media,
    rich::{bold, SKY, TEXT},
};
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Ui, Vec2};

#[derive(Clone)]
pub(super) struct ViewerItem {
    pub url: String,
    pub caption: String,
    pub dims: Option<(u32, u32)>,
}

pub(in crate::live) struct ImageViewer {
    external: bool,
    items: Vec<ViewerItem>,
    index: usize,
    zoom: f32,
    pan: Vec2,
    swipe_start: Option<Pos2>,
}

impl ImageViewer {
    pub(super) fn single(url: String, caption: String) -> Self {
        Self {
            external: false,
            items: vec![ViewerItem {
                url,
                caption,
                dims: None,
            }],
            index: 0,
            zoom: 1.0,
            pan: Vec2::ZERO,
            swipe_start: None,
        }
    }

    pub(super) fn gallery(items: Vec<ViewerItem>, index: usize) -> Self {
        let len = items.len();
        Self {
            external: false,
            items,
            index: index.min(len.saturating_sub(1)),
            zoom: 1.0,
            pan: Vec2::ZERO,
            swipe_start: None,
        }
    }

    fn step(&mut self, delta: isize) {
        let next = (self.index as isize + delta).clamp(0, self.items.len().saturating_sub(1) as isize)
            as usize;
        if next != self.index {
            self.index = next;
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
        }
    }

    /// Renders the full-screen image visualiser. Returns `(closed, open_in_browser_url)`.
    pub(in crate::live) fn chat(url:String) -> Self {
        Self { external:true, ..Self::single(url,"Chat image".into()) }
    }

    pub(in crate::live) fn show(&mut self, ui: &mut Ui, media: &mut Media) -> (bool, Option<String>) {
        let Some(item) = self.items.get(self.index).cloned() else {
            return (true, None);
        };
        let mut closed = false;
        let mut open_url = None;

        // Top bar: [×]   [N / M]   [↗]
        let (_, bar) = ui.allocate_space(vec2(ui.available_width(), 50.0));
        let left = Rect::from_center_size(pos2(bar.left() + 22.0, bar.center().y), vec2(44.0, 44.0));
        if close_x(ui, left, "viewer-close") {
            closed = true;
        }
        let title = if self.items.len() > 1 {
            format!("{} / {}", self.index + 1, self.items.len())
        } else {
            "Image".to_owned()
        };
        ui.painter()
            .text(bar.center(), Align2::CENTER_CENTER, title, bold(17.0), TEXT);
        let right =
            Rect::from_center_size(pos2(bar.right() - 22.0, bar.center().y), vec2(44.0, 44.0));
        let ext_resp = ui.interact(right, ui.id().with("viewer-browser"), Sense::click());
        ui.painter().rect_filled(right, 12, PANEL);
        draw_browser_icon(ui, right.center());
        if ext_resp.clicked() {
            open_url = Some(item.url.clone());
        }

        // Bottom controls reserved first
        let mut stage_rect = ui.available_rect_before_wrap();
        let footer_h = if item.caption.is_empty() && item.dims.is_none() {
            52.0
        } else {
            86.0
        };
        let footer_rect = Rect::from_min_max(
            pos2(stage_rect.left(), (stage_rect.max.y - footer_h).max(stage_rect.min.y)),
            stage_rect.max,
        );
        stage_rect.max.y = (footer_rect.min.y - 6.0).max(stage_rect.min.y + 40.0);

        // Main viewport
        ui.painter().rect_filled(stage_rect, 12, Color32::from_rgb(9, 15, 28));
        let stage_resp = ui.interact(
            stage_rect,
            ui.id().with("viewer-stage"),
            Sense::click_and_drag(),
        );
        if stage_resp.double_clicked() {
            if self.zoom > 1.05 {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            } else {
                self.zoom = 2.2;
            }
        }

        match if self.external {media.chat_image(ui.ctx(),&item.url)} else {media.full_image(ui.ctx(), &item.url, 1280)} {
            Some((tex, [w, h], false)) if w > 0 && h > 0 => {
                let fit = (stage_rect.width() / w as f32).min(stage_rect.height() / h as f32);
                let base_size = vec2(w as f32 * fit, h as f32 * fit);
                let size = base_size * self.zoom;
                if self.zoom > 1.05 && stage_resp.dragged() {
                    self.pan += stage_resp.drag_delta();
                }
                let max_pan_x = ((size.x - stage_rect.width()) * 0.5).max(0.0);
                let max_pan_y = ((size.y - stage_rect.height()) * 0.5).max(0.0);
                self.pan.x = self.pan.x.clamp(-max_pan_x, max_pan_x);
                self.pan.y = self.pan.y.clamp(-max_pan_y, max_pan_y);
                let img_rect = Rect::from_center_size(stage_rect.center() + self.pan, size);
                let painter = ui.painter().with_clip_rect(stage_rect);
                painter.image(
                    tex,
                    img_rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            Some((_, _, true)) => {
                ui.painter().text(
                    stage_rect.center(),
                    Align2::CENTER_CENTER,
                    "Could not load image.",
                    FontId::proportional(15.0),
                    MUTED,
                );
            }
            _ => {
                ui.painter().text(
                    stage_rect.center(),
                    Align2::CENTER_CENTER,
                    "Loading image…",
                    FontId::proportional(15.0),
                    MUTED,
                );
            }
        }

        // Discrete swipe gesture when not zoomed in
        if self.zoom <= 1.05 && self.items.len() > 1 {
            if stage_resp.drag_started() {
                self.swipe_start = ui.input(|i| i.pointer.interact_pos());
            }
            if stage_resp.drag_stopped() {
                if let (Some(start), Some(end)) =
                    (self.swipe_start.take(), ui.input(|i| i.pointer.interact_pos()))
                {
                    let delta = end - start;
                    if delta.x.abs() >= 56.0 && delta.x.abs() > delta.y.abs() * 1.3 {
                        self.step(if delta.x < 0.0 { 1 } else { -1 });
                    }
                }
            }
        } else {
            self.swipe_start = None;
        }

        // Prev / Next edge arrows for multi-image galleries
        if self.items.len() > 1 {
            let prev_rect = Rect::from_center_size(
                pos2(stage_rect.left() + 24.0, stage_rect.center().y),
                vec2(40.0, 56.0),
            );
            let next_rect = Rect::from_center_size(
                pos2(stage_rect.right() - 24.0, stage_rect.center().y),
                vec2(40.0, 56.0),
            );
            ui.painter()
                .rect_filled(prev_rect, 12, NAVY.gamma_multiply(0.7));
            ui.painter()
                .rect_filled(next_rect, 12, NAVY.gamma_multiply(0.7));
            if chevron(ui, prev_rect, "viewer-prev", false, self.index > 0) {
                self.step(-1);
            }
            if chevron(
                ui,
                next_rect,
                "viewer-next",
                true,
                self.index + 1 < self.items.len(),
            ) {
                self.step(1);
            }
        }

        // Footer: caption + zoom controls
        let mut footer = ui.new_child(egui::UiBuilder::new().max_rect(footer_rect));
        footer.vertical_centered(|ui| {
            if !item.caption.is_empty() || item.dims.is_some() {
                let text = match (&item.caption, item.dims) {
                    (c, Some((w, h))) if !c.is_empty() => format!("{c}   ·   {w}×{h}"),
                    (c, None) => c.clone(),
                    (_, Some((w, h))) => format!("{w}×{h}"),
                };
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(MUTED)).truncate());
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let btn = |ui: &mut Ui, label: &str| {
                    ui.add_sized(
                        [56.0, 36.0],
                        egui::Button::new(RichText::new(label).font(bold(14.0)).color(SKY))
                            .fill(PANEL)
                            .corner_radius(10),
                    )
                    .clicked()
                };
                if btn(ui, "−") {
                    self.zoom = (self.zoom - 0.5).max(1.0);
                    if self.zoom <= 1.01 {
                        self.pan = Vec2::ZERO;
                    }
                }
                if btn(ui, &format!("{:.1}×", self.zoom)) {
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                }
                if btn(ui, "+") {
                    self.zoom = (self.zoom + 0.6).min(4.0);
                }
            });
        });

        (closed, open_url)
    }
}
