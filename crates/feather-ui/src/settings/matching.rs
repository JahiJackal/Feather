use fchat_storage::{MatchCategory, MatchingSettings};

pub fn render(ui: &mut egui::Ui, settings: &mut MatchingSettings) {
    ui.checkbox(
        &mut settings.enabled,
        "Enable profile compatibility matching",
    );
    ui.small("Feather compares profiles locally against your active character. Missing information stays unrated.");
    ui.add_enabled_ui(settings.enabled, |ui| {
        ui.checkbox(
            &mut settings.summary,
            "Show compatibility on the profile Overview",
        );
        ui.checkbox(&mut settings.collapsed, "Keep the report collapsed")
            .on_hover_text(
                "Expanding or collapsing the report on a profile also updates this setting.",
            );
        ui.add_space(5.);
        ui.strong("Categories");
        ui.small("Only selected categories contribute to the summary.");
        ui.columns(2, |cols| {
            for (i, c) in MatchCategory::ALL.into_iter().enumerate() {
                let mut enabled = !settings.disabled.contains(&c);
                if cols[i % 2].checkbox(&mut enabled, c.label()).changed() {
                    if enabled {
                        settings.disabled.retain(|item| *item != c);
                    } else {
                        settings.disabled.push(c);
                    }
                }
            }
        });
    });
    ui.separator();
    ui.checkbox(&mut settings.complementary, "Compare complementary roles");
    ui.small("Match giving with receiving and narrator with player. This also applies to the manual Compare Kinks button.");
    if ui.button("Restore matching defaults").clicked() {
        *settings = MatchingSettings::default();
    }
}
