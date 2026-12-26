//! Inline chat embed renderer for shareable Visualiser comparison BBCodes
//! (`[i=fvis1://<payload>]<summary>[/i]`).
//!
//! Renders a live mini preview of the comparison stage directly inside the conversation
//! along with an **"Open in visualiser"** button.

use super::{
    comparison::Comparison,
    share::{apply_snapshot_to_state, decode_visualiser_snapshot},
    VisualizeState,
};
use crate::{media::ImageCache, theme::ThemePalette};
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use std::{collections::HashMap, sync::Arc};

#[derive(Default, Clone)]
struct Cache {
    clock: u64,
    entries: HashMap<String, (u64, Option<Arc<Comparison>>)>,
}

impl Cache {
    fn lookup(&mut self, payload: &str) -> Option<Arc<Comparison>> {
        self.clock += 1;
        if let Some((last, scene)) = self.entries.get_mut(payload) {
            *last = self.clock;
            return scene.clone();
        }
        let scene = decode_visualiser_snapshot(payload).map(|snap| {
            let mut state = VisualizeState::default();
            apply_snapshot_to_state(&mut state, snap);
            Arc::new(Comparison::for_inline(&state))
        });
        if self.entries.len() >= 256 {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (time, _))| *time)
                .map(|(key, _)| key.clone())
            {
                self.entries.remove(&oldest);
            }
        }
        self.entries
            .insert(payload.to_owned(), (self.clock, scene.clone()));
        scene
    }
}

pub const MAX_WIDTH: f32 = 520.0;
pub fn render_visualiser_chat_embed(
    ui: &mut Ui,
    payload: &str,
    summary: &str,
    base_font_size: f32,
    palette: &ThemePalette,
    images: &mut ImageCache,
    allow_embeds: bool,
) -> (egui::Rect, bool) {
    let scene = if allow_embeds && ui.available_width() >= 260.0 {
        ui.ctx().data_mut(|data| {
            data.get_temp_mut_or_default::<Cache>(egui::Id::new("visualiser_scenes"))
                .lookup(payload)
        })
    } else {
        None
    };
    let Some(scene) = scene else {
        let resp = ui
            .add(
                egui::Button::new(
                    RichText::new("📏 Open in visualiser")
                        .size(base_font_size * 0.92)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(palette.accent)
                .corner_radius(5.0),
            )
            .on_hover_text(format!("{summary}\nClick to open in Feather Visualiser"));
        return (resp.rect, resp.clicked());
    };

    let inner_w = ui.available_width().min(MAX_WIDTH) - 18.0;
    let stage_h = (inner_w * 0.56).clamp(180.0, 276.0);
    let mut clicked_open = false;

    let frame_resp = egui::Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.vertical(|ui| {
                let (stage_rect, stage_resp) =
                    ui.allocate_exact_size(Vec2::new(inner_w, stage_h), Sense::click());
                let painter = ui.painter_at(stage_rect);

                if ui.is_rect_visible(stage_rect) {
                    scene
                        .prepare(ui.ctx(), images, None, None)
                        .paint(&painter, stage_rect, None, None);
                }

                if stage_resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Click to open in Feather Visualiser")
                    .clicked()
                {
                    clicked_open = true;
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let btn_w = 136.0_f32;
                    let text_max_w = (inner_w - btn_w - 8.0).max(80.0);
                    ui.add_sized(
                        Vec2::new(text_max_w, 24.0),
                        egui::Label::new(
                            RichText::new(summary)
                                .size((base_font_size * 0.88).max(11.0))
                                .color(palette.text_muted),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn = egui::Button::new(
                            RichText::new("📏 Open in visualiser")
                                .size((base_font_size * 0.88).max(11.0))
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(palette.accent)
                        .corner_radius(5.0);
                        if ui
                            .add(btn)
                            .on_hover_text("Open this comparison in the interactive Visualiser")
                            .clicked()
                        {
                            clicked_open = true;
                        }
                    });
                });
            });
        });

    (frame_resp.response.rect, clicked_open)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_evicts_only_the_least_recently_used_entry() {
        let mut c = Cache::default();
        for i in 0..256 {
            c.lookup(&i.to_string());
        }
        c.lookup("0");
        c.lookup("256");
        assert_eq!(c.entries.len(), 256);
        assert!(c.entries.contains_key("0"));
        assert!(!c.entries.contains_key("1"));
    }
}
