use super::*;
use std::sync::Weak;

pub fn tab(ui: &mut egui::Ui) {
    let service = ui
        .ctx()
        .data(|d| d.get_temp::<Weak<Mutex<State>>>(egui::Id::new("sync-service")));
    let Some(shared) = service.and_then(|w| w.upgrade()) else {
        let error = ui
            .ctx()
            .data(|d| d.get_temp::<String>(egui::Id::new("sync-error")))
            .unwrap_or_default();
        ui.label(format!("Could not load sync devices. {error}"));
        return;
    };
    ui.ctx().request_repaint_after(Duration::from_secs(1));
    let mut s = shared.lock().unwrap();
    let touch = ui.spacing().interact_size.y >= 40.;
    ui.heading(format!("This device · {}", s.device.name));
    if ui
        .checkbox(
            &mut s.config.enabled,
            "Discover and sync on the local network",
        )
        .changed()
    {
        if let Err(e) = s.save() {
            s.config.enabled = !s.config.enabled;
            s.error = Some(e.to_string());
        } else {
            s.error = None;
            s.nearby.clear();
            s.retry.clear();
        }
    }
    ui.label("Pair only trusted devices. Feather shares all characters’ chat logs, saved drafts and selected settings both ways.");
    ui.collapsing(
        egui::RichText::new("What gets synced?").small().weak(),
        |ui| {
            ui.small(
                "Both devices share pinned conversations, sidebar folders and order, favorite eicons, usage counts, mosaics and categories, pinned characters, status pins and history, saved ads, hidden users, character prefixes, highlights, conversation settings, themes, Visualiser characters, dictionary and searches. Draft sharing requires saving on both devices.",
            );
            ui.small(
                "Passwords, login state, uploader keys, paths and display and audio preferences stay local.",
            );
        },
    );
    if let Some(error) = &s.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let mut start = None;
    let mut forget = None;
    for paired in [true, false] {
        ui.add_space(8.);
        ui.separator();
        ui.strong(if paired {
            "Paired devices"
        } else {
            "Nearby devices"
        });
        let ids: Vec<_> = if paired {
            s.config.peers.keys().copied().collect()
        } else {
            s.nearby
                .keys()
                .filter(|id| !s.config.peers.contains_key(id))
                .copied()
                .collect()
        };
        if ids.is_empty() {
            ui.weak(if paired {
                "No paired devices yet."
            } else if s.config.enabled {
                "Looking for Feather on your network… Keep Feather open on both devices."
            } else {
                "Discovery is off."
            });
        }
        for id in ids {
            ui.push_id(id, |ui| {
                let nearby = s.nearby.get(&id);
                let name = s
                    .config
                    .peers
                    .get(&id)
                    .map(|p| &p.name)
                    .or_else(|| nearby.map(|n| &n.device.name))
                    .unwrap();
                let available = nearby.is_some() && s.busy.is_none() && s.config.enabled;
                let header = |ui: &mut egui::Ui| {
                    ui.strong(name);
                    if let Some(peer) = nearby {
                        ui.weak(peer.addr.ip().to_string());
                    } else {
                        ui.weak("Offline");
                    }
                };
                let mut buttons = |ui: &mut egui::Ui| {
                    if ui
                        .add_enabled(
                            available,
                            egui::Button::new(if paired { "Sync now" } else { "Sync" }),
                        )
                        .clicked()
                    {
                        start = Some((id, false));
                    }
                    if paired
                        && ui
                            .add_enabled(available, egui::Button::new("Full sync"))
                            .on_hover_text(
                                "Verify all chat logs on both devices. Feather also does this monthly.",
                            )
                            .clicked()
                    {
                        start = Some((id, true));
                    }
                    if paired
                        && ui
                            .add_enabled(s.busy != Some(id), egui::Button::new("Forget"))
                            .clicked()
                    {
                        forget = Some(id);
                    }
                };
                if touch {
                    ui.horizontal_wrapped(header);
                    ui.horizontal_wrapped(buttons);
                } else {
                    ui.horizontal_wrapped(|ui| {
                        header(ui);
                        buttons(ui);
                    });
                }
                if s.busy == Some(id) {
                    s.progress.show(ui);
                } else if let Some(status) = s.status.get(&id) {
                    ui.small(status);
                }
                if touch {
                    ui.add_space(6.);
                }
            });
        }
    }
    if let Some(id) = forget {
        if let Err(e) = s.trust(id, None) {
            s.error = Some(e.to_string())
        }
    }
    drop(s);
    if let Some((id, full)) = start {
        connect(&shared, ui.ctx(), id, full);
    }
}
