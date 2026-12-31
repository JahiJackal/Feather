use super::sxcu::{
    build_request_url, expand_request_template, json_value_to_string, ShareXBodyType,
    SxcuTemplateContext,
};
use fchat_storage::{ImageUploaderSettings, ShareXUploaderConfig};
use std::collections::BTreeMap;

pub(crate) const BUILT_INS: &[(&str, &str)] = &[
    ("catbox", "Catbox"),
    ("litterbox", "Litterbox"),
    ("imgchest", "ImgChest"),
    ("imgbb", "ImgBB"),
    ("chevereto", "Chevereto"),
    ("freeimage", "Freeimage.host"),
    ("pixeldrain", "Pixeldrain"),
    ("tmpfiles", "TmpFiles"),
    ("zipline", "Zipline"),
    ("bunny", "Bunny.net"),
    ("nextcloud", "Nextcloud"),
];

pub(crate) fn label(key: &str) -> &str {
    BUILT_INS
        .iter()
        .find(|(id, _)| *id == key)
        .map(|(_, name)| *name)
        .unwrap_or_else(|| key.strip_prefix("sharex:").unwrap_or(key))
}

pub(crate) fn choices(
    settings: &ImageUploaderSettings,
) -> impl Iterator<Item = (String, String)> + '_ {
    BUILT_INS
        .iter()
        .map(|&(id, label)| (id.to_owned(), label.to_owned()))
        .chain(settings.sharex_uploaders.iter().map(|cfg| {
            let name = cfg.display_name();
            (format!("sharex:{name}"), format!("ShareX: {name}"))
        }))
}

fn custom<'a>(
    settings: &'a ImageUploaderSettings,
    key: &str,
) -> Result<&'a ShareXUploaderConfig, String> {
    let name = key.strip_prefix("sharex:").unwrap_or(key);
    settings
        .sharex_uploaders
        .iter()
        .find(|u| u.display_name().eq_ignore_ascii_case(name) || u.request_url == name)
        .ok_or_else(|| "Custom ShareX uploader not found.".into())
}

pub(crate) fn validate_provider(settings: &ImageUploaderSettings) -> Result<(), String> {
    validate_for(settings, &settings.active_provider)
}

pub(crate) fn validate_for(settings: &ImageUploaderSettings, key: &str) -> Result<(), String> {
    let missing_key = || format!("Set the {} API key in Settings → Uploader.", label(key));
    match key {
        "catbox" => {}
        "litterbox" => {
            if !matches!(settings.litterbox_hours, 1 | 12 | 24 | 72) {
                return Err("Choose a Litterbox expiration of 1, 12, 24 or 72 hours.".into());
            }
        }
        "imgchest" => {
            if settings.imgchest_api_key.trim().is_empty() {
                return Err(missing_key());
            }
        }
        "imgbb" => {
            if settings.imgbb_api_key.trim().is_empty() {
                return Err(missing_key());
            }
            if !matches!(settings.imgbb_expiration_seconds, 0 | 60..=15_552_000) {
                return Err("Choose an ImgBB expiration between 1 minute and 180 days.".into());
            }
        }
        "freeimage" if settings.freeimage_api_key.trim().is_empty() => return Err(missing_key()),
        "pixeldrain" if settings.pixeldrain_api_key.trim().is_empty() => return Err(missing_key()),
        "freeimage" | "pixeldrain" => {}
        "tmpfiles" => {
            if !(60..=172800).contains(&settings.tmpfiles_seconds) {
                return Err("Choose a TmpFiles expiration from 1 minute to 48 hours.".into());
            }
        }
        "zipline" | "bunny" | "nextcloud" => servers::validate(settings, key)?,
        "chevereto" => {
            let url = reqwest::Url::parse(settings.chevereto_upload_url.trim());
            if !url.is_ok_and(|url| {
                url.scheme() == "https"
                    && url.host().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
            }) {
                return Err("Enter the full HTTPS upload URL for your Chevereto server.".into());
            }
            if settings.chevereto_api_key.trim().is_empty() {
                return Err(missing_key());
            }
        }
        _ => {
            if custom(settings, key)?.request_url.trim().is_empty() {
                return Err("The ShareX uploader has an empty RequestURL.".into());
            }
        }
    }
    Ok(())
}

pub(super) struct ResolvedRequest {
    pub(super) method: reqwest::Method,
    pub(super) url: String,
    pub(super) headers: BTreeMap<String, String>,
    pub(super) body_type: ShareXBodyType,
    pub(super) fields: Vec<(String, String)>,
    pub(super) file_form_name: String,
    pub(super) raw_data: String,
    pub(super) url_pattern: String,
    pub(super) error_pattern: String,
    pub(super) deletion_pattern: String,
}

mod servers;
pub(super) use servers::share_nextcloud;

impl ResolvedRequest {
    fn binary(url: String, url_pattern: String) -> Self {
        Self {
            url,
            url_pattern,
            method: reqwest::Method::PUT,
            body_type: ShareXBodyType::Binary,
            ..Self::multipart("", "", "")
        }
    }

    fn multipart(url: &str, file_field: &str, pattern: &str) -> Self {
        Self {
            method: reqwest::Method::POST,
            url: url.into(),
            headers: BTreeMap::new(),
            body_type: ShareXBodyType::MultipartFormData,
            fields: Vec::new(),
            file_form_name: file_field.into(),
            raw_data: String::new(),
            url_pattern: pattern.into(),
            error_pattern: String::new(),
            deletion_pattern: String::new(),
        }
    }
}

