//! Sidebar controls for `VisualizeMode::Volume` (F-List Cumshot Size tiers, custom volume
//! entry, and adding/removing side-by-side comparison entries).

use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use crate::visualiser::volume::{
    format_container_summary, parse_volume_string, CumshotTier, VolumeStageEntry,
};
use crate::visualize_modal::VisualizeState;
use egui::{Color32, RichText, Ui};

pub fn render_volume_sidebar_controls(
    ui: &mut Ui,
    vis: &mut VisualizeState,
    palette: &ThemePalette,
) {
    ui.checkbox(&mut vis.avatar_only_cards, "Profile Pic Only")
        .on_hover_text(
            "Show only the character's profile picture instead of the full measurement card",
        );
    ui.add_space(6.0);

    ui.label(
        RichText::new("Cumshot Size Tier")
            .family(bold_font_family())
            .color(palette.text_primary),
    );
    ui.add_space(4.0);
    egui::ComboBox::from_id_salt("vis_volume_tier_cb")
        .selected_text(if vis.target_volume_tier.is_empty() {
            "Custom"
        } else {
            vis.target_volume_tier.as_str()
        })
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for &tier in CumshotTier::ALL {
                let selected = vis.target_volume_tier == tier.label();
                if ui.selectable_label(selected, tier.label()).clicked() {
                    vis.target_volume = tier.volume();
                    vis.target_volume_tier = tier.label().to_string();
                }
            }
        });

    ui.add_space(8.0);
    ui.label(
        RichText::new("Custom Volume")
            .family(bold_font_family())
            .color(palette.text_primary),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut vis.volume_custom_str)
                .hint_text("300ml, 2.5L, 24gal, infinite")
                .desired_width((ui.available_width() - 56.0).max(80.0)),
        );
        let apply = ui.button("Set").clicked()
            || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if apply {
            if let Some(amt) = parse_volume_string(&vis.volume_custom_str) {
                vis.target_volume = amt;
                vis.target_volume_tier = format!("Custom: {}", vis.volume_custom_str.trim());
            }
        }
    });

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);

    ui.label(
        RichText::new("Compare With")
            .family(bold_font_family())
            .color(palette.text_primary),
    );
    ui.add_space(4.0);

    let mut remove_idx: Option<usize> = None;
    for (idx, entry) in vis.volume_inputs.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} — {}",
                    entry.title,
                    format_container_summary(entry.amount)
                ))
                .small()
                .color(palette.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("✕").clicked() {
                    remove_idx = Some(idx);
                }
            });
        });
    }
    if let Some(idx) = remove_idx {
        vis.volume_inputs.remove(idx);
    }

    ui.add_space(6.0);
    ui.label(
        RichText::new("Add Comparison Entry")
            .small()
            .color(palette.text_muted),
    );
    ui.add(
        egui::TextEdit::singleline(&mut vis.volume_draft_label)
            .hint_text("Name (e.g. You, Partner)")
            .desired_width(ui.available_width()),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut vis.volume_draft_value)
                .hint_text("e.g. 2L, 3tsp, Lakes")
                .desired_width((ui.available_width() - 56.0).max(80.0)),
        );
        if ui
            .add(
                egui::Button::new(RichText::new("+ Add").small().color(Color32::WHITE))
                    .fill(palette.accent)
                    .corner_radius(5.0),
            )
            .clicked()
        {
            if let Some(amt) = parse_volume_string(&vis.volume_draft_value) {
                let title = if vis.volume_draft_label.trim().is_empty() {
                    format!("Entry {}", vis.volume_inputs.len() + 2)
                } else {
                    vis.volume_draft_label.trim().to_string()
                };
                let tier_label = vis.volume_draft_value.trim().to_string();
                vis.volume_inputs.push(VolumeStageEntry {
                    title,
                    tier_label,
                    amount: amt,
                    is_target: false,
                    avatar: None,
                });
                vis.volume_draft_label.clear();
            }
        }
    });
}
