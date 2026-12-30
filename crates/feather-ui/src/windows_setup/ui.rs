use super::install::{self, Plan};
use crate::{
    modals::{show_centered_modal, surface::ModalSize},
    theme::ThemePalette,
    FeatherApp,
};
use egui::{Context, RichText, ViewportCommand};
use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, TryRecvError},
};

pub struct Setup {
    plan: Plan,
    default_folder: PathBuf,
    pending: Option<Receiver<io::Result<PathBuf>>>,
    error: Option<String>,
    app: Option<Box<FeatherApp>>,
    finishing: bool,
    missing_helper: bool,
}

impl Setup {
    pub fn new(folder: PathBuf) -> Self {
        let current_data = fchat_storage::default_data_dir();
        Self {
            plan: Plan {
                folder: folder.clone(),
                data: current_data.clone(),
                current_data,
                desktop: false,
            },
            default_folder: folder,
            pending: None,
            error: None,
            app: None,
            finishing: false,
            missing_helper: std::env::current_exe()
                .is_ok_and(|p| !p.with_file_name(install::HELPER).is_file()),
        }
    }
    pub fn begin(self, ctx: &Context) -> Box<dyn eframe::App> {
        let _ = crate::fonts::apply_fonts(ctx, None);
        let general = fchat_storage::GeneralSettings::default();
        ThemePalette::for_theme(general.theme).apply_to_egui_with_density(
            ctx,
            general.font_size,
            general.ui_density,
        );
        Box::new(self)
    }

    fn start(&mut self, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let plan = self.plan.clone();
        self.error = None;
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(install::run(plan));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = self.pending.as_ref() else {
            return;
        };
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(io::Error::other("Setup stopped unexpectedly.")),
            Ok(result) => result,
        };
        self.pending = None;
        match result {
            Err(err) => self.error = Some(format!("Could not install Feather. {err}")),
            Ok(exe) => {
                if let Err(err) = Command::new(&exe)
                    .current_dir(exe.parent().unwrap())
                    .arg("--after-install")
                    .arg(std::process::id().to_string())
                    .spawn()
                {
                    crate::show_windows_error("Feather installed",&format!("Open Feather from the Start menu to continue. Automatic launch failed.\n\n{err}"));
                }
                self.finishing = true;
                ctx.request_repaint();
            }
        }
    }
}

fn location(ui: &mut egui::Ui, label: &str, path: &mut PathBuf, default: &Path, child: &str) {
    ui.horizontal(|ui| {
        ui.strong(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Browse…").clicked() {
                if let Some(parent) = rfd::FileDialog::new()
                    .set_title(format!("Choose where to create {child}"))
                    .pick_folder()
                {
                    *path = parent.join(child);
                }
            }
            if path != default && ui.button("Reset").clicked() {
                *path = default.to_owned();
            }
        });
    });
    ui.add(egui::Label::new(path.display().to_string()).truncate())
        .on_hover_text(path.display().to_string());
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        if let Some(app) = self.app.as_mut() {
            return app.update(ctx, frame);
        }
        if self.finishing {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.poll(ctx);
        if self.finishing {
            return;
        }
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
        let mut open = true;
        let mut dismiss = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut install = false;
        show_centered_modal(
            ctx,
            "windows_setup",
            "Install Feather?",
            ModalSize::FitContent { width: 530.0 },
            &palette,
            &mut open,
            |ui| {
                if self.pending.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Installing Feather and preparing your data…");
                    });
                    return;
                }
                ui.label("Add Feather to your Start menu and Windows Installed apps for this account. You can also keep using it from here.");
                ui.add_space(8.);
                location(
                    ui,
                    "Install folder",
                    &mut self.plan.folder,
                    &self.default_folder,
                    "Feather",
                );
                ui.add_space(8.);
                location(
                    ui,
                    "Data folder",
                    &mut self.plan.data,
                    &self.plan.current_data,
                    "Feather Data",
                );
                if self.plan.data != self.plan.current_data {
                    ui.small("Existing Feather settings, drafts and history will be copied here. The originals will stay in place. Separate log folders stay where they are.");
                } else {
                    ui.small("Settings, chats and drafts stay here. Browse to choose a different drive or folder.");
                }
                ui.add_space(6.);
                ui.checkbox(&mut self.plan.desktop, "Create a desktop shortcut");
                if self.missing_helper {
                    ui.colored_label(
                        palette.warning,
                        "For video playback, extract the full Windows ZIP before installing.",
                    );
                }
                if let Some(err) = &self.error {
                    ui.colored_label(palette.danger, err);
                }
                ui.add_space(8.);
                ui.separator();
                ui.horizontal(|ui| {
                    dismiss |= ui.button("Not now").clicked();
                    ui.small("Ask again in 30 days");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        install = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Install and open")
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(palette.accent)
                                .min_size(egui::vec2(140., 30.)),
                            )
                            .clicked();
                    });
                });
            },
        );
        if self.pending.is_none() {
            if install {
                self.start(ctx);
            } else if !open || dismiss || ctx.input(|i| i.viewport().close_requested()) {
                if let Err(err) = super::remind_later() {
                    tracing::warn!("Could not save setup reminder: {err}");
                }
                if !ctx.input(|i| i.viewport().close_requested()) {
                    self.app = Some(Box::new(FeatherApp::new(ctx)));
                    ctx.request_repaint();
                }
            }
        }
    }
}

#[test]
fn setup_actions_fit_the_smallest_window_with_a_custom_data_location() {
    let ctx = Context::default();
    let mut setup = Setup::new(r"C:\Users\Example\AppData\Local\Programs\Feather".into());
    setup.plan.data = r"D:\Files\Feather Data".into();
    setup.missing_helper = true;
    let mut app = setup.begin(&ctx);
    let mut frame = eframe::Frame::_new_kittest();
    let mut seen = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(760., 520.),
            )),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| app.update(ctx, &mut frame));
        seen.clear();
        for shape in output.shapes {
            if let egui::Shape::Text(text) = shape.shape {
                if shape
                    .clip_rect
                    .contains_rect(egui::Rect::from_min_size(text.pos, text.galley.size()))
                {
                    seen.push(text.galley.text().to_string());
                }
            }
        }
    }
    for label in [
        "Install folder",
        "Data folder",
        "Not now",
        "Install and open",
    ] {
        assert!(
            seen.iter().any(|s| s == label),
            "Missing or clipped {label} in {seen:?}"
        );
    }
}
