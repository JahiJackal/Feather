//! Keep the same prepared stage across both transparent export frames.
use super::{
    comparison::Stage,
    ui_options::{reconstruct_alpha_from_mattes, StageBackground},
    VisualizeState,
};
use crate::visualize_presets::{copy_color_image_to_clipboard, crop_color_image};
use egui::{Color32, Rect, UserData};
use fchat_storage::GeneralSettings;
use std::time::Duration;
use uuid::Uuid;

#[derive(Default)]
pub enum ShareCapturePhase {
    #[default]
    Idle,
    DelayFirst,
    Waiting(Box<Pending>),
}

pub struct Pending {
    stage: Stage,
    rect: Rect,
    scale: f32,
    deadline: f64,
    token: UserData,
    black: Option<egui::ColorImage>,
}

impl VisualizeState {
    pub fn is_capturing(&self) -> bool {
        !matches!(self.share_capture, ShareCapturePhase::Idle)
    }

    pub fn capture_frame(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        now: f64,
        general: &GeneralSettings,
        build: impl FnOnce(&Self) -> Stage,
    ) {
        let ctx = painter.ctx();
        let transparent = self.ui_options.background == StageBackground::Transparent;
        let mut request = false;
        let pending = match std::mem::take(&mut self.share_capture) {
            ShareCapturePhase::Idle => return,
            ShareCapturePhase::DelayFirst => {
                request = true;
                Box::new(Pending {
                    stage: build(self),
                    rect,
                    scale: ctx.pixels_per_point(),
                    deadline: now + 4.0,
                    token: UserData::new(()),
                    black: None,
                })
            }
            ShareCapturePhase::Waiting(mut pending) => {
                let fail = |vis: &mut Self, message: &str| {
                    vis.share_status = Some((message.into(), true, now + 5.0))
                };
                if now >= pending.deadline {
                    fail(self, "Screenshot timed out. Please try again.");
                    return;
                }
                if rect != pending.rect || ctx.pixels_per_point() != pending.scale {
                    fail(self, "Canvas changed during capture. Please retry.");
                    return;
                }
                let shot = ctx.input(|i| {
                    i.events.iter().find_map(|ev| match ev {
                        egui::Event::Screenshot {
                            image, user_data, ..
                        } if *user_data == pending.token => Some(image.clone()),
                        _ => None,
                    })
                });
                if let Some(image) = shot {
                    let Some(crop) = crop_color_image(&image, rect, pending.scale) else {
                        fail(self, "Could not crop the visualiser stage.");
                        return;
                    };
                    if !transparent {
                        finalize_captured_stage_image(ctx, &crop, general, self, now);
                        return;
                    }
                    if let Some(black) = pending.black.take() {
                        if let Some(image) = reconstruct_alpha_from_mattes(&black, &crop) {
                            finalize_captured_stage_image(ctx, &image, general, self, now);
                        } else {
                            fail(self, "Screenshot sizes changed. Please retry.");
                        }
                        return;
                    }
                    pending.black = Some(crop);
                    pending.token = UserData::new(());
                    request = true;
                }
                pending
            }
        };
        let matte = transparent.then_some(if pending.black.is_some() {
            Color32::WHITE
        } else {
            Color32::BLACK
        });
        let paint_rect = super::zoom::virtual_stage_rect(rect, self.stage_zoom, self.stage_pan);
        pending.stage.paint(painter, paint_rect, None, matte);
        if request {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(pending.token.clone()));
            ctx.request_repaint();
        }
        ctx.request_repaint_after(Duration::from_millis(100));
        self.share_capture = ShareCapturePhase::Waiting(pending);
    }
}
fn finalize_captured_stage_image(
    ctx: &egui::Context,
    img: &egui::ColorImage,
    general: &GeneralSettings,
    vis: &mut VisualizeState,
    now_secs: f64,
) {
    let _ = copy_color_image_to_clipboard(img);
    match crate::visualiser::share::encode_color_image_png(img) {
        Ok(png_bytes) => {
            let uniq_id = Uuid::new_v4().simple().to_string();
            let filename = format!("feather-comparison-{}.png", &uniq_id[..8]);
            if crate::uploader::is_uploader_configured(&general.image_uploader) {
                let rx = crate::uploader::spawn_one_shot_upload(
                    png_bytes,
                    filename,
                    general.image_uploader.clone(),
                    ctx.clone(),
                );
                vis.share_upload_rx = Some(rx);
                vis.share_status = Some(("Uploading image...".into(), false, now_secs + 60.0));
            } else {
                std::thread::spawn(move || {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Save Visualiser Image")
                        .set_file_name(&filename)
                        .add_filter("PNG Image", &["png"])
                        .save_file()
                    {
                        let _ = std::fs::write(path, png_bytes);
                    }
                });
                vis.share_status = Some((
                    "Copied image & opened Save dialog!".into(),
                    false,
                    now_secs + 4.0,
                ));
            }
        }
        Err(e) => {
            vis.share_status = Some((e, true, now_secs + 5.0));
        }
    }
}
