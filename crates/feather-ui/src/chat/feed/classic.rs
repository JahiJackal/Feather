//! Classic chat keeps the clickable sender outside the selectable message body.
use super::{ChatMessage, Color32, LogMessageType, ModalAction};
use crate::bbcode_render::{BBCodeRenderCtx, PreparedText};
use crate::chat::widgets::CharacterName;
use crate::hover_card::check_character_hover;
use egui::{RichText, Ui, WidgetText};

#[allow(clippy::too_many_arguments)]
pub(super) fn render(
    ui: &mut Ui,
    ts: &str,
    msg: &ChatMessage,
    sender: &str,
    color: Color32,
    text: &PreparedText,
    rctx: &mut BBCodeRenderCtx<'_>,
    actions: &mut Vec<ModalAction>,
) {
    let palette = rctx.palette;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let reserve = |ui: &mut Ui, label: RichText| {
            let galley = WidgetText::from(label).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Small,
            );
            let (_, rect) = ui.allocate_space(galley.size());
            (rect, galley)
        };
        let timestamp = reserve(
            ui,
            RichText::new(format!("[{ts}]"))
                .small()
                .background_color(palette.timestamp_bg)
                .color(palette.timestamp_fg),
        );
        let has_name = !msg.sender.is_empty()
            && !matches!(msg.msg_type, LogMessageType::Event | LogMessageType::Action);
        let tag = match msg.msg_type {
            LogMessageType::Ad => Some("[AD]"),
            LogMessageType::Warn => Some("[WARN]"),
            LogMessageType::Roll => Some("[ROLL]"),
            LogMessageType::Bcast => Some("[BROADCAST]"),
            _ => None,
        }
        .filter(|_| has_name)
        .map(|tag| {
            reserve(
                ui,
                RichText::new(tag).small().strong().color(palette.warning),
            )
        });
        let label = has_name.then(|| format!("{sender}:"));
        let name = label.as_deref().map(|s| {
            let name = CharacterName::new(ui, s, color, rctx.base_font_size, false);
            let (id, rect) = ui.allocate_space(name.size());
            (name, id, rect)
        });

        let (action, first_baseline) = ui
            .vertical(|ui| {
                if let Some((name, _, _)) = &name {
                    ui.add_space(name.text_padding());
                }
                if msg.msg_type == LogMessageType::Action {
                    (
                        crate::bbcode_render::render_action_bbcode(
                            ui, sender, color, &msg.text, text, rctx,
                        ),
                        None,
                    )
                } else {
                    text.render_with_baseline(ui, rctx)
                }
            })
            .inner;

        let center = if let Some((name, id, rect)) = name {
            let y = first_baseline.map_or(rect.top(), |b| b - name.baseline());
            let resp = name.show_at(ui, id, egui::pos2(rect.left(), y));
            ui.expand_to_include_rect(resp.rect);
            check_character_hover(ui, &resp, &msg.sender);
            if resp.clicked() {
                actions.push(ModalAction::OpenProfile(msg.sender.clone()));
            } else if resp.secondary_clicked() {
                actions.push(ModalAction::OpenUserMenu(msg.sender.clone()));
            }
            resp.rect.center().y
        } else {
            timestamp.0.top()
                + ui.fonts(|f| f.row_height(&egui::FontId::proportional(rctx.base_font_size))) * 0.5
        };
        for (rect, galley) in std::iter::once(timestamp).chain(tag) {
            let origin = egui::pos2(rect.left(), center - rect.height() * 0.5);
            ui.painter().galley(origin, galley, palette.text_primary);
        }
        if let Some(action) = action {
            actions.push(action.into());
        }
    });
}
