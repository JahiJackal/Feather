use super::*;
use document::Container;
impl Renderer<'_, '_> {
    pub(super) fn container(
        &mut self,
        ui: &mut Ui,
        kind: &Container,
        body: &PreparedText,
        style: TextStyleState,
    ) {
        let align = style.halign;
        match kind {
            Container::Aligned => {
                let width = ui.available_width().max(40.);
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 0.),
                    egui::Layout::top_down(align),
                    |ui| {
                        ui.set_width(width);
                        self.lines(ui, body, align, None);
                    },
                );
            }
            Container::Quote | Container::Indent => {
                let compact = crate::theme::is_compact(ui.ctx());
                let frame = if matches!(kind, Container::Quote) {
                    egui::Frame::new()
                        .fill(self.ctx.palette.panel_bg)
                        .stroke(Stroke::new(1.0_f32, self.ctx.palette.border))
                        .inner_margin(if compact {
                            egui::Margin::symmetric(6, 2)
                        } else {
                            egui::Margin::symmetric(10, 6)
                        })
                        .corner_radius(if compact { 4. } else { 5. })
                } else {
                    egui::Frame::new().inner_margin(if compact {
                        egui::Margin {
                            left: 14,
                            right: 0,
                            top: 0,
                            bottom: 0,
                        }
                    } else {
                        egui::Margin {
                            left: 24,
                            right: 0,
                            top: 2,
                            bottom: 2,
                        }
                    })
                };
                frame.show(ui, |ui| {
                    self.lines(ui, body, align, None);
                });
            }
            Container::Heading => {
                self.lines(ui, body, align, None);
            }
            Container::Collapse { title, id } => self.collapse(ui, title, body, style, *id),
            Container::Spoiler { id } => {
                let compact = crate::theme::is_compact(ui.ctx());
                let sid = format!("{}:sp:{}", self.ctx.scope_id, id);
                if self.ctx.revealed_spoilers.contains(&sid) {
                    egui::Frame::new()
                        .fill(self.ctx.palette.panel_bg)
                        .inner_margin(if compact {
                            egui::Margin::symmetric(3, 0)
                        } else {
                            egui::Margin::symmetric(4, 1)
                        })
                        .corner_radius(3.)
                        .show(ui, |ui| {
                            self.lines(ui, body, align, None);
                        });
                } else {
                    let btn = ui.add(
                        egui::Button::new(
                            RichText::new(" [click to show spoiler] ")
                                .small()
                                .color(self.ctx.palette.warning),
                        )
                        .fill(self.ctx.palette.panel_bg),
                    );
                    if btn.clicked() {
                        self.ctx.revealed_spoilers.insert(sid);
                    }
                }
            }
        }
    }
    fn collapse(
        &mut self,
        ui: &mut Ui,
        title: &str,
        body: &PreparedText,
        style: TextStyleState,
        id: usize,
    ) {
        ui.end_row();
        let cid = crate::modals::state::scoped_id(
            ui.ctx(),
            ("bbcode_collapse_card", self.ctx.scope_id, id),
        );

        let mut is_open = ui.ctx().data(|d| d.get_temp::<bool>(cid).unwrap_or(false));

        // Noticeable bordered card for [collapse=Title]...[/collapse]
        let card_stroke = if is_open {
            Stroke::new(1.2_f32, self.ctx.palette.accent)
        } else {
            Stroke::new(1.0_f32, self.ctx.palette.border)
        };
        let compact = crate::theme::is_compact(ui.ctx());
        let corner_r = if compact { 4u8 } else { 7u8 };
        let hdr_h = if compact { 22.0 } else { 30.0 };
        let body_pad_x = if compact { 7i8 } else { 12i8 };
        let body_pad_y = if compact { 4i8 } else { 8i8 };
        let card_w = (ui.available_width() - 2.0 * card_stroke.width).max(1.0);
        egui::Frame::new()
            .fill(self.ctx.palette.panel_bg)
            .stroke(card_stroke)
            .corner_radius(corner_r as f32)
            .inner_margin(egui::Margin::same(0))
            .outer_margin(egui::Margin {
                bottom: if compact { 1 } else { 3 },
                ..Default::default()
            })
            .show(ui, |ui| {
                ui.set_width(card_w);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    // Clickable card header strip
                    let (hdr_rect, hdr_resp) =
                        ui.allocate_exact_size(Vec2::new(card_w, hdr_h), Sense::click());
                    let hdr_fill = if hdr_resp.hovered() {
                        self.ctx.palette.panel_bg
                    } else {
                        self.ctx.palette.sidebar_bg
                    };
                    let corner = if is_open {
                        egui::CornerRadius {
                            nw: corner_r,
                            ne: corner_r,
                            sw: 0,
                            se: 0,
                        }
                    } else {
                        egui::CornerRadius::same(corner_r)
                    };
                    ui.painter().rect_filled(hdr_rect, corner, hdr_fill);

                    let chevron = if is_open { "▾" } else { "▸" };
                    let chev_galley = ui.painter().layout_no_wrap(
                        chevron.to_string(),
                        egui::FontId::proportional(14.0),
                        self.ctx.palette.accent_hover,
                    );
                    ui.painter().galley(
                        egui::pos2(
                            hdr_rect.min.x + 10.0,
                            hdr_rect.center().y - chev_galley.size().y * 0.5,
                        ),
                        chev_galley,
                        self.ctx.palette.accent_hover,
                    );

                    let title_text = if title.trim().is_empty() {
                        "Details".to_string()
                    } else {
                        title.to_owned()
                    };
                    let title_max_w = (card_w - 34.0).max(80.0);
                    let title_galley = layout_inline_bbcode_title(
                        ui,
                        &title_text,
                        style,
                        self.ctx.palette,
                        self.ctx.base_font_size,
                        title_max_w,
                    );
                    // Honor the enclosing [center]/[right]/[left] alignment for the title.
                    let title_x = match style.halign {
                        egui::Align::Center => (hdr_rect.center().x - title_galley.size().x * 0.5)
                            .max(hdr_rect.min.x + 26.0),
                        egui::Align::Max => {
                            hdr_rect.min.x + 26.0 + (title_max_w - title_galley.size().x).max(0.0)
                        }
                        _ => hdr_rect.min.x + 26.0,
                    };
                    ui.painter().galley(
                        egui::pos2(title_x, hdr_rect.center().y - title_galley.size().y * 0.5),
                        title_galley,
                        self.ctx.palette.text_primary,
                    );

                    if hdr_resp.clicked() {
                        is_open = !is_open;
                        ui.ctx().data_mut(|d| d.insert_temp(cid, is_open));
                    }

                    if is_open {
                        // Hairline divider between header and card body
                        ui.painter().line_segment(
                            [
                                egui::pos2(hdr_rect.min.x + 1.0, hdr_rect.max.y),
                                egui::pos2(hdr_rect.max.x - 1.0, hdr_rect.max.y),
                            ],
                            Stroke::new(1.0_f32, self.ctx.palette.border),
                        );
                        egui::Frame::NONE
                            .inner_margin(egui::Margin::symmetric(body_pad_x, body_pad_y))
                            .show(ui, |ui| {
                                ui.set_width((card_w - (body_pad_x as f32) * 2.0).max(1.0));
                                self.lines(ui, body, style.halign, None);
                            });
                    }
                });
            });
        ui.end_row();
    }
}
