pub mod image_prep;
pub mod sxcu;

mod file;
pub(crate) mod history;
mod providers;
mod request;
mod response;
pub use file::{UploadFile, EXTENSIONS, IMAGES};
pub(crate) use history::UploadHistory;
pub use image_prep::read_clipboard_image;
use providers::validate_provider;
pub(crate) use providers::{choices, label as provider_label, validate_for, BUILT_INS};
use request::execute_upload;
pub use sxcu::parse_sxcu;

use fchat_storage::ImageUploaderSettings;
use image_prep::generate_test_png;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadPhase {
    Preparing,
    Uploading,
    WaitingResponse,
    Error(String),
}

#[derive(Debug)]
pub struct ActiveUpload {
    pub id: u64,
    pub target_conv_key: String,
    pub is_test: bool,
    pub filename: String,
    pub provider_label: String,
    pub phase: UploadPhase,
    pub bytes_sent: Arc<AtomicU64>,
    pub total_bytes: Arc<AtomicU64>,
}

impl ActiveUpload {
    pub fn progress_fraction(&self) -> f32 {
        match self.phase {
            UploadPhase::Preparing => 0.05,
            UploadPhase::Uploading => {
                let total = self.total_bytes.load(Ordering::Relaxed);
                let sent = self.bytes_sent.load(Ordering::Relaxed);
                if total == 0 {
                    0.1
                } else {
                    (sent as f32 / total as f32).clamp(0.05, 0.95)
                }
            }
            UploadPhase::WaitingResponse => 0.96,
            UploadPhase::Error(_) => 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompletedUpload {
    pub target_conv_key: String,
    pub url: String,
    pub is_video: bool,
    pub wrap_in_url_tag: bool,
}

enum UploadEvent {
    Prepared {
        id: u64,
        filename: String,
    },
    Phase {
        id: u64,
        phase: UploadPhase,
    },
    Finished {
        id: u64,
        result: Result<request::Uploaded, String>,
        wrap_in_url_tag: bool,
    },
}

pub struct ImageUploadManager {
    next_id: u64,
    pub uploads: Vec<ActiveUpload>,
    pub history: UploadHistory,
    tx: mpsc::Sender<UploadEvent>,
    rx: mpsc::Receiver<UploadEvent>,
    pub last_test_result: Option<Result<String, String>>,
}

impl ImageUploadManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            next_id: 1,
            uploads: Vec::new(),
            history: UploadHistory::default(),
            tx,
            rx,
            last_test_result: None,
        }
    }

    pub fn active_provider_label(settings: &ImageUploaderSettings) -> String {
        providers::label(&settings.active_provider).to_owned()
    }

    pub fn start_upload(
        &mut self,
        rt: &tokio::runtime::Handle,
        ctx: egui::Context,
        target_conv_key: String,
        file: UploadFile,
        settings: ImageUploaderSettings,
    ) -> u64 {
        let settings = route_file(settings, &file.name());
        self.spawn_upload_inner(rt, ctx, target_conv_key, false, file, settings)
    }

    pub fn start_test_upload(
        &mut self,
        rt: &tokio::runtime::Handle,
        ctx: egui::Context,
        mut settings: ImageUploaderSettings,
        provider_override: Option<String>,
    ) -> u64 {
        if let Some(p) = provider_override {
            settings.active_provider = p;
        }
        // Test the format this destination will receive, even for a tiny sample.
        settings.optimize_images = settings.use_webp_for(&settings.active_provider);
        settings.webp_only_if_smaller = false;
        self.last_test_result = None;
        let png = generate_test_png();
        self.spawn_upload_inner(
            rt,
            ctx,
            String::new(),
            true,
            UploadFile::Bytes("feather-test.png".into(), png),
            settings,
        )
    }

    fn spawn_upload_inner(
        &mut self,
        rt: &tokio::runtime::Handle,
        ctx: egui::Context,
        target_conv_key: String,
        is_test: bool,
        file: UploadFile,
        settings: ImageUploaderSettings,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;

        let filename = file.name();
        let provider_label = Self::active_provider_label(&settings);
        let bytes_sent = Arc::new(AtomicU64::new(0));
        let total_bytes = Arc::new(AtomicU64::new(0));

        self.uploads.push(ActiveUpload {
            id,
            target_conv_key,
            is_test,
            filename,
            provider_label,
            phase: UploadPhase::Preparing,
            bytes_sent: Arc::clone(&bytes_sent),
            total_bytes: Arc::clone(&total_bytes),
        });

        let tx = self.tx.clone();
        let wrap_in_url_tag = settings.wrap_in_url_tag;
        rt.spawn(async move {
            let result = execute_upload(
                id,
                file,
                settings,
                bytes_sent,
                total_bytes,
                tx.clone(),
                ctx.clone(),
            )
            .await;
            let _ = tx.send(UploadEvent::Finished {
                id,
                result,
                wrap_in_url_tag,
            });
            ctx.request_repaint();
        });

        id
    }

