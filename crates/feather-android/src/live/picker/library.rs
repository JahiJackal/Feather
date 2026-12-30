use super::*;
use fchat_storage::SettingsStore;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

#[derive(Default, Clone)]
pub(in crate::live) struct SharedLibrary {
    index: Arc<Mutex<Catalog>>,
    edits: Arc<AtomicU64>,
}

#[derive(Default)]
struct Catalog {
    names: EIconIndex,
    loading: bool,
    failed: bool,
    revision: u64,
}

pub(in crate::live) struct Library {
    shared: SharedLibrary,
    store: SettingsStore,
    seen: u64,
}

impl Library {
    pub(in crate::live) fn new(shared: SharedLibrary, store: SettingsStore) -> Self {
        let seen = shared.edits.load(Ordering::Relaxed);
        Self {
            shared,
            store,
            seen,
        }
    }

    // Copy only picker and media preferences. Login and mobile log policy stay local.
    fn install(&mut self, current: &mut GeneralSettings, saved: GeneralSettings, revision: u64) {
        current.eicon_categories = saved.eicon_categories;
        current.eicon_mosaics = saved.eicon_mosaics;
        current.pinned_eicons = saved.pinned_eicons;
        current.media_embed_policy = saved.media_embed_policy;
        self.seen = revision;
    }

    pub(in crate::live) fn refresh(&mut self, current: &mut GeneralSettings) {
        let revision = self.shared.edits.load(Ordering::Relaxed);
        if self.seen != revision {
            if let Ok(saved) = self.store.try_load_general() {
                self.install(current, saved, revision);
            }
        }
    }

    pub(in crate::live) fn edit(
        &mut self,
        current: &mut GeneralSettings,
        change: impl FnOnce(&mut GeneralSettings),
    ) -> bool {
        let Ok(mut saved) = self.store.try_load_general() else {
            return false;
        };
        change(&mut saved);
        if self.store.save_general(&saved).is_err() {
            return false;
        }
        let revision = self.shared.edits.fetch_add(1, Ordering::Relaxed) + 1;
        self.install(current, saved, revision);
        true
    }

    pub(super) fn index(
        &self,
        ui: &Ui,
        media: &Media,
        retry: bool,
    ) -> (EIconIndex, u64, bool, bool) {
        let mut catalog = self.shared.index.lock().unwrap();
        if !catalog.loading && (retry || (catalog.revision == 0 && !catalog.failed)) {
            if let Some((rt, api)) = media.network() {
                catalog.loading = true;
                catalog.failed = false;
                let shared = self.shared.index.clone();
                let store = self.store.clone();
                let ctx = ui.ctx().clone();
                rt.spawn(async move {
                    let disk = store.clone();
                    let (stamp, names) =
                        tokio::task::spawn_blocking(move || disk.load_eicon_cache())
                            .await
                            .ok()
                            .flatten()
                            .unwrap_or_default();
                    if !names.is_empty() {
                        let mut guard = shared.lock().unwrap();
                        guard.names = names.clone();
                        guard.revision += 1;
                        ctx.request_repaint();
                    }
                    let result = api.sync_eicon_index(names, stamp).await;
                    let mut guard = shared.lock().unwrap();
                    guard.loading = false;
                    if let Ok(data) = result {
                        guard.names = data.names.clone();
                        guard.revision += 1;
                        tokio::task::spawn_blocking(move || {
                            store.save_eicon_cache(data.as_of, &data.names)
                        });
                    } else {
                        guard.failed = true;
                    }
                    ctx.request_repaint();
                });
            }
        }
        (
            catalog.names.clone(),
            catalog.revision,
            catalog.loading,
            catalog.failed,
        )
    }
}
