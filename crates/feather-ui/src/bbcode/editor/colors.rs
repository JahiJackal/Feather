use crate::theme::ThemePalette;
use egui::{Color32, Event, Key, Modifiers, RichText, Sense, Stroke, Ui, Vec2};
use fchat_bbcode::BBCodeColor;

fn choose(prefix: &str, enter: bool) -> Option<BBCodeColor> {
    let mut matches = BBCodeColor::ALL
        .into_iter()
        .filter(|c| c.as_str().starts_with(prefix));
    let first = matches.next()?;
    (enter || first.as_str() == prefix || matches.next().is_none()).then_some(first)
}

pub(super) fn show(
    ui: &mut Ui,
    query: &mut String,
    palette: &ThemePalette,
) -> (Option<super::Action>, bool) {
    let (mut cancel, enter) = ui.input_mut(|i| {
        let cancel = i.consume_key(Modifiers::NONE, Key::Escape);
        if i.consume_key(Modifiers::NONE, Key::Backspace) {
            query.pop();
        }
        let enter = i.consume_key(Modifiers::NONE, Key::Enter);
        i.events.retain(|event| {
            if let Event::Text(text) = event {
                query.extend(
                    text.chars()
                        .filter(char::is_ascii_alphabetic)
                        .map(|c| c.to_ascii_lowercase()),
                );
                false
            } else {
                true
            }
        });
        (cancel, enter)
    });
    let mut choice = choose(query, enter).map(super::Action::Color);
    if cancel || enter || choice.is_some() {
        return (choice, cancel || choice.is_none());
    }
    egui::Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.accent))
        .corner_radius(6.)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if query.is_empty() {
                    ui.label(
                        RichText::new("Pick a color or type its name • Esc to cancel")
                            .small()
                            .color(palette.text_muted),
                    );
                } else if choose(query, true).is_none() {
                    ui.label(
                        RichText::new(format!("No match for '{query}' • Backspace to edit"))
                            .small()
                            .color(palette.danger),
                    );
                } else {
                    for c in BBCodeColor::ALL {
                        if c.as_str().starts_with(query.as_str())
                            && ui.small_button(c.as_str()).clicked()
                        {
                            choice = Some(super::Action::Color(c));
                        }
                    }
                }
                if ui.small_button("×").clicked() {
                    cancel = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                if super::view::mode(ui.ctx()) == super::view::Mode::Wysiwyg
                    && ui
                        .small_button("Default")
                        .on_hover_text("Remove text color")
                        .clicked()
                {
                    choice = Some(super::Action::DefaultColor);
                }
                for c in BBCodeColor::ALL {
                    let matches = c.as_str().starts_with(query.as_str());
                    let (r, g, b) = c.rgb(palette.dark);
                    let fill =
                        Color32::from_rgba_unmultiplied(r, g, b, if matches { 255 } else { 45 });
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.), Sense::click());
                    let resp = resp.on_hover_text(c.as_str());
                    let stroke = if resp.hovered() || (matches && !query.is_empty()) {
                        Stroke::new(2.0_f32, Color32::WHITE)
                    } else {
                        Stroke::new(1.0_f32, palette.border)
                    };
                    ui.painter()
                        .rect(rect, 4., fill, stroke, egui::StrokeKind::Inside);
                    if resp.clicked() {
                        choice = Some(super::Action::Color(c));
                    }
                }
            });
        });
    ui.add_space(4.);
    (choice, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autocomplete_requires_unique_prefix_or_enter() {
        assert_eq!(choose("bl", false), None);
        assert_eq!(choose("blu", false), Some(BBCodeColor::Blue));
        assert_eq!(choose("bla", false), Some(BBCodeColor::Black));
        assert!(choose("bl", true).is_some());
        assert_eq!(choose("zzz", true), None);
    }
}
