use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShareXUploaderConfig {
    #[serde(rename = "Name", alias = "name")]
    pub name: String,
    #[serde(rename = "RequestMethod", alias = "request_method")]
    pub request_method: String,
    #[serde(rename = "RequestURL", alias = "request_url")]
    pub request_url: String,
    #[serde(rename = "Headers", alias = "headers")]
    pub headers: BTreeMap<String, String>,
    #[serde(rename = "Parameters", alias = "parameters")]
    pub parameters: BTreeMap<String, serde_json::Value>,
    #[serde(rename = "Body", alias = "body")]
    pub body: String,
    #[serde(rename = "Arguments", alias = "arguments")]
    pub arguments: BTreeMap<String, serde_json::Value>,
    #[serde(rename = "FileFormName", alias = "file_form_name")]
    pub file_form_name: String,
    #[serde(rename = "Data", alias = "data")]
    pub data: String,
    #[serde(rename = "URL", alias = "url")]
    pub url_pattern: String,
    #[serde(rename = "ErrorMessage", alias = "error_message")]
    pub error_message: String,
}

impl Default for ShareXUploaderConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            request_method: "POST".into(),
            request_url: String::new(),
            headers: BTreeMap::new(),
            parameters: BTreeMap::new(),
            body: String::new(),
            arguments: BTreeMap::new(),
            file_form_name: "fileToUpload".into(),
            data: String::new(),
            url_pattern: String::new(),
            error_message: String::new(),
        }
    }
}

impl ShareXUploaderConfig {
    pub fn display_name(&self) -> String {
        if !self.name.trim().is_empty() {
            self.name.trim().to_string()
        } else if !self.request_url.trim().is_empty() {
            self.request_url.trim().to_string()
        } else {
            "Unnamed Uploader".to_string()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageUploaderSettings {
    pub enabled: bool,
    /// Active provider key: `"catbox"`, `"imgchest"`, or `"sharex:<Name>"`.
    pub active_provider: String,
    pub video_support: BTreeMap<String, bool>,
    pub catbox_userhash: String,
    pub imgchest_api_key: String,
    pub sharex_uploaders: Vec<ShareXUploaderConfig>,
    pub optimize_images: bool,
    pub max_dimension: u32,
    pub jpeg_quality: u8,
    pub wrap_in_url_tag: bool,
}

impl Default for ImageUploaderSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            active_provider: "catbox".into(),
            video_support: BTreeMap::new(),
            catbox_userhash: String::new(),
            imgchest_api_key: String::new(),
            sharex_uploaders: Vec::new(),
            optimize_images: true,
            max_dimension: 2000,
            jpeg_quality: 92,
            wrap_in_url_tag: true,
        }
    }
}

impl ImageUploaderSettings {
    pub fn supports_video(&self) -> bool {
        self.video_support
            .get(&self.active_provider)
            .copied()
            .unwrap_or(self.active_provider == "catbox")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_defaults_and_overrides_are_per_provider() {
        let mut up: ImageUploaderSettings =
            serde_json::from_str(r#"{"active_provider":"catbox"}"#).unwrap();
        assert!(up.supports_video());
        up.video_support.insert("catbox".into(), false);
        up.active_provider = "sharex:First".into();
        assert!(!up.supports_video());
        up.video_support.insert(up.active_provider.clone(), true);
        let mut saved: ImageUploaderSettings =
            serde_json::from_str(&serde_json::to_string(&up).unwrap()).unwrap();
        assert!(saved.supports_video());
        for key in ["catbox", "sharex:Second", "imgchest"] {
            saved.active_provider = key.into();
            assert!(!saved.supports_video());
        }
    }
}