    /// Poll background upload progress & return newly completed conversation uploads.
    pub fn poll(&mut self) -> Vec<CompletedUpload> {
        let mut completed = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                UploadEvent::Prepared { id, filename } => {
                    if let Some(upload) = self.uploads.iter_mut().find(|u| u.id == id) {
                        upload.filename = filename;
                    }
                }
                UploadEvent::Phase { id, phase } => {
                    if let Some(u) = self.uploads.iter_mut().find(|u| u.id == id) {
                        u.phase = phase;
                    }
                }
                UploadEvent::Finished {
                    id,
                    result,
                    wrap_in_url_tag,
                } => {
                    if let Some(idx) = self.uploads.iter().position(|u| u.id == id) {
                        let is_test = self.uploads[idx].is_test;
                        match result {
                            Ok(upload) => {
                                if is_test {
                                    self.last_test_result = Some(Ok(upload.url));
                                    self.uploads.remove(idx);
                                } else {
                                    let done = self.uploads.remove(idx);
                                    self.history.record(&done, &upload);
                                    completed.push(CompletedUpload {
                                        is_video: file::video_mime(&done.filename).is_some(),
                                        target_conv_key: done.target_conv_key,
                                        url: upload.url,
                                        wrap_in_url_tag,
                                    });
                                }
                            }
                            Err(err) => {
                                if is_test {
                                    self.last_test_result = Some(Err(err));
                                    self.uploads.remove(idx);
                                } else {
                                    self.uploads[idx].phase = UploadPhase::Error(err);
                                }
                            }
                        }
                    }
                }
            }
        }
        completed
    }

    pub fn dismiss(&mut self, id: u64) {
        self.uploads.retain(|u| u.id != id);
    }

    pub fn has_active_test(&self) -> bool {
        self.uploads.iter().any(|u| u.is_test)
    }
}

/// Freeze a one-off host for both media types without changing preferences.
pub(crate) fn picker_settings(
    settings: &ImageUploaderSettings,
    once: Option<String>,
) -> ImageUploaderSettings {
    let mut snapshot = settings.clone();
    if let Some(key) = once {
        snapshot.active_provider = key;
        snapshot.video_provider = None;
    }
    snapshot
}

fn route_file(mut settings: ImageUploaderSettings, name: &str) -> ImageUploaderSettings {
    if file::video_mime(name).is_some() {
        if let Some(key) = settings.video_provider.take() {
            settings.active_provider = key;
        }
    }
    settings
}

pub(crate) fn destinations(settings: &ImageUploaderSettings) -> String {
    let image = provider_label(&settings.active_provider);
    match settings.video_provider.as_deref() {
        Some(key) if key != settings.active_provider => {
            format!("Images: {image} · Videos: {}", provider_label(key))
        }
        _ => format!("Upload via {image}"),
    }
}

/// Returns `true` if the user has an enabled and ready-to-use uploader configured.
pub fn is_uploader_configured(settings: &ImageUploaderSettings) -> bool {
    settings.enabled && validate_provider(settings).is_ok()
}

/// Upload raw image bytes on a background thread using the configured uploader and deliver
/// the resulting URL (or error) over a one-shot channel.
pub fn spawn_one_shot_upload(
    raw_bytes: Vec<u8>,
    filename: String,
    settings: ImageUploaderSettings,
    ctx: egui::Context,
) -> mpsc::Receiver<Result<String, String>> {
    let (res_tx, res_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                let _ = res_tx.send(Err(format!("Upload runtime error: {e}")));
                ctx.request_repaint();
                return;
            }
        };
        let (ev_tx, _ev_rx) = mpsc::channel();
        let bytes_sent = Arc::new(AtomicU64::new(0));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let res = rt.block_on(execute_upload(
            0,
            UploadFile::Bytes(filename, raw_bytes),
            settings,
            bytes_sent,
            total_bytes,
            ev_tx,
            ctx.clone(),
        ));
        let _ = res_tx.send(res.map(|upload| upload.url));
        ctx.request_repaint();
    });
    res_rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_off_host_wins_over_video_routing_and_does_not_change_defaults() {
        let up = ImageUploaderSettings {
            active_provider: "imgbb".into(),
            video_provider: Some("litterbox".into()),
            ..Default::default()
        };
        for name in ["movie.Mp4", "clip.WEBM", "photo.png"] {
            let once = picker_settings(&up, Some("tmpfiles".into()));
            assert_eq!(route_file(once, name).active_provider, "tmpfiles");
            let normal = route_file(picker_settings(&up, None), name);
            assert_eq!(
                normal.active_provider,
                if name == "photo.png" {
                    "imgbb"
                } else {
                    "litterbox"
                }
            );
        }
        assert_eq!(up.active_provider, "imgbb");
        assert_eq!(up.video_provider.as_deref(), Some("litterbox"));
    }

    #[test]
    fn removed_or_disabled_video_providers_do_not_fall_back_to_another_host() {
        let mut up = ImageUploaderSettings::default();
        assert_eq!(route_file(up.clone(), "clip.mp4").active_provider, "catbox");
        up.video_provider = Some("sharex:Missing".into());
        let routed = route_file(up.clone(), "clip.webm");
        assert!(validate_provider(&routed).is_err());
        up.video_provider = Some("litterbox".into());
        up.video_support.insert("litterbox".into(), false);
        assert!(!route_file(up, "clip.webm").supports_video());
    }
}
