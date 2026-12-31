use super::info::resolve_infotag_value;
use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use chrono::Local;
use egui::RichText;
use fchat_protocol::parse_fpm_metadata;
use fchat_protocol::{CharacterProfile, MappingList};

pub(super) fn show(
    ui: &mut egui::Ui,
    prof: &CharacterProfile,
    mappings: Option<&MappingList>,
    palette: &ThemePalette,
) {
    // Keep field names readable before the first mapping download completes.
    for (id, fallback) in [
        (1u64, "Age"),
        (3, "Gender"),
        (2, "Orientation"),
        (15, "Dom/Sub Role"),
        (41, "Position"),
        (9, "Species"),
        (29, "Furry Preference"),
        (49, "Language"),
        (25, "Desired RP Length"),
    ] {
        if let Some(raw_val) = prof.infotags.get(&id.to_string()) {
            let label = mappings
                .and_then(|m| m.infotags.get(&id))
                .map(|it| it.name.as_str())
                .unwrap_or(fallback);
            let val = resolve_infotag_value(Some(id), raw_val, mappings);
            if !val.trim().is_empty() {
                render_sidebar_quick_info(ui, label, &val, palette);
            }
        }
    }
    if prof.created_at > 0 {
        render_sidebar_quick_info(ui, "Created", &format_unix_date(prof.created_at), palette);
    }
    if prof.updated_at > 0 {
        render_sidebar_quick_info(
            ui,
            "Last Updated",
            &format_unix_date(prof.updated_at),
            palette,
        );
    }
    if let Some(last_on) = prof.last_online_at {
        render_sidebar_quick_info(ui, "Last Online", &format_unix_date(last_on), palette);
    }
    render_sidebar_quick_info(ui, "Views", &prof.views.to_string(), palette);
    // Live local-time clock when the profile advertises an
    // FPM IANA timezone; fall back to F-List's numeric offset.
    let fpm_tz = parse_fpm_metadata(&prof.description).timezone;
    if let Some(tz_name) = fpm_tz.as_deref() {
        if let Some(clock) = crate::timezone::format_local_time(tz_name, chrono::Utc::now()) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
            render_sidebar_quick_info(ui, "Local Time", &clock, palette);
        }
    } else if let Some(tz) = prof.timezone {
        let tz_str = if tz > 0 {
            format!("UTC+{tz}")
        } else if tz < 0 {
            format!("UTC{tz}")
        } else {
            "UTC".to_string()
        };
        render_sidebar_quick_info(ui, "Timezone", &tz_str, palette);
    }
}
fn format_unix_date(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| dt.with_timezone(&Local).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| ts.to_string())
}

fn render_sidebar_quick_info(ui: &mut egui::Ui, label: &str, value: &str, palette: &ThemePalette) {
    let compact = crate::theme::is_compact(ui.ctx());
    ui.label(
        RichText::new(label)
            .small()
            .family(bold_font_family())
            .color(palette.text_muted),
    );
    ui.add(egui::Label::new(RichText::new(value).small().color(palette.text_primary)).wrap());
    ui.add_space(if compact { 1.5 } else { 4.0 });
}

#[test]
fn sidebar_keeps_age_and_field_names_while_waiting_for_options() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let mut profile = CharacterProfile::default();
    for (id, value) in [("1", "28"), ("3", "103"), ("15", "115"), ("41", "141")] {
        profile.infotags.insert(id.into(), value.into());
    }
    let output = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| show(ui, &profile, None, &palette));
    });
    let labels: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    for field in ["Gender", "Dom/Sub Role", "Position", "28"] {
        assert!(labels.contains(&field), "{labels:?}");
    }
    assert_eq!(
        labels.iter().filter(|&&label| label == "Loading…").count(),
        3
    );
    assert!(!labels.iter().any(|&s| matches!(s, "103" | "115" | "141")));
}
