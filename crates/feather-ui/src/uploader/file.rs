use super::image_prep::optimize_image_bytes;
use fchat_storage::ImageUploaderSettings;
use std::path::{Path, PathBuf};

pub const IMAGES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];
pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "mp4", "webm"];

pub fn video_mime(name: &str) -> Option<&'static str> {
    match Path::new(name)
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        _ => None,
    }
}

/// Only the upload copy gets a new name, after any image format conversion.
pub(super) fn random_filename(filename: &str) -> String {
    let mut name = uuid::Uuid::new_v4().simple().to_string();
    if let Some(ext) = Path::new(filename).extension().and_then(|s| s.to_str()) {
        name.push('.');
        name.push_str(ext);
    }
    name
}

pub enum UploadFile {
    Path(PathBuf),
    Bytes(String, Vec<u8>),
}

impl UploadFile {
    pub fn from_drop(file: egui::DroppedFile) -> Option<Self> {
        let source = if let Some(bytes) = file.bytes {
            let name = if !file.name.is_empty() {
                file.name
            } else if let Some(name) = file.path.as_deref().and_then(Path::file_name) {
                name.to_string_lossy().into_owned()
            } else {
                match file.mime.as_str() {
                    "image/webp" => "dropped.webp",
                    "image/gif" => "dropped.gif",
                    "image/jpeg" => "dropped.jpg",
                    "image/bmp" => "dropped.bmp",
                    "video/mp4" => "dropped.mp4",
                    "video/webm" => "dropped.webm",
                    _ => "dropped.png",
                }
                .into()
            };
            Self::Bytes(name, bytes.to_vec())
        } else {
            Self::Path(file.path?)
        };
        let name = source.name();
        let ext = Path::new(&name).extension()?.to_str()?;
        EXTENSIONS
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
            .then_some(source)
    }

    pub fn name(&self) -> String {
        match self {
            Self::Path(path) => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            Self::Bytes(name, _) => name.clone(),
        }
    }

    async fn read(self) -> Result<Vec<u8>, String> {
        match self {
            Self::Path(path) => tokio::fs::read(path)
                .await
                .map_err(|err| format!("Could not read file: {err}")),
            Self::Bytes(_, bytes) => Ok(bytes),
        }
    }

    pub(super) async fn prepare(
        self,
        settings: &ImageUploaderSettings,
    ) -> Result<(String, String, Vec<u8>), String> {
        let filename = self.name();
        if let Some(mime) = video_mime(&filename) {
            if !settings.supports_video() {
                return Err("This Uploader is set to not support video. You can change this in settings if you think this is wrong.".into());
            }
            return Ok((filename, mime.into(), self.read().await?));
        }
        let bytes = self.read().await?;
        let settings = settings.clone();
        tokio::task::spawn_blocking(move || optimize_image_bytes(&filename, bytes, &settings))
            .await
            .map_err(|e| format!("Image optimization failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_names_keep_only_the_final_extension() {
        for ext in ["jpg", "MP4", "webm"] {
            let original = format!("private.photo.{ext}");
            let name = random_filename(&original);
            assert!(uuid::Uuid::parse_str(name.strip_suffix(&format!(".{ext}")).unwrap()).is_ok());
            assert_ne!(name, random_filename(&original));
        }
    }

    #[test]
    fn disabled_video_is_rejected_before_reading_the_file() {
        let mut settings = ImageUploaderSettings::default();
        settings.video_support.insert("catbox".into(), false);
        for name in ["clip.Mp4", "clip.WEBM"] {
            let file = UploadFile::from_drop(egui::DroppedFile {
                path: Some(name.into()),
                ..Default::default()
            })
            .unwrap();
            let result = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap()
                .block_on(file.prepare(&settings));
            assert_eq!(result.unwrap_err(), "This Uploader is set to not support video. You can change this in settings if you think this is wrong.");
        }
    }

    #[test]
    fn videos_keep_original_bytes_and_mime_even_with_optimization_enabled() {
        let settings = ImageUploaderSettings::default();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        // A decodable PNG would be re-encoded if the image optimizer ran.
        let bytes = super::super::image_prep::generate_test_png();
        for (name, mime) in [("clip.MP4", "video/mp4"), ("clip.webm", "video/webm")] {
            let file = UploadFile::from_drop(egui::DroppedFile {
                name: name.into(),
                bytes: Some(bytes.clone().into()),
                ..Default::default()
            })
            .unwrap();
            let prepared = rt.block_on(file.prepare(&settings)).unwrap();
            assert_eq!(prepared, (name.into(), mime.into(), bytes.clone()));
        }
    }
}
