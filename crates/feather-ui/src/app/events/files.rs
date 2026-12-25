use crate::app::events::BgResult;
use crate::app::tabs::AppTab;
use crate::app::FeatherApp;
use crate::uploader;
use fchat_storage::default_data_dir;
use std::path::PathBuf;

impl FeatherApp {
    pub(super) fn pick_path(
        &self,
        selection: impl std::future::Future<Output = Option<rfd::FileHandle>> + Send + 'static,
        result: impl FnOnce(PathBuf) -> BgResult + Send + 'static,
    ) {
        self.spawn_optional(async move {
            selection
                .await
                .map(|file| result(file.path().to_path_buf()))
        });
    }

    pub(super) fn picked_visualiser_preset_file(&mut self, path: PathBuf) {
        if self.modals.vis_preset_draft.name.trim().is_empty() {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                self.modals.vis_preset_draft.name = stem.replace(['_', '-'], " ");
            }
        }
        self.modals.vis_preset_draft.picked_path = Some(path);
        self.modals.vis_preset_draft.status = None;
    }

    pub(super) fn pick_uploader(&self) {
        self.spawn_optional(async {
            let file = rfd::AsyncFileDialog::new()
                .set_title("Import ShareX Custom Uploader (.sxcu)")
                .add_filter("ShareX Custom Uploader", &["sxcu", "json"])
                .pick_file()
                .await?;
            let result = tokio::fs::read_to_string(file.path())
                .await
                .map_err(|err| format!("Could not read file: {err}"))
                .and_then(|raw| uploader::parse_sxcu(&raw));
            Some(BgResult::UploaderImported(result))
        });
    }

    pub(super) fn uploader_imported(
        &mut self,
        result: Result<fchat_storage::ShareXUploaderConfig, String>,
    ) {
        self.modals.sxcu_status = Some(match result {
            Ok(cfg) => {
                let name = cfg.display_name();
                let up = &mut self.general.image_uploader;
                up.sharex_uploaders
                    .retain(|u| !u.display_name().eq_ignore_ascii_case(&name));
                up.sharex_uploaders.push(cfg);
                up.active_provider = format!("sharex:{name}");
                (format!("Imported ShareX uploader '{name}'."), false)
            }
            Err(err) => (err, true),
        });
    }

    pub(super) fn imported_spellcheck_dict(
        &mut self,
        ctx: &egui::Context,
        res: Result<fchat_storage::SpellcheckLanguage, String>,
    ) {
        match res {
            Ok(lang) => {
                let code = lang.code.clone();
                self.general
                    .spellcheck_languages
                    .retain(|l| !l.code.eq_ignore_ascii_case(&code));
                self.general.spellcheck_languages.push(lang);
                crate::spellcheck::sync_dictionaries(
                    self.general.spellcheck_en_us_enabled,
                    &self.general.spellcheck_languages,
                    Some(ctx.clone()),
                );
                self.modals.spellcheck_status =
                    Some((format!("Added dictionary '{code}'."), false));
            }
            Err(err) => {
                self.modals.spellcheck_status = Some((err, true));
            }
        }
    }

    pub(super) fn upload_read(
        &mut self,
        ctx: &egui::Context,
        tab_id: usize,
        conv_key: String,
        file: std::io::Result<(String, Vec<u8>)>,
    ) {
        let Some(tab) = AppTab::upload_target(&mut self.tabs, tab_id, &conv_key) else {
            return;
        };
        match file {
            Ok((name, bytes)) => {
                tab.ui.uploader.start_upload(
                    self.rt.handle(),
                    ctx.clone(),
                    conv_key,
                    name,
                    bytes,
                    self.general.image_uploader.clone(),
                );
            }
            Err(err) => tracing::warn!("Could not read image for upload: {err}"),
        }
    }

    pub(super) fn pick_spellcheck_dict(&mut self) {
        let dict_dir = default_data_dir().join("dictionaries");
        self.spawn_optional(async move {
            let file = rfd::AsyncFileDialog::new()
                .set_title("Select Hunspell Dictionary (.dic or .aff)")
                .add_filter("Hunspell Dictionary", &["dic", "aff"])
                .pick_file()
                .await?;
            let picked = file.path().to_path_buf();
            let res = tokio::task::spawn_blocking(move || {
                crate::spellcheck::import_dictionary_file(&picked, &dict_dir)
            })
            .await
            .unwrap_or_else(|e| Err(format!("Dictionary import failed: {e}")));
            Some(BgResult::ImportedSpellcheckDict(res))
        });
    }

    pub(super) fn test_image_uploader(
        &mut self,
        ctx: &egui::Context,
        provider_override: Option<String>,
    ) {
        self.modals.uploader_test_busy = true;
        self.modals.uploader_test_result = None;
        self.test_uploader.start_test_upload(
            self.rt.handle(),
            ctx.clone(),
            self.general.image_uploader.clone(),
            provider_override,
        );
    }

    pub(super) fn pick_image_to_upload(&self, tab_id: usize, conv_key: String) {
        self.spawn_optional(async move {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("Upload Image to Conversation")
                .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "bmp"])
                .pick_file()
                .await?;
            let path = picked.path();
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("image.png")
                .to_owned();
            let file = tokio::fs::read(path).await.map(|bytes| (name, bytes));
            Some(BgResult::UploadRead {
                tab_id,
                conv_key,
                file,
            })
        });
    }
}
