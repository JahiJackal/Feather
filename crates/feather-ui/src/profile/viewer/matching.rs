use super::ProfileView;
use crate::media::add_avatar_image;
use crate::theme::ThemePalette;
use egui::{RichText, Ui};
use fchat_core::matching::{Finding, Rating, Report, Stats, Summary};

impl ProfileView<'_> {
    pub(super) fn matching(&mut self, ui: &mut Ui) -> bool {
        if self.is_self_profile || self.prof.is_self {
            return false;
        }
        let Some(own) = self.own_prof else {
            return false;
        };
        let settings = &mut self.general.matching;
        let Some(report) =
            self.profiles
                .report(&own.name, &self.prof.name, self.mappings, settings)
        else {
            return false;
        };
        let stats = report.stats.filter(|s| s.compared > 0);
        if report.evaluated == 0 && stats.is_none() {
            return false;
        }
        let p = self.palette;
        let enabled = fchat_storage::MatchCategory::ALL
            .iter()
            .filter(|c| !settings.disabled.contains(c))
            .count();
        let mut jump = false;
        egui::Frame::new()
            .fill(p.panel_bg)
            .stroke(egui::Stroke::new(1.0_f32, p.border))
            .inner_margin(10)
            .corner_radius(8.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                header(ui, &report, enabled, &mut settings.collapsed, p);
                if settings.collapsed {
                    return;
                }
                ui.separator();
                let count = if ui.available_width() >= 550. { 2 } else { 1 };
                ui.columns(count, |cols| {
                    let headers = [
                        (&own.name, "How they match you"),
                        (&self.prof.name, "How you match them"),
                    ];
                    for (i, (name, title)) in headers.into_iter().enumerate() {
                        let col = &mut cols[i % count];
                        if count == 1 && i == 1 {
                            col.separator();
                        }
                        col.horizontal(|ui| {
                            if let Some((texture, size)) =
                                self.images.get_or_load_avatar(ui.ctx(), name)
                            {
                                add_avatar_image(ui, &texture, size, 32., 5., egui::Sense::hover());
                            }
                            ui.vertical(|ui| {
                                ui.strong(title);
                                let text = RichText::new(name).small().color(p.text_muted);
                                ui.add(egui::Label::new(text).truncate())
                                    .on_hover_text(name);
                            });
                        });
                        rows(col, &report.sides[i], p);
                    }
                });
                if let Some(stats) = stats {
                    jump = footer(ui, stats);
                    if jump {
                        self.modals.compare_kinks = true;
                    }
                }
            });
        ui.add_space(8.);
        jump
    }
}

fn header(ui: &mut Ui, report: &Report, enabled: usize, collapsed: &mut bool, p: &ThemePalette) {
    ui.horizontal_wrapped(|ui|{
        let arrow=if *collapsed {"▶"}else{"▼"};
        if ui.button(RichText::new(format!("{arrow}  Compatibility")).strong()).clicked(){
            *collapsed=!*collapsed;
        }
        let (label,color)=match report.summary {
            Summary::Good=>("Good match",p.success),
            Summary::Low=>("Low match",p.danger),
            Summary::Mixed=>("Mixed match",p.warning),
            Summary::Limited=>("Limited data",p.text_primary),
            Summary::Unknown=>("Not enough data",p.text_muted),
        };
        ui.label(RichText::new(label).strong().color(color)).on_hover_text(
            "Each category counts once, using the less favorable known result. Missing answers do not lower the score."
        );
        ui.small(format!("{}/{} categories",report.evaluated,enabled));
        if report.conflicts>0 {
            let noun=if report.conflicts==1 {"category"}else{"categories"};
            ui.colored_label(p.danger,format!("✕ {} conflicting {noun}",report.conflicts));
        }
        if let Some(stats)=report.stats.filter(|s|s.conflicts>0){
            let noun=if stats.conflicts==1 {"conflict"}else{"conflicts"};
            ui.colored_label(p.danger,format!("✕ {} kink {noun}",stats.conflicts))
                .on_hover_text("A Favorite or Yes conflicts with a No, even if there are too few entries for a rating.");
        }
    });
}

fn footer(ui: &mut Ui, stats: Stats) -> bool {
    ui.separator();
    let jump = ui
        .horizontal_wrapped(|ui| {
            ui.small(format!(
                "{} shared favorites  ·  {} other compatible  ·  {} compared",
                stats.favorites, stats.compatible, stats.compared
            ));
            ui.small_button("Compare Kinks ↓").clicked()
        })
        .inner;
    if stats.compared < 10 {
        ui.small("At least 10 comparable preferences are needed for a kink rating.");
    }
    jump
}

fn rows(ui: &mut Ui, findings: &[Finding], p: &ThemePalette) {
    if findings.is_empty() {
        ui.small("No stated preferences to compare.");
    }
    for row in findings {
        let (icon, label, color) = match row.rating {
            Rating::Strong => ("★", "Strong", p.success),
            Rating::Good => ("✓", "Good", p.bookmark),
            Rating::Hesitant => ("△", "Hesitant", p.warning),
            Rating::Conflict => ("✕", "Conflict", p.danger),
        };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(color, format!("{icon} {label}"));
            ui.label(row.category.label());
        })
        .response
        .on_hover_text(&row.reason);
    }
}

#[test]
fn collapsed_summary_retains_conflicts_on_narrow_profiles() {
    let ctx = egui::Context::default();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let report = Report {
        summary: Summary::Good,
        conflicts: 1,
        evaluated: 7,
        stats: Some(Stats {
            conflicts: 2,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut collapsed = true;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(356., 300.),
            )),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let width = ui.available_width();
                header(ui, &report, 9, &mut collapsed, &palette);
                assert!(
                    ui.min_rect().width() <= width + 1.,
                    "{:?} vs {width}",
                    ui.min_rect()
                );
            });
        },
    );
    let labels: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    for item in [
        "Good match",
        "7/9 categories",
        "✕ 1 conflicting category",
        "✕ 2 kink conflicts",
    ] {
        assert!(labels.contains(&item), "{labels:?}");
    }
}
