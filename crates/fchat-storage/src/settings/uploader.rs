use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
    #[serde(rename = "DeletionURL", alias = "deletion_url")]
    pub deletion_url: String,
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
            deletion_url: String::new(),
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
    /// Built-in provider key or `"sharex:<Name>"`.
    pub active_provider: String,
    /// None keeps older installations using the image provider for both.
    pub video_provider: Option<String>,
    pub video_support: BTreeMap<String, bool>,
    pub catbox_userhash: String,
    pub litterbox_hours: u8,
    pub imgchest_api_key: String,
    pub imgbb_api_key: String,
    /// Zero omits the expiration parameter.
    pub imgbb_expiration_seconds: u32,
    pub imgbb_viewer_link: bool,
    pub chevereto_upload_url: String,
    pub chevereto_api_key: String,
    pub chevereto_viewer_link: bool,
    pub freeimage_api_key: String,
    pub freeimage_viewer_link: bool,
    pub pixeldrain_api_key: String,
    pub tmpfiles_seconds: u32,
    pub zipline_url: String,
    pub zipline_token: String,
    pub zipline_hours: u32,
    pub zipline_max_views: u32,
    pub zipline_password: String,
    pub bunny_region: String,
    pub bunny_zone: String,
    pub bunny_access_key: String,
    pub bunny_cdn_url: String,
    pub nextcloud_url: String,
    pub nextcloud_user: String,
    pub nextcloud_app_password: String,
    pub nextcloud_folder: String,
    pub nextcloud_share_password: String,
    pub nextcloud_expire_days: u32,
    pub sharex_uploaders: Vec<ShareXUploaderConfig>,
    pub randomize_filename: bool,
    pub optimize_images: bool,
    pub prefer_webp: bool,
    pub webp_quality: u8,
    pub webp_only_if_smaller: bool,
    pub webp_disabled_hosts: BTreeSet<String>,
    pub max_dimension: u32,
    pub jpeg_quality: u8,
    pub wrap_in_url_tag: bool,
}

impl Default for ImageUploaderSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            active_provider: "catbox".into(),
            video_provider: None,
            video_support: BTreeMap::new(),
            catbox_userhash: String::new(),
            litterbox_hours: 24,
            imgchest_api_key: String::new(),
            imgbb_api_key: String::new(),
            imgbb_expiration_seconds: 0,
            imgbb_viewer_link: false,
            chevereto_upload_url: String::new(),
            chevereto_api_key: String::new(),
            chevereto_viewer_link: false,
            freeimage_api_key: String::new(),
            freeimage_viewer_link: false,
            pixeldrain_api_key: String::new(),
            tmpfiles_seconds: 3600,
            zipline_url: String::new(),
            zipline_token: String::new(),
            zipline_hours: 0,
            zipline_max_views: 0,
            zipline_password: String::new(),
            bunny_region: String::new(),
            bunny_zone: String::new(),
            bunny_access_key: String::new(),
            bunny_cdn_url: String::new(),
            nextcloud_url: String::new(),
            nextcloud_user: String::new(),
            nextcloud_app_password: String::new(),
            nextcloud_folder: String::new(),
            nextcloud_share_password: String::new(),
            nextcloud_expire_days: 0,
            sharex_uploaders: Vec::new(),
            randomize_filename: false,
            optimize_images: true,
            prefer_webp: true,
            webp_quality: 90,
            webp_only_if_smaller: false,
            webp_disabled_hosts: BTreeSet::new(),
            max_dimension: 2000,
            jpeg_quality: 92,
            wrap_in_url_tag: true,
        }
    }
}

impl ImageUploaderSettings {
    pub fn use_webp_for(&self, key: &str) -> bool {
        self.optimize_images && self.prefer_webp && !self.webp_disabled_hosts.contains(key)
    }

    pub fn supports_video(&self) -> bool {
        self.supports_video_for(&self.active_provider)
    }

    pub fn supports_video_for(&self, key: &str) -> bool {
        self.video_support.get(key).copied().unwrap_or(matches!(
            key,
            "catbox" | "litterbox" | "pixeldrain" | "tmpfiles" | "zipline" | "bunny" | "nextcloud"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_provider_options_default_safely_and_round_trip() {
        let mut up: ImageUploaderSettings =
            serde_json::from_str(r#"{"active_provider":"imgchest","imgchest_api_key":"old"}"#)
                .unwrap();
        assert_eq!(up.active_provider, "imgchest");
        assert_eq!(up.imgchest_api_key, "old");
        assert!(!up.randomize_filename);
        assert_eq!(up.video_provider, None);
        assert_eq!(up.tmpfiles_seconds, 3600);
        up.video_provider = Some("pixeldrain".into());
        up.zipline_max_views = 3;
        up.nextcloud_folder = "Shared".into();
        assert_eq!(up.litterbox_hours, 24);
        assert_eq!(up.imgbb_expiration_seconds, 0);
        up.active_provider = "litterbox".into();
        assert!(up.supports_video());
        up.litterbox_hours = 72;
        up.randomize_filename = true;
        up.imgbb_api_key = "test".into();
        up.imgbb_expiration_seconds = 3600;
        up.imgbb_viewer_link = true;
        up.chevereto_upload_url = "https://example.org/api/1/upload".into();
        up.chevereto_api_key = "other".into();
        let saved: ImageUploaderSettings =
            serde_json::from_str(&serde_json::to_string(&up).unwrap()).unwrap();
        assert_eq!(saved, up);
    }

    #[test]
    fn webp_defaults_and_provider_exceptions_survive_settings_round_trip() {
        let mut up: ImageUploaderSettings =
            serde_json::from_str(r#"{"optimize_images":true}"#).unwrap();
        assert!(up.use_webp_for("catbox"));
        assert_eq!(up.webp_quality, 90);
        up.webp_disabled_hosts.insert("sharex:Example".into());
        up.webp_quality = 100;
        up.webp_only_if_smaller = true;
        let mut saved: ImageUploaderSettings =
            serde_json::from_str(&serde_json::to_string(&up).unwrap()).unwrap();
        assert_eq!(saved, up);
        assert!(!saved.use_webp_for("sharex:Example"));
        assert!(saved.use_webp_for("litterbox"));
        saved.prefer_webp = false;
        assert!(!saved.use_webp_for("catbox"));
        let old: ImageUploaderSettings =
            serde_json::from_str(r#"{"optimize_images":false}"#).unwrap();
        assert!(!old.use_webp_for("catbox"));
    }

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
