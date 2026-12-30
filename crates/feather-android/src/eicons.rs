use crate::{input::Field, media::Media};
use egui::{vec2, Sense};
use fchat_storage::{CharacterSettings, GeneralSettings};
use std::ops::Range;

use crate::{chat::PANEL, rich::SKY};
use egui::{FontId, Rect, Ui};

pub fn placeholder(ui: &Ui, rect: Rect, name: &str) {
    ui.painter().rect_filled(rect, 6, PANEL);
    let mut job = egui::text::LayoutJob::simple(
        name.into(),
        FontId::proportional(11.),
        SKY,
        rect.width() - 2.,
    );
    job.wrap.break_anywhere = true;
    job.wrap.max_rows = 2;
    let label = ui.fonts(|f| f.layout_job(job));
    ui.painter()
        .galley(rect.center() - label.size() * 0.5, label, SKY);
}

const OPEN: &str = "[eicon]";
const CLOSE: &str = "[/eicon]";

/// The Android caret uses UTF-16 units. Only complete tags under the caret qualify.
fn target(text: &str, caret: i32) -> Option<Range<usize>> {
    let mut units = usize::try_from(caret).ok()?;
    let mut byte = 0;
    for c in text.chars() {
        if units == 0 {
            break;
        }
        units = units.checked_sub(c.len_utf16())?;
        byte += c.len_utf8();
    }
    if units != 0 {
        return None;
    }
    let start = text[..byte].rfind(']')? + 1;
    let end = byte + text[byte..].find('[')?;
    if text
        .get(start.checked_sub(OPEN.len())?..start)?
        .eq_ignore_ascii_case(OPEN)
        && text
            .get(end..end + CLOSE.len())?
            .eq_ignore_ascii_case(CLOSE)
        && !text[start..end].contains(['[', ']', '\n', '\r'])
    {
        Some(start..end)
    } else {
        None
    }
}

pub const STARTERS: [&str; 5] = ["wave", "smile", "hug", "lol", "heart"];

fn candidates(query: &str, ch: &CharacterSettings, settings: &GeneralSettings) -> Vec<String> {
    let prefix = query.trim().to_lowercase();
    let mut names = Vec::new();
    let used = ch
        .eicon_usage
        .iter()
        .map(|(name, _)| name.as_str())
        .chain(ch.recent_eicons.iter().map(String::as_str))
        .chain(ch.favorite_eicons.iter().map(String::as_str));
    for name in std::iter::once(prefix.as_str())
        .chain(settings.pinned_eicons.iter().map(String::as_str))
        .chain(used)
        .chain(
            settings
                .eicon_categories
                .iter()
                .flat_map(|c| c.eicons.iter().map(String::as_str)),
        )
        .chain(STARTERS)
    {
        let key = name.trim().to_lowercase();
        if key.starts_with(&prefix)
            && fchat_protocol::is_valid_flist_name(&key)
            && !names.contains(&key)
        {
            names.push(key);
            if names.len() == 5 {
                break;
            }
        }
    }
    names
}

fn replace(text: &str, range: Range<usize>, name: &str) -> Option<(String, i32)> {
    let end = range.start + name.len() + CLOSE.len();
    let mut next = text.to_string();
    next.replace_range(range, name);
    if next.encode_utf16().count() > 2000 {
        return None;
    }
    let cursor = next[..end].encode_utf16().count() as i32;
    Some((next, cursor))
}

pub fn demo(ui: &mut Ui, text: &str) -> Option<(String, i32)> {
    let range = active_name(ui, text)?;
    if "wave".starts_with(&text[range.clone()].to_ascii_lowercase())
        && ui
            .add_sized(
                [ui.available_width(), 44.],
                egui::Button::new(
                    egui::RichText::new("👋   wave   ·   Offline preview")
                        .color(SKY)
                        .size(16.),
                )
                .fill(crate::chat::NAVY)
                .corner_radius(12),
            )
            .clicked()
    {
        return replace(text, range, "wave");
    }
    None
}

fn active_name(ui: &Ui, text: &str) -> Option<Range<usize>> {
    let caret = ui
        .ctx()
        .data(|d| d.get_temp::<i32>(egui::Id::new("android-caret")))?;
    target(text, caret)
}

