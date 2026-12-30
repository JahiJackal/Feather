//! Persistent & transient UI state for the Eicon Maker modal.

use super::presets::{load_presets, save_presets};
use super::preview::PreviewState;
use super::process::{run_export, ExportRequest, ExportSummary};
use super::{best_grid_for_dimensions, EiconMakerConfig, FrameShape, InputMode};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

enum WorkerEvent {
    Log(String),
    Done(Result<ExportSummary, String>),
}

#[derive(Default)]
pub struct EiconMakerState {
    pub input_path: String,
    pub output_dir_override: String,
    pub config: EiconMakerConfig,

    pub presets: BTreeMap<String, EiconMakerConfig>,
    presets_loaded: bool,
    pub preset_name_input: String,
    pub selected_preset: String,
    pub confirm_delete_preset: Option<String>,

    pub status: Option<(String, bool)>,
    pub log_lines: Vec<String>,
    pub last_output_dir: Option<PathBuf>,

    pub preview: PreviewState,
    auto_grid_applied_for: Option<PathBuf>,

    pub running: bool,
    cancel_flag: Option<Arc<AtomicBool>>,
    worker_rx: Option<mpsc::Receiver<WorkerEvent>>,
}

impl EiconMakerState {
    pub fn ensure_loaded(&mut self) {
        if !self.presets_loaded {
            self.presets = load_presets();
            self.presets_loaded = true;
        }
    }

    pub fn detected_mode(&self) -> Option<InputMode> {
        let trimmed = self.input_path.trim();
        if trimmed.is_empty() {
            return None;
        }
        InputMode::detect_from_path(Path::new(trimmed))
    }

    pub fn set_input_path(&mut self, path: PathBuf) {
        self.input_path = path.to_string_lossy().into_owned();
        self.config.crop_pan_x = 0.0;
        self.config.crop_pan_y = 0.0;
        self.config.crop_zoom = 1.0;
        self.auto_grid_applied_for = None;
        if let Ok((w, h)) = image::image_dimensions(&path) {
            self.apply_auto_grid(&path, w, h);
        }
        self.status = None;
    }

    fn apply_auto_grid(&mut self, path: &Path, width: u32, height: u32) {
        let best = best_grid_for_dimensions(width, height);
        self.config.grid = best;
        if self.config.frame_shape == FrameShape::Circle && !best.is_square() {
            self.config.frame_shape = FrameShape::Square;
        }
        self.auto_grid_applied_for = Some(path.to_path_buf());
    }

    pub fn set_output_dir(&mut self, dir: PathBuf) {
        self.output_dir_override = dir.to_string_lossy().into_owned();
    }

    pub fn save_current_preset(&mut self) {
        let name = self.preset_name_input.trim().to_string();
        if name.is_empty() {
            self.status = Some(("Write a preset name before saving.".to_string(), true));
            return;
        }
        let mut cfg = self.config.clone();
        cfg.sanitize();
        self.presets.insert(name.clone(), cfg);
        match save_presets(&self.presets) {
            Ok(()) => {
                self.selected_preset = name.clone();
                self.confirm_delete_preset = None;
                self.status = Some((format!("Saved preset \"{name}\"."), false));
            }
            Err(err) => {
                self.status = Some((err, true));
            }
        }
    }

    pub fn load_selected_preset(&mut self) {
        let name = self.selected_preset.trim().to_string();
        if name.is_empty() {
            self.status = Some(("Choose a preset first.".to_string(), true));
            return;
        }
        let Some(cfg) = self.presets.get(&name).cloned() else {
            self.status = Some(("That preset no longer exists.".to_string(), true));
            return;
        };
        self.config = cfg;
        self.config.sanitize();
        self.preset_name_input = name.clone();
        self.confirm_delete_preset = None;
        self.status = Some((format!("Loaded preset \"{name}\"."), false));
    }

    pub fn delete_selected_preset(&mut self) {
        let name = self.selected_preset.trim().to_string();
        if name.is_empty() || !self.presets.contains_key(&name) {
            self.status = Some(("Choose a saved preset to delete.".to_string(), true));
            self.confirm_delete_preset = None;
            return;
        }
        self.presets.remove(&name);
        match save_presets(&self.presets) {
            Ok(()) => {
                self.selected_preset.clear();
                self.confirm_delete_preset = None;
                self.status = Some((format!("Deleted preset \"{name}\"."), false));
            }
            Err(err) => {
                self.status = Some((err, true));
            }
        }
    }

    pub fn start_export(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        let trimmed = self.input_path.trim();
        if trimmed.is_empty() {
            self.status = Some(("Select or drag an input file first.".to_string(), true));
            return;
        }

        let input_path = PathBuf::from(trimmed);
        let output_dir_override = {
            let out = self.output_dir_override.trim();
            if out.is_empty() {
                None
            } else {
                Some(PathBuf::from(out))
            }
        };

        let mut cfg = self.config.clone();
        cfg.sanitize();
        let req = ExportRequest {
            input_path,
            output_dir_override,
            config: cfg,
        };

        self.log_lines.clear();
        self.status = None;
        self.running = true;

        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flag = Some(Arc::clone(&cancel));

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        let egui_ctx = ctx.clone();

        std::thread::spawn(move || {
            let log_tx = tx.clone();
            let log_ctx = egui_ctx.clone();
            let result = run_export(req, &cancel, &move |line| {
                let _ = log_tx.send(WorkerEvent::Log(line));
                log_ctx.request_repaint();
            });
            let _ = tx.send(WorkerEvent::Done(result));
            egui_ctx.request_repaint();
        });
    }

    pub fn cancel_export(&mut self) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
            self.log_lines.push("Cancelling...".to_string());
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        // Keep preview synced to the current input path when valid
        let trimmed = self.input_path.trim();
        if trimmed.is_empty() {
            self.preview.clear();
            self.auto_grid_applied_for = None;
        } else {
            let path = Path::new(trimmed);
            if path.is_file() {
                self.preview.request_load(ctx, path);
                if let Some(src) = &self.preview.source {
                    if src.path == path && self.auto_grid_applied_for.as_deref() != Some(path) {
                        let (w, h) = (src.meta.orig_width, src.meta.orig_height);
                        let p = src.path.clone();
                        self.apply_auto_grid(&p, w, h);
                    }
                }
            }
        }

        // Drain worker logs & completion
        let mut finished = false;
        if let Some(rx) = &self.worker_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    WorkerEvent::Log(line) => self.log_lines.push(line),
                    WorkerEvent::Done(res) => {
                        finished = true;
                        match res {
                            Ok(summary) => {
                                let count = summary.files.len();
                                let dir = summary.output_dir;
                                self.status = Some((
                                    format!(
                                        "Generated {count} eicon{} in {}",
                                        if count == 1 { "" } else { "s" },
                                        dir.display()
                                    ),
                                    false,
                                ));
                                self.last_output_dir = Some(dir);
                            }
                            Err(err) => {
                                self.log_lines.push(String::new());
                                self.log_lines.push(format!("ERROR: {err}"));
                                self.status = Some((err, true));
                            }
                        }
                    }
                }
            }
        }
        if finished {
            self.running = false;
            self.cancel_flag = None;
            self.worker_rx = None;
        } else if self.running {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }

    pub fn release_preview_media(&mut self) {
        self.preview.release_textures();
    }
}
