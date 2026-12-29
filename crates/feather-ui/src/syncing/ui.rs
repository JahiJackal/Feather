use super::*;
use std::sync::Weak;

pub(crate) fn tab(ui: &mut egui::Ui) {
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
    ui.heading(format!("This computer · {}", s.device.name));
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
            s.nearby.clear();
            s.retry.clear();
        }
    }
    ui.label("Sync this device with another computer running Feather. All your conversations and important settings stay shared between paired machines. Only pair devices you trust.");
    ui.collapsing(
        egui::RichText::new("What gets synced?").small().weak(),
        |ui| {
            ui.small(
                "Shared both ways for all characters: chat logs, unsent drafts (when saving is enabled on both computers), pinned conversations, sidebar folders & ordering, pinned/favorite eicons, eicon usage, mosaics & categories, pinned characters, status pins & history, saved ads, vanished/hidden users, character prefixes, highlights, per-conversation overrides, custom themes, saved Visualiser characters, custom dictionary, and saved searches.",
            );
            ui.small(
                "Stays local: passwords, login state, uploader keys, file paths, and per-device display/audio preferences.",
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
            "Paired computers"
        } else {
            "Nearby computers"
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
                "No paired computers yet."
            } else if s.config.enabled {
                "Looking for Feather on your network… Keep Feather open on both computers."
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
                ui.horizontal_wrapped(|ui| {
                    ui.strong(name);
                    if let Some(peer) = nearby {
                        ui.weak(peer.addr.ip().to_string());
                    } else {
                        ui.weak("Offline");
                    }
                    let available = nearby.is_some() && s.busy.is_none() && s.config.enabled;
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
                        && ui.add_enabled(available, egui::Button::new("Full sync"))
                            .on_hover_text("Verify all chat logs on both computers. Feather also does this monthly.")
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
                });
                if s.busy == Some(id) {
                    s.progress.show(ui);
                } else if let Some(status) = s.status.get(&id) {
                    ui.small(status);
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

pub(super) fn prompt(ctx: &egui::Context, palette: &crate::theme::ThemePalette, p: &mut Prompt) {
    let mut open = true;
    let client = p.code.is_empty();
    let mut cancel = false;
    crate::modals::show_centered_modal(
        ctx,
        "sync-pair",
        "Pair computers",
        [450., 290.],
        palette,
        &mut open,
        |ui| {
            ui.heading(&p.peer.name);
            ui.label(
                "Pairing shares your conversations and important settings both ways, including future changes.",
            );
            ui.add_space(8.);
            if client {
                ui.label("Enter the six-digit code shown on the other computer.");
                let input = &mut p.input;
                let response = ui.add(egui::TextEdit::singleline(input).char_limit(6));
                input.retain(|c| c.is_ascii_digit());
                let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui
                    .add_enabled(input.len() == 6, egui::Button::new("Pair and sync"))
                    .clicked()
                    || (enter && input.len() == 6)
                {
                    let _ = p.reply.send(Some(input.clone()));
                }
            } else {
                ui.label("Only enter this code on a computer you trust.");
                ui.heading(egui::RichText::new(&p.code).monospace().size(26.));
            }
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                ui.weak(format!(
                    "Expires in {} seconds",
                    TIMEOUT.saturating_sub(p.started.elapsed()).as_secs()
                ));
            });
        },
    );
    if cancel || !open {
        let _ = p.reply.send(None);
    }
    ctx.request_repaint_after(Duration::from_secs(1));
}
