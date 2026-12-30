use super::*;

#[derive(Default)]
pub struct SyncFrame {
    pub enabled: bool,
    pub logs_changed: bool,
    pub pins_updated: Vec<SyncUpdate>,
    pub activity: Option<String>,
}

pub struct Sync(Option<Shared>);
impl Sync {
    pub fn start(ctx: &egui::Context, root: PathBuf, logs: LogStore) -> Self {
        match State::load(root, logs) {
            Ok(state) => {
                let shared = Arc::new(Mutex::new(state));
                let weak = Arc::downgrade(&shared);
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("sync-service"), weak.clone()));
                let ctx = ctx.clone();
                thread::spawn(move || discovery::run(weak, ctx));
                Self(Some(shared))
            }
            Err(e) => {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("sync-error"), e.to_string()));
                Self(None)
            }
        }
    }

    pub fn allow_pairing(&self, allowed: bool) {
        if let Some(shared) = &self.0 {
            let mut s = shared.lock().unwrap();
            s.allow_pairing = allowed;
            if !allowed {
                if let Some(p) = &s.prompt {
                    p.cancel();
                }
            }
        }
    }

    pub fn frame(&self, logs: &LogStore, prompt_ui: impl FnOnce(&mut Prompt)) -> SyncFrame {
        let Some(shared) = &self.0 else {
            return SyncFrame::default();
        };
        let mut state = shared.lock().unwrap();
        if logs.root_dir() != state.logs.root_dir() {
            state.logs = logs.clone();
            state.retry.clear();
        }
        if let Some(prompt) = &mut state.prompt {
            prompt_ui(prompt);
        }
        SyncFrame {
            enabled: state.config.enabled,
            logs_changed: std::mem::take(&mut state.changed),
            pins_updated: std::mem::take(&mut state.pending_pins),
            activity: state.busy.and_then(|_| state.progress.activity()),
        }
    }
}
