//! Modular chat UI widgets:
//! - Interactive character name label with clear hover feedback (pointer cursor, soft tinted pill,
//!   and animated underline).
//! - Helper for `/me` action sender prefix formatting.
//! - Smooth GPU-gradient typing indicator bar rendered inside the chat feed's bottom dead space.

use crate::fonts::{italic_font_family, text_family};
use crate::theme::ThemePalette;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use fchat_protocol::TypingStatus;

/// Height of the bottom dead space reserved below the newest chat message,
/// giving light breathing room while letting the gradient feather smoothly behind it.
pub const CHAT_BOTTOM_DEAD_SPACE: f32 = 16.0;

/// Render a clickable character name with unmistakable hover feedback:
/// - Hand pointer cursor on hover
/// - Smoothly animated soft rounded pill highlight tinted with the character's name color
/// - Crisp underline on hover (or always when `always_underline` is true)
pub fn clickable_character_name(
    ui: &mut Ui,
    display_text: &str,
    color: Color32,
    font_size: f32,
    italics: bool,
    always_underline: bool,
) -> egui::Response {
    let name = CharacterName::new(ui, display_text, color, font_size, italics);
    let (rect, resp) = ui.allocate_exact_size(name.size(), Sense::click());
    name.paint(ui, rect, resp, always_underline)
}

const NAME_PAD: Vec2 = Vec2::new(4.0, 1.5);

/// Classic chat reserves the width first, then positions the name and its
/// interaction rectangle once the message has supplied its first baseline.
pub(super) struct CharacterName<'a> {
    display_text: &'a str,
    font_id: egui::FontId,
    color: Color32,
    text_size: Vec2,
    baseline: f32,
}

impl<'a> CharacterName<'a> {
    pub fn new(
        ui: &Ui,
        display_text: &'a str,
        color: Color32,
        font_size: f32,
        italics: bool,
    ) -> Self {
        let font_id = egui::FontId::new(font_size, text_family(true, italics));
        let (text_size, baseline) =
            crate::emoji::render::single_line_metrics(ui.ctx(), display_text, &font_id, color);
        Self {
            display_text,
            font_id,
            color,
            text_size,
            baseline,
        }
    }

    pub fn size(&self) -> Vec2 {
        self.text_size + NAME_PAD * 2.0
    }

    pub fn text_padding(&self) -> f32 {
        NAME_PAD.y
    }

    pub fn baseline(&self) -> f32 {
        self.baseline + NAME_PAD.y
    }

    pub fn show_at(self, ui: &Ui, id: egui::Id, pos: Pos2) -> egui::Response {
        let rect = Rect::from_min_size(pos, self.size());
        let resp = ui.interact(rect, id, Sense::click());
        self.paint(ui, rect, resp, false)
    }

    fn paint(
        self,
        ui: &Ui,
        rect: Rect,
        resp: egui::Response,
        always_underline: bool,
    ) -> egui::Response {
        let Self {
            display_text,
            font_id,
            color,
            ..
        } = self;
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();
        let hov_t = ui.ctx().animate_bool_with_time(
            resp.id.with("char_name_hov"),
            hovered || pressed,
            0.11,
        );

        if hov_t > 0.01 {
            let alpha = if pressed {
                (62.0 * hov_t) as u8
            } else {
                (38.0 * hov_t) as u8
            };
            let pill_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
            let pill_stroke = Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                (90.0 * hov_t) as u8,
            );
            ui.painter().rect(
                rect,
                4.5,
                pill_fill,
                Stroke::new(1.0_f32, pill_stroke),
                egui::StrokeKind::Inside,
            );
        }

        let text_pos = rect.min + NAME_PAD;
        let painted_sz = crate::emoji::render::paint_single_line_with_emojis(
            ui.ctx(),
            ui.painter(),
            text_pos,
            display_text,
            &font_id,
            color,
        );

        if always_underline || hov_t > 0.05 {
            let u_alpha = if always_underline {
                210u8
            } else {
                (225.0 * hov_t) as u8
            };
            let u_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), u_alpha);
            let y = (text_pos.y + painted_sz.y - 1.0).min(rect.max.y - 1.0);
            ui.painter().line_segment(
                [
                    Pos2::new(text_pos.x, y),
                    Pos2::new(text_pos.x + painted_sz.x, y),
                ],
                Stroke::new(1.2_f32, u_col),
            );
        }

        resp.on_hover_cursor(CursorIcon::PointingHand)
    }
}