pub(super) fn resolve_provider_request(
    settings: &ImageUploaderSettings,
    tpl_ctx: &SxcuTemplateContext,
) -> Result<ResolvedRequest, String> {
    validate_provider(settings)?;
    match settings.active_provider.as_str() {
        "catbox" => {
            let mut req =
                ResolvedRequest::multipart("https://catbox.moe/user/api.php", "fileToUpload", "");
            req.fields.push(("reqtype".into(), "fileupload".into()));
            let hash = settings.catbox_userhash.trim();
            if !hash.is_empty() {
                req.fields.push(("userhash".into(), hash.into()));
            }
            Ok(req)
        }
        "litterbox" => {
            let mut req = ResolvedRequest::multipart(
                "https://litterbox.catbox.moe/resources/internals/api.php",
                "fileToUpload",
                "",
            );
            req.fields.push(("reqtype".into(), "fileupload".into()));
            req.fields
                .push(("time".into(), format!("{}h", settings.litterbox_hours)));
            Ok(req)
        }
        "imgchest" => {
            let mut req = ResolvedRequest::multipart(
                "https://api.imgchest.com/v1/post",
                "images[]",
                "{json:data.images[0].link}",
            );
            req.headers.insert(
                "Authorization".into(),
                format!("Bearer {}", settings.imgchest_api_key.trim()),
            );
            Ok(req)
        }
        "imgbb" => {
            let pattern = if settings.imgbb_viewer_link {
                "{json:data.url_viewer}"
            } else {
                "{json:data.url}"
            };
            let mut req =
                ResolvedRequest::multipart("https://api.imgbb.com/1/upload", "image", pattern);
            req.fields
                .push(("key".into(), settings.imgbb_api_key.trim().into()));
            if settings.imgbb_expiration_seconds != 0 {
                req.fields.push((
                    "expiration".into(),
                    settings.imgbb_expiration_seconds.to_string(),
                ));
            }
            req.error_pattern = "{json:error.message}".into();
            req.deletion_pattern = "{json:data.delete_url}".into();
            Ok(req)
        }
        "freeimage" | "chevereto" => {
            let (url, key, viewer) = if settings.active_provider == "freeimage" {
                (
                    "https://freeimage.host/api/1/upload",
                    settings.freeimage_api_key.trim(),
                    settings.freeimage_viewer_link,
                )
            } else {
                (
                    settings.chevereto_upload_url.trim(),
                    settings.chevereto_api_key.trim(),
                    settings.chevereto_viewer_link,
                )
            };
            let pattern = if viewer {
                "{json:image.url_viewer}"
            } else {
                "{json:image.url}"
            };
            let mut req = ResolvedRequest::multipart(url, "source", pattern);
            req.fields.push(("key".into(), key.into()));
            req.fields.push(("format".into(), "json".into()));
            req.error_pattern = "{json:error.message}".into();
            req.deletion_pattern = "{json:image.delete_url}".into();
            Ok(req)
        }
        "tmpfiles" => {
            let mut req = ResolvedRequest::multipart(
                "https://tmpfiles.org/api/v1/upload",
                "file",
                "{json:data.url}",
            );
            req.fields
                .push(("expire".into(), settings.tmpfiles_seconds.to_string()));
            Ok(req)
        }
        "pixeldrain" => {
            let mut req = ResolvedRequest::binary(
                build_request_url(
                    "https://pixeldrain.com/api/file/{filename}",
                    &BTreeMap::new(),
                    tpl_ctx,
                ),
                "https://pixeldrain.com/u/{json:id}".into(),
            );
            req.headers.insert(
                "Authorization".into(),
                format!("Bearer {}", settings.pixeldrain_api_key.trim()),
            );
            req.error_pattern = "{json:message}".into();
            Ok(req)
        }
        "zipline" | "bunny" | "nextcloud" => servers::resolve(settings, tpl_ctx),
        _ => {
            let cfg = custom(settings, &settings.active_provider)?;
            let method =
                reqwest::Method::from_bytes(cfg.request_method.trim().to_uppercase().as_bytes())
                    .unwrap_or(reqwest::Method::POST);
            let body_type = ShareXBodyType::from_config(&cfg.body, &method, &cfg.headers);
            let url = build_request_url(&cfg.request_url, &cfg.parameters, tpl_ctx);
            let headers = cfg
                .headers
                .iter()
                .map(|(k, v)| (k.clone(), expand_request_template(v, tpl_ctx, false)))
                .collect();
            let fields = cfg
                .arguments
                .iter()
                .map(|(k, v)| {
                    let s = json_value_to_string(v);
                    (k.clone(), expand_request_template(&s, tpl_ctx, false))
                })
                .collect();
            let file_form_name = if cfg.file_form_name.trim().is_empty() {
                "fileToUpload".to_string()
            } else {
                cfg.file_form_name.clone()
            };
            let raw_data = if cfg.data.is_empty() {
                String::new()
            } else {
                expand_request_template(&cfg.data, tpl_ctx, false)
            };
            Ok(ResolvedRequest {
                method,
                url,
                headers,
                body_type,
                fields,
                file_form_name,
                raw_data,
                url_pattern: cfg.url_pattern.clone(),
                error_pattern: cfg.error_message.clone(),
                deletion_pattern: cfg.deletion_url.clone(),
            })
        }
    }
}

#[cfg(test)]
mod tests;
