use crate::media::ImageCache;
use crate::theme::ThemePalette;
use egui::{
    vec2, Color32, Context, CursorIcon, Id, LayerId, Order, Painter, PointerButton, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
use fchat_bbcode::mosaic::Mosaic;
use fchat_storage::GeneralSettings;

const DRAG_STATE_ID: &str = "feather_mosaic_drag";
const CARD_HEIGHT: f32 = 132.0;
const CARD_GAP: f32 = 8.0;

pub(crate) fn save_mosaic_button(ui: &mut Ui, text: &str) -> Option<String> {
    let mosaic = Mosaic::parse(text)?;
    if ui
        .button("Save as mosaic")
        .on_hover_text("Save to Eicon Picker → Mosaics for all characters")
        .clicked()
    {
        ui.close_menu();
        return Some(mosaic.bbcode());
    }
    None
}

pub(crate) fn save_mosaic(general: &mut GeneralSettings, code: String) {
    if !general
        .eicon_mosaics
        .iter()
        .any(|saved| saved.eq_ignore_ascii_case(&code))
    {
        general.eicon_mosaics.insert(0, code);
    }
}

pub(super) enum Action {
    Insert(usize),
    Pin(usize),
    Remove(usize),
    Reorder {
        category: Option<String>,
        from: usize,
        to: usize,
        insert_after: bool,
    },
}

#[derive(Debug, Clone)]
struct ActiveMosaicDrag {
    from_idx: usize,
    code: String,
    category: Option<String>,
}

struct DragTracker {
    active: Option<ActiveMosaicDrag>,
    drop_target: Option<(usize, bool)>,
    started_this_frame: bool,
}

impl DragTracker {
    fn begin(ctx: &Context, enabled: bool, active_category: Option<&str>) -> Self {
        let active = if enabled {
            let existing = ctx.data(|d| d.get_temp::<ActiveMosaicDrag>(Id::new(DRAG_STATE_ID)));
            match existing {
                Some(drag) if drag.category.as_deref() == active_category => Some(drag),
                Some(_) => {
                    ctx.data_mut(|d| d.remove::<ActiveMosaicDrag>(Id::new(DRAG_STATE_ID)));
                    None
                }
                None => None,
            }
        } else {
            ctx.data_mut(|d| d.remove::<ActiveMosaicDrag>(Id::new(DRAG_STATE_ID)));
            None
        };
        Self {
            active,
            drop_target: None,
            started_this_frame: false,
        }
    }

    fn is_dragging(&self) -> bool {
        self.active.is_some()
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_card(
        &mut self,
        ui: &Ui,
        rect: Rect,
        resp: &egui::Response,
        order_idx: usize,
        code: &str,
        active_category: Option<&str>,
        palette: &ThemePalette,
    ) {
        if resp.drag_started_by(PointerButton::Primary) {
            let state = ActiveMosaicDrag {
                from_idx: order_idx,
                code: code.to_owned(),
                category: active_category.map(str::to_owned),
            };
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new(DRAG_STATE_ID), state.clone()));
            self.active = Some(state);
            self.started_this_frame = true;
        }

        let Some(drag) = &self.active else {
            return;
        };

        if drag.from_idx == order_idx {
            ui.painter()
                .rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, 115));
            ui.painter().rect_stroke(
                rect,
                6.0,
                Stroke::new(1.5_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
            return;
        }

        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let hit_rect = rect.expand2(Vec2::splat(CARD_GAP * 0.5));
            if hit_rect.contains(pos) {
                let insert_after = pos.x >= rect.center().x;
                let bar_x = if insert_after {
                    rect.right() + CARD_GAP * 0.5
                } else {
                    rect.left() - CARD_GAP * 0.5
                };
                ui.painter().line_segment(
                    [
                        egui::pos2(bar_x, rect.top()),
                        egui::pos2(bar_x, rect.bottom()),
                    ],
                    Stroke::new(3.0_f32, palette.accent),
                );
                self.drop_target = Some((order_idx, insert_after));
            }
        }
    }

    fn finish(
        self,
        ctx: &Context,
        animated: bool,
        palette: &ThemePalette,
        images: &mut ImageCache,
    ) -> Option<Action> {
        let drag = self.active?;
        let primary_down = ctx.input(|i| i.pointer.primary_down());

        if !primary_down && !self.started_this_frame {
            ctx.data_mut(|d| d.remove::<ActiveMosaicDrag>(Id::new(DRAG_STATE_ID)));
            return self.drop_target.map(|(to, insert_after)| Action::Reorder {
                category: drag.category,
                from: drag.from_idx,
                to,
                insert_after,
            });
        }

        ctx.set_cursor_icon(CursorIcon::Grabbing);
        if let Some(pos) = ctx.pointer_interact_pos() {
            let ghost = Rect::from_center_size(pos, vec2(116.0, 108.0));
            let painter = ctx.layer_painter(LayerId::new(
                Order::Tooltip,
                Id::new("feather_mosaic_drag_ghost"),
            ));
            let bg = Color32::from_rgba_unmultiplied(
                palette.sidebar_bg.r(),
                palette.sidebar_bg.g(),
                palette.sidebar_bg.b(),
                220,
            );
            painter.rect_filled(ghost, 6.0, bg);
            if let Some(mosaic) = Mosaic::parse(&drag.code) {
                paint_preview(
                    ctx,
                    &painter,
                    ghost.shrink(8.0),
                    &mosaic,
                    animated,
                    palette,
                    images,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                );
            }
            painter.rect_stroke(
                ghost,
                6.0,
                Stroke::new(2.0_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        None
    }
}

/// Move the mosaic at `from` before or after `to`. Returns `true` if the order changed.
pub(super) fn reorder_mosaic(
    list: &mut Vec<String>,
    from: usize,
    to: usize,
    insert_after: bool,
) -> bool {
    if from >= list.len() || to >= list.len() || from == to {
        return false;
    }
    let target_after_remove = if from < to { to - 1 } else { to };
    let insert_idx = if insert_after {
        (target_after_remove + 1).min(list.len() - 1)
    } else {
        target_after_remove
    };
    if insert_idx == from {
        return false;
    }
    let item = list.remove(from);
    list.insert(insert_idx, item);
    true
}

/// Match a saved mosaic against a search query.
/// Normal queries match whitespace-separated terms against the mosaic's eicon names
/// (so typing `eicon` does not match the `[eicon]` wrapper tags). Queries containing `[`
/// fall back to case-insensitive substring matching on the raw BBCode.
pub(super) fn matches_query(code: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    if q.contains('[') {
        return code.to_lowercase().contains(&q);
    }
    if let Some(mosaic) = Mosaic::parse(code) {
        let names: Vec<String> = mosaic
            .rows
            .iter()
            .flat_map(|row| row.iter())
            .map(|name| name.to_lowercase())
            .collect();
        q.split_whitespace()
            .all(|term| names.iter().any(|name| name.contains(term)))
    } else {
        code.to_lowercase().contains(&q)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut Ui,
    query: &str,
    reset_grid: bool,
    enter_pressed: bool,
    general: &GeneralSettings,
    category: Option<&fchat_storage::EiconCategory>,
    palette: &ThemePalette,
    images: &mut ImageCache,
) -> Option<Action> {
    let saved = &general.eicon_mosaics;
    if saved.is_empty() {
        ui.add_space(24.);
        ui.vertical_centered(|ui| {
            ui.heading("No saved mosaics");
            ui.add_space(6.);
            ui.label("Select two or more eicons in a message or draft, then right-click and choose “Save as mosaic”.");
        });
        return None;
    }

    let is_searching = !query.trim().is_empty();
    let category = category.filter(|_| !is_searching);
    let can_reorder = !is_searching;
    let active_category = category.map(|c| c.name.as_str());
    // Pairs of `(saved_idx, order_idx)` where `order_idx` indexes either `general.eicon_mosaics`
    // (All) or `category.mosaics` (inside a category).
    let visible: Vec<(usize, usize)> = if is_searching {
        saved
            .iter()
            .enumerate()
            .filter_map(|(idx, code)| matches_query(code, query).then_some((idx, idx)))
            .collect()
    } else if let Some(cat) = category {
        let saved_index: std::collections::HashMap<String, usize> = saved
            .iter()
            .enumerate()
            .map(|(i, code)| (code.to_ascii_lowercase(), i))
            .collect();
        cat.mosaics
            .iter()
            .enumerate()
            .filter_map(|(cat_idx, code)| {
                saved_index
                    .get(&code.to_ascii_lowercase())
                    .map(|&saved_idx| (saved_idx, cat_idx))
            })
            .collect()
    } else {
        (0..saved.len()).map(|idx| (idx, idx)).collect()
    };

    let mut drag = DragTracker::begin(ui.ctx(), can_reorder, active_category);
    if visible.is_empty() {
        ui.add_space(16.0);
        ui.label(
            RichText::new(if is_searching {
                format!("No saved mosaics match “{}”.", query.trim())
            } else {
                "No mosaics in this category.".into()
            })
            .color(palette.text_muted),
        );
        let _ = drag.finish(ui.ctx(), general.animated_eicons, palette, images);
        return None;
    }

    let mut action = None;
    if enter_pressed {
        action = Some(Action::Insert(visible[0].0));
    }

    let scroll = ui.spacing().scroll;
    let width = ui.available_width() - scroll.allocated_width().max(scroll.bar_width + 2.);
    let cols = ((width + CARD_GAP) / 130.).floor().max(1.) as usize;
    let card_size = vec2(
        ((width + CARD_GAP) / cols as f32 - CARD_GAP).floor(),
        CARD_HEIGHT,
    );
    ui.spacing_mut().item_spacing = Vec2::splat(CARD_GAP);
    let mut area = ScrollArea::vertical().id_salt("mosaic_grid");
    if reset_grid {
        area = area.vertical_scroll_offset(0.0);
    }
    area.show_rows(ui, card_size.y, visible.len().div_ceil(cols), |ui, rows| {
        for row in rows {
            ui.horizontal(|ui| {
                for vis_idx in row * cols..((row + 1) * cols).min(visible.len()) {
                    let (idx, order_idx) = visible[vis_idx];
                    let sense = if can_reorder {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    };
                    let (rect, response) = ui.allocate_exact_size(card_size, sense);
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let dragging = drag.is_dragging();
                    let border = if !dragging && response.hovered() {
                        palette.accent
                    } else {
                        palette.border
                    };
                    ui.painter().rect(
                        rect,
                        6.,
                        palette.sidebar_bg,
                        (1., border),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(mosaic) = Mosaic::parse(&saved[idx]) {
                        paint_preview(
                            ui.ctx(),
                            ui.painter(),
                            rect.shrink(8.),
                            &mosaic,
                            general.animated_eicons,
                            palette,
                            images,
                            Color32::WHITE,
                        );
                        if response.clicked() && !dragging {
                            action = Some(Action::Insert(idx));
                        }
                    }
                    if can_reorder {
                        drag.handle_card(
                            ui,
                            rect,
                            &response,
                            order_idx,
                            &saved[idx],
                            active_category,
                            palette,
                        );
                    }
                    response.context_menu(|ui| {
                        if ui.button("Pin to category...").clicked() {
                            action = Some(Action::Pin(idx));
                            ui.close_menu();
                        }
                        if ui.button("Remove mosaic").clicked() {
                            action = Some(Action::Remove(idx));
                            ui.close_menu();
                        }
                    });
                    if !drag.is_dragging() {
                        response.on_hover_ui(|ui| {
                            ui.set_max_width(320.);
                            ui.label(&saved[idx]);
                        });
                    }
                }
            });
        }
    });

    if let Some(reorder_action) =
        drag.finish(ui.ctx(), general.animated_eicons, palette, images)
    {
        action = Some(reorder_action);
    }
    action
}

#[allow(clippy::too_many_arguments)]
fn paint_preview(
    ctx: &Context,
    painter: &Painter,
    bounds: Rect,
    mosaic: &Mosaic<'_>,
    animated: bool,
    palette: &ThemePalette,
    images: &mut ImageCache,
    tint: Color32,
) {
    let width = mosaic.rows.iter().map(Vec::len).max().unwrap_or(1) as f32;
    let height = mosaic.rows.len() as f32;
    let side = (bounds.width() / width)
        .min(bounds.height() / height)
        .min(super::EICON_TILE_SIZE);
    let origin = bounds.center() - vec2(width, height) * (side / 2.);
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let mut textures = images.mosaic_textures(ctx, mosaic, animated).into_iter();
    for (y, row) in mosaic.rows.iter().enumerate() {
        for x in 0..row.len() {
            let tile =
                Rect::from_min_size(origin + vec2(x as f32, y as f32) * side, Vec2::splat(side));
            if let Some(tex) = textures.next().flatten() {
                painter.image(tex.id(), tile, uv, tint);
            } else {
                painter.rect_filled(tile, 0., palette.panel_bg);
            }
        }
    }
}

#[cfg(test)]
#[path = "mosaics_tests.rs"]
mod tests;