/// Format the inline sender prefix for a `/me` action message.
/// Handles possessive/punctuation continuations (e.g. `"/me's ears perk up"` -> `"Alice's ears perk up"`)
/// as well as normal actions (`"/me does a big stretch"` -> `"Alice does a big stretch"`).
pub fn format_action_sender_prefix(sender: &str, body: &str) -> String {
    let trimmed = body.trim_start();
    let no_space = trimmed.starts_with('\'')
        || trimmed.starts_with('’')
        || trimmed.starts_with(',')
        || trimmed.starts_with('.')
        || trimmed.starts_with('!')
        || trimmed.starts_with('?');
    if no_space {
        sender.to_string()
    } else {
        format!("{sender} ")
    }
}

/// Render a smooth gradient typing indicator bar anchored inside the bottom dead space
/// of a DM chat viewport (`chat_rect`). Uses a vertex-colored `Mesh` for a silky GPU gradient
/// that fades seamlessly into the chat background at the top and glows gently with the theme accent
/// while the partner is typing.
pub fn render_typing_gradient_bar(
    ctx: &egui::Context,
    scroll_id: egui::Id,
    conv_name: &str,
    typing_state: TypingStatus,
    chat_rect: Rect,
    modal_open: bool,
    palette: &ThemePalette,
) {
    let is_active = !modal_open && typing_state != TypingStatus::Clear;
    let fade_id = scroll_id.with("typing_gradient_fade");
    let last_label_id = scroll_id.with("typing_gradient_last_lbl");
    let fade = ctx.animate_bool_with_time(fade_id, is_active, 0.24);

    if is_active {
        let lbl = match typing_state {
            TypingStatus::Typing => format!("{conv_name} is typing"),
            TypingStatus::Paused => format!("{conv_name} has entered text"),
            TypingStatus::Clear => String::new(),
        };
        ctx.data_mut(|d| d.insert_temp(last_label_id, (lbl, typing_state == TypingStatus::Typing)));
    }

    if fade <= 0.01 {
        return;
    }

    let (label_text, animate_dots) = ctx
        .data(|d| d.get_temp::<(String, bool)>(last_label_id))
        .unwrap_or_else(|| (format!("{conv_name} is typing"), true));

    // Slightly taller than CHAT_BOTTOM_DEAD_SPACE so the soft transparent top edge
    // gently feathers into the bottom of the newest message without obscuring it.
    let band_h = 38.0_f32;
    let band_rect = Rect::from_min_max(
        Pos2::new(
            chat_rect.min.x,
            (chat_rect.max.y - band_h).max(chat_rect.min.y),
        ),
        chat_rect.max,
    );

    let t = ctx.input(|i| i.time) as f32;
    let pulse = if animate_dots {
        0.90 + 0.10 * (t * 2.2).sin()
    } else {
        0.82
    };

    let accent = palette.accent;
    let accent_hi = palette.accent_hover;
    let body = palette.body_bg;
    let panel = palette.panel_bg;

    let mix = |a: Color32, b: Color32, ratio: f32, alpha: u8| -> Color32 {
        let r = (a.r() as f32 * (1.0 - ratio) + b.r() as f32 * ratio).round() as u8;
        let g = (a.g() as f32 * (1.0 - ratio) + b.g() as f32 * ratio).round() as u8;
        let bl = (a.b() as f32 * (1.0 - ratio) + b.b() as f32 * ratio).round() as u8;
        Color32::from_rgba_unmultiplied(r, g, bl, alpha)
    };

    // Soft bottom fade in body_bg so scrolling messages stay clean behind the floating pill
    let fade_top = Color32::from_rgba_unmultiplied(body.r(), body.g(), body.b(), 0);
    let fade_mid =
        Color32::from_rgba_unmultiplied(body.r(), body.g(), body.b(), (110.0 * fade) as u8);
    let fade_bot =
        Color32::from_rgba_unmultiplied(body.r(), body.g(), body.b(), (215.0 * fade) as u8);

    // High-contrast, theme-aware pill colors that clearly separate from DefaultNavy & all themes
    let pill_fill = if palette.dark {
        mix(panel, palette.text_primary, 0.08, (235.0 * fade) as u8)
    } else {
        mix(panel, body, 0.25, (242.0 * fade) as u8)
    };
    let pill_border = mix(
        palette.border,
        accent_hi,
        if palette.dark { 0.45 } else { 0.35 },
        (210.0 * fade * pulse) as u8,
    );
    let text_col = Color32::from_rgba_unmultiplied(
        palette.text_primary.r(),
        palette.text_primary.g(),
        palette.text_primary.b(),
        (240.0 * fade) as u8,
    );
    let dot_col = if palette.dark {
        mix(accent_hi, Color32::WHITE, 0.38, (245.0 * fade) as u8)
    } else {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (235.0 * fade) as u8)
    };

    egui::Area::new(scroll_id.with("typing_gradient_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(band_rect.min)
        .interactable(false)
        .sense(Sense::empty())
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(band_rect.size(), Sense::empty());
            let painter = ui.painter();

            // Subtle quadratic-eased bottom fade so messages glide cleanly under the pill
            let mid_y = rect.min.y + rect.height() * 0.45;
            let mut mesh = Mesh::default();
            mesh.vertices = vec![
                Vertex {
                    pos: Pos2::new(rect.min.x, rect.min.y),
                    uv: WHITE_UV,
                    color: fade_top,
                },
                Vertex {
                    pos: Pos2::new(rect.max.x, rect.min.y),
                    uv: WHITE_UV,
                    color: fade_top,
                },
                Vertex {
                    pos: Pos2::new(rect.min.x, mid_y),
                    uv: WHITE_UV,
                    color: fade_mid,
                },
                Vertex {
                    pos: Pos2::new(rect.max.x, mid_y),
                    uv: WHITE_UV,
                    color: fade_mid,
                },
                Vertex {
                    pos: Pos2::new(rect.min.x, rect.max.y),
                    uv: WHITE_UV,
                    color: fade_bot,
                },
                Vertex {
                    pos: Pos2::new(rect.max.x, rect.max.y),
                    uv: WHITE_UV,
                    color: fade_bot,
                },
            ];
            mesh.indices = vec![0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4];
            painter.add(egui::Shape::mesh(mesh));

            let mut job = egui::text::LayoutJob::default();
            job.append(
                &label_text,
                0.0,
                egui::text::TextFormat {
                    font_id: egui::FontId::new(12.0, italic_font_family()),
                    color: text_col,
                    ..Default::default()
                },
            );
            let italic_galley = ui.fonts(|f| f.layout_job(job));

            // Elevated rounded pill wrapping the animated dots + typing label
            let slide_y = (1.0 - fade) * 4.0;
            let pill_h = (italic_galley.size().y + 7.0).max(20.0);
            let dots_w = 24.0_f32;
            let pad_x = 10.0_f32;
            let pill_w = (pad_x * 2.0 + dots_w + italic_galley.size().x)
                .min((rect.width() - 20.0).max(60.0));
            let pill_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 10.0, rect.max.y - pill_h - 3.0 + slide_y),
                Vec2::new(pill_w, pill_h),
            );
            painter.rect(
                pill_rect,
                pill_h * 0.5,
                pill_fill,
                Stroke::new(1.0_f32, pill_border),
                egui::StrokeKind::Inside,
            );

            let center_y = pill_rect.center().y;
            let dots_start_x = pill_rect.min.x + pad_x + 2.0;
            for i in 0..3 {
                let bob = if animate_dots {
                    ((t * 6.0 - i as f32 * 0.9).sin().max(0.0)) * 2.6
                } else {
                    0.0
                };
                let cx = dots_start_x + i as f32 * 6.5;
                let cy = center_y + 1.0 - bob;
                painter.circle_filled(Pos2::new(cx, cy), 2.1, dot_col);
            }
            if animate_dots {
                ctx.request_repaint();
            }

            let label_pos = Pos2::new(
                dots_start_x + dots_w - 2.0,
                center_y - italic_galley.size().y * 0.5,
            );
            painter.galley(label_pos, italic_galley, text_col);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_sender_prefix_spacing() {
        assert_eq!(
            format_action_sender_prefix("Alice", "does a big stretch."),
            "Alice "
        );
        assert_eq!(
            format_action_sender_prefix("Alice", "'s ears perk up!"),
            "Alice"
        );
        assert_eq!(
            format_action_sender_prefix("Alice", ", smiling warmly, waves."),
            "Alice"
        );
    }
}