pub fn suggest(
    ui: &mut Ui,
    media: &mut Media,
    ch: &CharacterSettings,
    settings: &GeneralSettings,
    field: &mut Field,
) {
    let text = field.prompt.fields().2;
    let Some(range) = active_name(ui, text) else {
        return;
    };
    let query = &text[range.clone()];
    let names = candidates(query, ch, settings);
    // Wait for a pause before requesting an exact preview for a typed name.
    let now = ui.input(|i| i.time);
    let settled = ui.ctx().data_mut(|d| {
        let last = d.get_temp_mut_or_default::<(String, f64)>(egui::Id::new("eicon-prefix"));
        if last.0 != query {
            *last = (query.to_string(), now);
        }
        now - last.1 >= 0.35
    });
    if names.is_empty() || ui.available_height() < 76. {
        return;
    }
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 62.),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let width = ((ui.available_width() - 16.) / 5.).clamp(44., 78.);
            for name in names {
                let (rect, tap) = ui.allocate_exact_size(vec2(width, 62.), Sense::click());
                let tile =
                    Rect::from_center_size(rect.center_top() + vec2(0., 22.), vec2(42., 42.));
                if (!settled && name.eq_ignore_ascii_case(query.trim()))
                    || !media.eicon(ui, &name, tile)
                {
                    placeholder(ui, tile, &name);
                }
                crate::live::widgets::line(
                    ui,
                    Rect::from_min_max(rect.left_top() + vec2(2., 44.), rect.max),
                    &name,
                    FontId::proportional(12.),
                    SKY,
                );
                if tap.clicked() {
                    field.choice = replace(text, range.clone(), &name);
                }
            }
        },
    );
}

pub fn preview(
    ui: &mut Ui,
    media: &mut Media,
    mosaic: &fchat_bbcode::mosaic::Mosaic<'_>,
    height: f32,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    paint_mosaic(ui, media, mosaic, rect);
}

pub fn paint_mosaic(
    ui: &Ui,
    media: &mut Media,
    mosaic: &fchat_bbcode::mosaic::Mosaic<'_>,
    rect: Rect,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let columns = mosaic.rows.iter().map(Vec::len).max().unwrap_or(1).max(1) as f32;
    let rows = mosaic.rows.len().max(1) as f32;
    let side = (rect.width() / columns).min(rect.height() / rows).min(80.);
    let start = rect.center() - vec2(columns, rows) * side * 0.5;
    media.mosaic(ui, mosaic, start, side);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suggestions_replace_the_active_name_after_unicode() {
        let text = "🐦 [eicon]hu[/eicon] tail";
        let r = target(text, 12).unwrap();
        assert_eq!(&text[r.clone()], "hu");
        assert_eq!(
            replace(text, r, "hug"),
            Some(("🐦 [eicon]hug[/eicon] tail".into(), 21))
        );
        assert!(target(text, 1).is_none());
        assert!(target(text, 22).is_none());
        assert!(target("[b]abc[/b]", 4).is_none());
    }
    #[test]
    fn global_pins_survive_filtering_and_deduplicate_character_favorites() {
        let ch = CharacterSettings {
            favorite_eicons: vec!["Hug".into(), "Hugs".into()],
            ..Default::default()
        };
        let pins = GeneralSettings {
            pinned_eicons: vec!["hug".into(), "huge".into(), "wave".into()],
            eicon_categories: vec![fchat_storage::EiconCategory {
                name: "Animals".into(),
                eicons: vec!["husky".into()],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(
            candidates("hu", &ch, &pins),
            ["hu", "hug", "huge", "hugs", "husky"]
        );
    }

    #[test]
    fn frequent_icons_fill_the_row_after_an_exact_match() {
        let ch = CharacterSettings {
            eicon_usage: vec![("Hugs".into(), 4), ("hUG".into(), 2)],
            ..Default::default()
        };
        assert_eq!(
            &candidates("", &ch, &GeneralSettings::default())[..2],
            ["hugs", "hug"]
        );
        assert_eq!(
            candidates("Hug", &ch, &GeneralSettings::default()),
            ["hug", "hugs"]
        );
        assert!(candidates("bad/path", &ch, &GeneralSettings::default()).is_empty());
    }
}
