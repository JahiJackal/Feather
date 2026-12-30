use feather_sync::Prompt;
pub(crate) use feather_sync::{tab, Sync};
use std::time::Duration;

pub fn prompt(ctx: &egui::Context, palette: &crate::theme::ThemePalette, p: &mut Prompt) {
    let mut open = true;
    let client = p.code().is_empty();
    let mut cancel = false;
    crate::modals::show_centered_modal(
        ctx,
        "sync-pair",
        "Pair devices",
        [450., 290.],
        palette,
        &mut open,
        |ui| {
            ui.heading(p.name());
            ui.label(
                "Pairing shares your conversations and important settings both ways, including future changes.",
            );
            ui.add_space(8.);
            if client {
                ui.label("Enter the six-digit code shown on the other device.");
                let input = &mut p.input;
                let response = ui.add(egui::TextEdit::singleline(input).char_limit(6));
                input.retain(|c| c.is_ascii_digit());
                let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui
                    .add_enabled(input.len() == 6, egui::Button::new("Pair and sync"))
                    .clicked()
                    || (enter && input.len() == 6)
                {
                    p.submit();
                }
            } else {
                ui.label("Only enter this code on a device you trust.");
                ui.heading(egui::RichText::new(p.code()).monospace().size(26.));
            }
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                ui.weak(format!("Expires in {} seconds", p.seconds_left()));
            });
        },
    );
    if cancel || !open {
        p.cancel();
    }
    ctx.request_repaint_after(Duration::from_secs(1));
}

#[cfg(test)]
mod tests {
    #[test]
    fn manage_data_embeds_the_shared_device_list() {
        let ctx = egui::Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = crate::theme::ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let dir = tempfile::tempdir().unwrap();
        // Disable discovery so a layout test cannot advertise a device.
        std::fs::write(
            dir.path().join(".sync-devices.json"),
            serde_json::to_vec(
                &serde_json::json!({"id":uuid::Uuid::new_v4(),"enabled":false,"peers":{}}),
            )
            .unwrap(),
        )
        .unwrap();
        let _sync = super::Sync::start(
            &ctx,
            dir.path().into(),
            fchat_storage::LogStore::new(dir.path()),
        );
        let mut general = fchat_storage::GeneralSettings::default();
        let mut modals = crate::modals::ModalStates::default();
        modals.backup_inventory_loaded = true;
        modals.backup_tab = 4;
        let mut render = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(720., 480.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    crate::backup_modal::show_backup_center_modal(
                        ctx,
                        &mut modals,
                        &mut general,
                        &palette,
                        &mut vec![],
                    )
                },
            )
        };
        render();
        let output = render();
        for label in ["Syncing", "Discover and sync on the local network"] {
            assert!(output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==label && s.clip_rect.contains_rect(egui::Rect::from_min_size(t.pos,t.galley.size())))),"missing or clipped {label}");
        }
    }
}
