use crate::{
    chat::{MUTED, PANEL},
    client::page,
    input::{Field, Prompt},
    live::widgets,
    rich::{bold, SKY, TEXT},
};
use egui::{Context, FontId, RichText, ScrollArea, TextStyle, Ui};
use fchat_storage::LogStore;
use feather_sync::{Prompt as PairPrompt, Sync, SyncFrame};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub fn logs(root: &Path) -> LogStore {
    LogStore::new(root.join("logs"))
}

pub struct Panel {
    root: Option<PathBuf>,
    logs: Option<LogStore>,
    service: Option<Sync>,
    open: bool,
    allow_pairing: bool,
    code: String,
    submit: Option<String>,
}

impl Panel {
    pub fn new(root: Option<PathBuf>) -> Self {
        let logs = root.as_deref().map(logs);
        Self {
            root,
            logs,
            service: None,
            open: false,
            allow_pairing: false,
            code: String::new(),
            submit: None,
        }
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.code.clear();
        self.submit = None;
        if let Some(service) = &self.service {
            service.allow_pairing(false);
            self.allow_pairing = false;
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn finish(&mut self, result: &str) {
        if let Some(draft) = result.strip_prefix('D') {
            self.code = digits(draft);
        } else if let Some(code) = result.strip_prefix('S') {
            let clean = digits(code);
            self.code = clean.clone();
            if clean.len() == 6 {
                self.submit = Some(clean);
            }
        }
    }

    pub fn poll(&mut self, ctx: &Context) -> (SyncFrame, bool, Option<Field>) {
        if self.service.is_none() {
            if let (Some(root), Some(logs)) = (&self.root, &self.logs) {
                self.service = Some(Sync::start(ctx, root.clone(), logs.clone()));
            }
        }
        if let Some(service) = &self.service {
            if self.allow_pairing != self.open {
                service.allow_pairing(self.open);
                self.allow_pairing = self.open;
            }
        }
        let mut prompted = false;
        let mut field = None;
        let frame = if let (Some(service), Some(logs)) = (&self.service, &self.logs) {
            let code = self.code.as_str();
            let submit = &mut self.submit;
            service.frame(logs, |prompt| {
                prompted = true;
                field = render_prompt(ctx, prompt, code, submit);
            })
        } else {
            SyncFrame::default()
        };
        if !prompted {
            self.code.clear();
            self.submit = None;
        }
        (frame, prompted, field)
    }

    pub fn show(&mut self, ctx: &Context) {
        let mut close = false;
        page(ctx, |ui| {
            if widgets::title(ui, "Sync", "Local network devices", "Back") {
                close = true;
            }
            if self.root.is_none() {
                ui.colored_label(MUTED, "Android app storage is unavailable.");
                return;
            }
            ScrollArea::vertical()
                .id_salt("android-sync")
                .min_scrolled_height(1.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    apply_touch_style(ui);
                    feather_sync::tab(ui);
                });
        });
        if close {
            self.close();
            ctx.request_repaint();
        }
    }
}

fn digits(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_digit()).take(6).collect()
}

