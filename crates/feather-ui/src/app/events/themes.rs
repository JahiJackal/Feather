use super::BgResult;
use crate::app::FeatherApp;
use crate::theme::custom;
use fchat_storage::CustomTheme;
use rfd::AsyncFileDialog;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

impl FeatherApp {
    pub(super) fn import_theme(&self) {
        self.spawn_result(async {
            let file = AsyncFileDialog::new()
                .set_title("Import Feather theme")
                .add_filter("Feather theme", &["json"])
                .pick_file()
                .await;
            BgResult::ThemeImported(match file {
                Some(file) => Some(read_theme(file.path()).await),
                None => None,
            })
        });
    }

    pub(super) fn export_theme(&self) {
        let name = fchat_storage::safe_path_component(custom::active_name(&self.general));
        let contents = custom::export(&self.general);
        self.spawn_result(async move {
            let file = AsyncFileDialog::new()
                .set_title("Export Feather theme")
                .add_filter("Feather theme", &["json"])
                .set_file_name(format!("Feather - {name}.json"))
                .save_file()
                .await;
            BgResult::ThemeExported(match file {
                Some(file) => Some(write_theme(file.path(), contents).await),
                None => None,
            })
        });
    }
}

async fn read_theme(path: &Path) -> Result<CustomTheme, String> {
    const LIMIT: u64 = 64 * 1024;
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|e| format!("Could not open theme. {e}"))?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|e| format!("Could not read theme. {e}"))?;
    if bytes.len() as u64 > LIMIT {
        return Err("This file exceeds the 64 KB theme limit.".into());
    }
    custom::import(&bytes)
}

async fn write_theme(path: &Path, contents: Result<String, String>) -> Result<String, String> {
    let contents = contents?;
    let mut dest = path.to_owned();
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true);
    match path.extension() {
        None => {
            // The picker didn't check the suffixed filename for an existing file.
            dest.set_extension("json");
            options.create_new(true);
        }
        Some(ext) if ext.eq_ignore_ascii_case("json") => {
            options.create(true).truncate(true);
        }
        _ => return Err("Choose a file ending in .json.".into()),
    }
    let error = |e| format!("Could not save theme. {e}");
    let mut file = options.open(&dest).await.map_err(error)?;
    file.write_all(contents.as_bytes()).await.map_err(error)?;
    file.flush().await.map_err(error)?;
    Ok(format!("Saved theme to {}", dest.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn file_roundtrip_limits_input_and_protects_implicit_destinations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("theme");
        let json = custom::export(&Default::default()).unwrap();
        write_theme(&path, Ok(json.clone())).await.unwrap();
        assert!(write_theme(&path, Ok("replacement".into())).await.is_err());
        let saved = path.with_extension("json");
        assert_eq!(
            read_theme(&saved).await.unwrap(),
            custom::import(json.as_bytes()).unwrap()
        );
        tokio::fs::write(&saved, vec![0; 65_537]).await.unwrap();
        assert!(read_theme(&saved).await.unwrap_err().contains("64 KB"));
    }
}
