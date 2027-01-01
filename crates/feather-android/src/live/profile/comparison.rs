use super::{state::Entry, ProfileState, MUTED, SKY, TEXT};
use egui::Ui;
use fchat_core::matching::{self, Choices, Report};
use fchat_storage::{MatchCategory, MatchingSettings};

/// One pair per session. Replacing a profile or the mapping snapshot invalidates it.
pub(super) struct Pair {
    viewer: String,
    target: String,
    settings: MatchingSettings,
    pub(super) mine: Choices,
    report: Report,
}

impl ProfileState {
    pub(in crate::live) fn prepare_pair(
        &mut self,
        viewer: &str,
        target: &str,
        settings: &MatchingSettings,
        ctx: &egui::Context,
    ) {
        let key = viewer.to_lowercase();
        if !settings.enabled
            || key == target
            || !matches!(self.entries.get(target),Some(Entry::Loaded(p)) if !p.is_self)
        {
            self.pair = None;
            return;
        }
        if self
            .pair
            .as_ref()
            .is_some_and(|p| p.viewer == key && p.target == target && &p.settings == settings)
        {
            return;
        }
        self.pair = None;
        if !self.entries.contains_key(&key) {
            self.fetch(viewer, false, ctx.clone());
        }
        let (Some(Entry::Loaded(me)), Some(Entry::Loaded(them))) =
            (self.entries.get(&key), self.entries.get(target))
        else {
            return;
        };
        let mine = matching::choices(me);
        let report = matching::compare(
            me,
            &mine,
            them,
            &matching::choices(them),
            self.mappings.as_deref(),
            settings,
        );
        self.pair = Some(Pair {
            viewer: key,
            target: target.into(),
            settings: settings.clone(),
            mine,
            report,
        });
    }
}

pub(super) fn about(
    ui: &mut Ui,
    viewer: &str,
    pair: Option<&Pair>,
    settings: &mut MatchingSettings,
) {
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(TEXT);
        ui.collapsing("Matching preferences", |ui| {
            ui.checkbox(&mut settings.enabled, "Enable matching");
            ui.checkbox(&mut settings.summary, "Show summary");
            ui.checkbox(&mut settings.complementary, "Pair complementary choices");
            for category in MatchCategory::ALL {
                let mut enabled = !settings.disabled.contains(&category);
                if ui.checkbox(&mut enabled, category.label()).changed() {
                    settings.disabled.retain(|c| *c != category);
                    if !enabled {
                        settings.disabled.push(category);
                    }
                }
            }
        });
        let Some(pair) = pair.filter(|_| settings.enabled) else {
            return;
        };
        let label = if settings.summary {
            format!("Compatibility as {viewer} · {:?}", pair.report.summary)
        } else {
            format!("Compatibility as {viewer}")
        };
        if crate::client::button(ui, label) {
            settings.collapsed = !settings.collapsed;
        }
        if settings.collapsed {
            return;
        }
        for (side, title) in pair
            .report
            .sides
            .iter()
            .zip(["How they match you", "How you match them"])
        {
            ui.colored_label(SKY, title);
            for category in MatchCategory::ALL {
                if settings.disabled.contains(&category) {
                    continue;
                }
                let mut findings = side.iter().filter(|f| f.category == category).peekable();
                if findings.peek().is_none() {
                    ui.colored_label(MUTED, format!("{} · Unrated", category.label()));
                }
                for f in findings {
                    ui.label(format!(
                        "{} · {:?} — {}",
                        category.label(),
                        f.rating,
                        f.reason
                    ));
                }
            }
        }
        ui.separator();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_protocol::CharacterProfile;

    #[test]
    fn comparisons_are_specific_to_the_viewer_and_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = ProfileState::new(
            "account".into(),
            String::new(),
            Default::default(),
            fchat_storage::SettingsStore::new(dir.path()),
        );
        for name in ["Aster", "Birch", "Cedar"] {
            let mut p = CharacterProfile {
                name: name.into(),
                ..Default::default()
            };
            p.kinks.insert(
                "42".into(),
                if name == "Aster" { "no" } else { "yes" }.into(),
            );
            state.insert_for_test(p, Default::default());
        }
        let ctx = egui::Context::default();
        let mut prefs = MatchingSettings::default();
        state.prepare_pair("Aster", "cedar", &prefs, &ctx);
        assert_eq!(state.pair.as_ref().unwrap().mine[&42], matching::Choice::No);
        state.prepare_pair("Birch", "cedar", &prefs, &ctx);
        assert_eq!(
            state.pair.as_ref().unwrap().mine[&42],
            matching::Choice::Yes
        );
        prefs.disabled.push(MatchCategory::Kinks);
        state.prepare_pair("Birch", "cedar", &prefs, &ctx);
        assert_eq!(state.pair.as_ref().unwrap().settings, prefs);
        state.prepare_pair("Cedar", "cedar", &prefs, &ctx);
        assert!(state.pair.is_none());
        prefs.enabled = false;
        state.prepare_pair("Aster", "cedar", &prefs, &ctx);
        assert!(state.pair.is_none());
    }
}