fn apply_touch_style(ui: &mut Ui) {
    let style = ui.style_mut();
    style.spacing.interact_size.y = 44.0;
    style.spacing.button_padding = egui::vec2(14.0, 10.0);
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.text_styles.insert(TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(15.0));
    style.text_styles.insert(TextStyle::Heading, bold(19.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(13.0));
    style.visuals.widgets.inactive.weak_bg_fill = PANEL;
    style.visuals.widgets.inactive.bg_fill = PANEL;
    style.visuals.widgets.hovered.weak_bg_fill = PANEL;
    style.visuals.widgets.hovered.bg_fill = PANEL;
    style.visuals.widgets.active.weak_bg_fill = PANEL;
    style.visuals.widgets.active.bg_fill = PANEL;
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(12);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(12);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(12);
    style.visuals.widgets.inactive.fg_stroke.color = TEXT;
    style.visuals.widgets.hovered.fg_stroke.color = SKY;
    style.visuals.widgets.active.fg_stroke.color = SKY;
}

fn render_prompt(
    ctx: &Context,
    prompt: &mut PairPrompt,
    code: &str,
    submit: &mut Option<String>,
) -> Option<Field> {
    let client = prompt.code().is_empty();
    if client {
        if let Some(entered) = submit.take() {
            if entered.len() == 6 {
                prompt.input = entered;
                prompt.submit();
            }
        }
    }
    let (field, cancel) = render_prompt_ui(
        ctx,
        prompt.name(),
        prompt.code(),
        prompt.seconds_left(),
        client && prompt.input.len() == 6,
        code,
    );
    if cancel {
        prompt.cancel();
    }
    ctx.request_repaint_after(Duration::from_secs(1));
    field
}

fn render_prompt_ui(
    ctx: &Context,
    peer_name: &str,
    display_code: &str,
    seconds_left: u64,
    submitted: bool,
    draft: &str,
) -> (Option<Field>, bool) {
    let client = display_code.is_empty();
    let mut field = None;
    let mut cancel = false;
    page(ctx, |ui| {
        if widgets::title(ui, "Pair devices", peer_name, "Cancel") {
            cancel = true;
        }
        ui.colored_label(
            MUTED,
            "Pairing shares your conversations and important settings both ways, including future changes.",
        );
        ui.add_space(8.0);
        if client {
            if submitted {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.colored_label(TEXT, "Pairing and starting sync…");
                });
            } else {
                ui.colored_label(TEXT, "Enter the six-digit code shown on the other device.");
                field = Some(Prompt::PairCode(draft.to_owned()).place(ui));
            }
        } else {
            ui.colored_label(SKY, "Only enter this code on a device you trust.");
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(14)
                .inner_margin(egui::Margin::symmetric(16, 18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(display_code).font(bold(32.0)).color(TEXT));
                    });
                });
        }
        ui.add_space(6.0);
        ui.colored_label(MUTED, format!("Expires in {seconds_left} seconds"));
    });
    (field, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{vec2, Pos2, RawInput, Rect};

    fn disable_discovery(dir: &Path) {
        // Disable discovery so a layout test cannot advertise a device.
        std::fs::write(
            dir.join(".sync-devices.json"),
            r#"{"id":"00000000-0000-4000-8000-000000000001","enabled":false,"peers":{}}"#,
        )
        .unwrap();
    }

    #[test]
    fn sync_screen_embeds_the_shared_device_list_across_sizes() {
        let dir = tempfile::tempdir().unwrap();
        disable_discovery(dir.path());
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let mut panel = Panel::new(Some(dir.path().into()));
        panel.open();
        for size in [vec2(360.0, 780.0), vec2(900.0, 1250.0)] {
            let rect = crate::insets::safe_rect(
                Rect::from_min_size(Pos2::ZERO, size),
                (135 << 32) | 96,
                3.0,
            );
            let mut render = || {
                ctx.run(
                    RawInput {
                        screen_rect: Some(rect),
                        ..Default::default()
                    },
                    |ctx| {
                        let (_, prompted, _) = panel.poll(ctx);
                        assert!(!prompted);
                        panel.show(ctx);
                    },
                )
            };
            render();
            let output = render();
            for label in ["Sync", "Back", "Discover and sync on the local network"] {
                assert!(
                    output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t)
                        if t.galley.text() == label
                            && rect
                                .intersect(s.clip_rect)
                                .contains_rect(Rect::from_min_size(t.pos, t.galley.size())))),
                    "missing or clipped {label} at {size:?}"
                );
            }
        }
    }

    #[test]
    fn pair_code_input_filters_digits_and_submits_only_six_digits() {
        let mut panel = Panel::new(None);
        panel.finish("D12a34");
        assert_eq!(panel.code, "1234");
        assert!(panel.submit.is_none());

        panel.finish("S12345");
        assert_eq!(panel.code, "12345");
        assert!(panel.submit.is_none());

        panel.finish("S12-345678");
        assert_eq!(panel.code, "123456");
        assert_eq!(panel.submit.as_deref(), Some("123456"));

        panel.close();
        assert!(panel.code.is_empty());
        assert!(panel.submit.is_none());
    }

    #[test]
    fn pairing_prompt_renders_server_code_client_input_and_cancel() {
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let rect = crate::insets::safe_rect(
            Rect::from_min_size(Pos2::ZERO, vec2(360.0, 780.0)),
            (135 << 32) | 96,
            3.0,
        );

        // Server side: shows 6-digit code, no native editor, Cancel works.
        let mut cancel_pos = None;
        let output = ctx.run(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                let (field, cancelled) =
                    render_prompt_ui(ctx, "Desktop PC", "482913", 95, false, "");
                assert!(field.is_none());
                assert!(!cancelled);
            },
        );
        for label in ["Pair devices", "Desktop PC", "482913", "Cancel"] {
            let pos = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        let bounds = Rect::from_min_size(t.pos, t.galley.size());
                        assert!(
                            rect.intersect(s.clip_rect).contains_rect(bounds),
                            "clipped {label}"
                        );
                        Some(bounds.center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            if label == "Cancel" {
                cancel_pos = Some(pos);
            }
        }
        let pos = cancel_pos.unwrap();
        let mut cancelled = false;
        for pressed in [true, false] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(rect),
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    let (_, c) = render_prompt_ui(ctx, "Desktop PC", "482913", 94, false, "");
                    cancelled |= c;
                },
            );
        }
        assert!(cancelled);

        // Client side: allocates Prompt::PairCode inside safe rect; hides it once submitted.
        let mut field = None;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                let (f, c) = render_prompt_ui(ctx, "Desktop PC", "", 90, false, "123");
                assert!(!c);
                field = f;
            },
        );
        let f = field.unwrap();
        assert!(matches!(f.prompt, Prompt::PairCode(ref d) if d == "123"));
        assert!(rect.contains_rect(f.rect));

        let output = ctx.run(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                let (f, _) = render_prompt_ui(ctx, "Desktop PC", "", 89, true, "123456");
                assert!(f.is_none());
            },
        );
        assert!(output.shapes.iter().any(|s| matches!(
            &s.shape,
            egui::Shape::Text(t) if t.galley.text() == "Pairing and starting sync…"
        )));
    }
}
