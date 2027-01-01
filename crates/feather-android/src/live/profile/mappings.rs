//! All characters on an account share one refresh and one immutable label snapshot.
use fchat_protocol::{ApiClient, MappingList};
use fchat_storage::SettingsStore;
use std::sync::{Arc, Mutex};
use tokio::runtime::Handle;

#[derive(Default, Clone)]
pub(in crate::live) struct Mappings(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    snapshot: Option<Arc<MappingList>>,
    loading: bool,
    failed: bool,
    save_failed: bool,
}

impl Mappings {
    pub(super) fn snapshot(&self) -> Option<Arc<MappingList>> {
        self.0.lock().unwrap().snapshot.clone()
    }

    pub(super) fn refresh(
        &self,
        rt: &Handle,
        api: ApiClient,
        store: SettingsStore,
        ctx: egui::Context,
        retry: bool,
    ) {
        let mut state = self.0.lock().unwrap();
        if state.loading || (!retry && (state.failed || state.snapshot.is_some())) {
            return;
        }
        state.loading = true;
        state.failed = false;
        let read_disk = state.snapshot.is_none();
        let shared = self.0.clone();
        rt.spawn(async move {
            if read_disk {
                let disk = store.clone();
                if let Ok(Some(map)) =
                    tokio::task::spawn_blocking(move || disk.load_mapping_cache()).await
                {
                    shared.lock().unwrap().snapshot = Some(Arc::new(map));
                    ctx.request_repaint();
                }
            }
            match api.get_mapping_list().await {
                Ok(map) => {
                    let map = Arc::new(map);
                    shared.lock().unwrap().snapshot = Some(map.clone());
                    ctx.request_repaint();
                    let saved =
                        tokio::task::spawn_blocking(move || store.save_mapping_cache(&map)).await;
                    shared.lock().unwrap().save_failed = !matches!(saved, Ok(Ok(())));
                }
                Err(_) => shared.lock().unwrap().failed = true,
            }
            shared.lock().unwrap().loading = false;
            ctx.request_repaint();
        });
    }

    pub(super) fn notice(&self, ui: &mut egui::Ui) -> bool {
        let state = self.0.lock().unwrap();
        if state.loading && state.snapshot.is_none() {
            ui.colored_label(crate::rich::SKY, "Loading profile labels…");
        } else if state.failed && !state.loading {
            let label = if state.snapshot.is_some() {
                "Using saved labels · Retry refresh"
            } else {
                "Labels unavailable · Retry"
            };
            return crate::client::button(ui, label);
        } else if state.save_failed && !state.loading {
            return crate::client::button(ui, "Labels not saved offline · Retry");
        }
        false
    }
}
