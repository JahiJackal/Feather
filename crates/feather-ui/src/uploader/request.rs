use super::sxcu::{
    build_form_urlencoded_body, build_multipart_body, build_request_url, expand_request_template,
    expand_response_url, json_value_to_string, ShareXBodyType, SxcuTemplateContext,
};
use super::{UploadEvent, UploadFile, UploadPhase};
use fchat_storage::ImageUploaderSettings;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

const CHUNK_SIZE: usize = 16 * 1024;

struct ResolvedRequest {
    method: reqwest::Method,
    url: String,
    headers: BTreeMap<String, String>,
    body_type: ShareXBodyType,
    fields: Vec<(String, String)>,
    file_form_name: String,
    raw_data: String,
    url_pattern: String,
}

fn resolve_provider_request(
    settings: &ImageUploaderSettings,
    tpl_ctx: &SxcuTemplateContext,
) -> Result<ResolvedRequest, String> {
    match settings.active_provider.as_str() {
        "catbox" => {
            let mut fields = vec![("reqtype".to_string(), "fileupload".to_string())];
            if !settings.catbox_userhash.trim().is_empty() {
                fields.push((
                    "userhash".to_string(),
                    settings.catbox_userhash.trim().to_string(),
                ));
            }
            Ok(ResolvedRequest {
                method: reqwest::Method::POST,
                url: "https://catbox.moe/user/api.php".into(),
                headers: BTreeMap::new(),
                body_type: ShareXBodyType::MultipartFormData,
                fields,
                file_form_name: "fileToUpload".into(),
                raw_data: String::new(),
                url_pattern: String::new(),
            })
        }
        "imgchest" => {
            let key = settings.imgchest_api_key.trim();
            if key.is_empty() {
                return Err("ImgChest API key is not configured in Settings -> Uploader.".into());
            }
            let mut headers = BTreeMap::new();
            headers.insert("Authorization".into(), format!("Bearer {key}"));
            Ok(ResolvedRequest {
                method: reqwest::Method::POST,
                url: "https://api.imgchest.com/v1/post".into(),
                headers,
                body_type: ShareXBodyType::MultipartFormData,
                fields: Vec::new(),
                file_form_name: "images[]".into(),
                raw_data: String::new(),
                url_pattern: "$json:data.images[0].link$".into(),
            })
        }
        other => {
            let name = other.strip_prefix("sharex:").unwrap_or(other);
            let cfg = settings
                .sharex_uploaders
                .iter()
                .find(|u| u.display_name().eq_ignore_ascii_case(name) || u.request_url == name)
                .ok_or_else(|| format!("Custom ShareX uploader '{name}' not found."))?;
            if cfg.request_url.trim().is_empty() {
                return Err(format!(
                    "Uploader '{}' has an empty RequestURL.",
                    cfg.display_name()
                ));
            }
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
            })
        }
    }
}

pub(super) async fn execute_upload(
    id: u64,
    file: UploadFile,
    settings: ImageUploaderSettings,
    bytes_sent: Arc<AtomicU64>,
    total_bytes: Arc<AtomicU64>,
    tx: mpsc::Sender<UploadEvent>,
    ctx: egui::Context,
) -> Result<String, String> {
    let (final_name, mime, payload_bytes) = file.prepare(&settings).await?;

    // 2. Resolve provider request & expand ShareX templates using the final filename
    let tpl_ctx = SxcuTemplateContext::new(&final_name, &mime);
    let req_spec = resolve_provider_request(&settings, &tpl_ctx)?;

    // 3. Build request body according to ShareX Body mode
    let (body_bytes, default_content_type): (Vec<u8>, Option<String>) = match req_spec.body_type {
        ShareXBodyType::MultipartFormData => {
            let boundary = format!("----FeatherUpload{}", uuid::Uuid::new_v4().simple());
            let multipart = build_multipart_body(
                &boundary,
                &req_spec.fields,
                &req_spec.file_form_name,
                &final_name,
                &mime,
                &payload_bytes,
            );
            drop(payload_bytes);
            (
                multipart,
                Some(format!("multipart/form-data; boundary={boundary}")),
            )
        }
        ShareXBodyType::Binary => (payload_bytes, Some(mime.clone())),
        ShareXBodyType::FormURLEncoded => (
            build_form_urlencoded_body(&req_spec.fields),
            Some("application/x-www-form-urlencoded".into()),
        ),
        ShareXBodyType::Json => {
            let bytes = if !req_spec.raw_data.is_empty() {
                req_spec.raw_data.into_bytes()
            } else {
                let map: serde_json::Map<String, serde_json::Value> = req_spec
                    .fields
                    .iter()
                    .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                    .collect();
                serde_json::to_vec(&map).unwrap_or_default()
            };
            (bytes, Some("application/json".into()))
        }
        ShareXBodyType::None => (Vec::new(), None),
    };

    let total_len = body_bytes.len() as u64;
    total_bytes.store(total_len, Ordering::Relaxed);
    bytes_sent.store(0, Ordering::Relaxed);

    let _ = tx.send(UploadEvent::Phase {
        id,
        phase: UploadPhase::Uploading,
    });
    ctx.request_repaint();

    // 4. Stream in 16 KiB chunks so the progress bar updates smoothly
    let offsets = (0..body_bytes.len()).step_by(CHUNK_SIZE);
    let sent_counter = Arc::clone(&bytes_sent);
    let ctx_stream = ctx.clone();
    let tx_stream = tx.clone();

    let stream = futures_util::stream::iter(offsets.map(move |start| {
        let end = (start + CHUNK_SIZE).min(body_bytes.len());
        let chunk = body_bytes[start..end].to_vec();
        sent_counter.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        if end == body_bytes.len() {
            let _ = tx_stream.send(UploadEvent::Phase {
                id,
                phase: UploadPhase::WaitingResponse,
            });
        }
        ctx_stream.request_repaint();
        Ok::<Vec<u8>, std::io::Error>(chunk)
    }));

    let client = reqwest::Client::builder()
        .user_agent(format!("Feather/{}", fchat_protocol::CLIENT_VERSION))
        .timeout(std::time::Duration::from_secs(
            if mime.starts_with("video/") { 900 } else { 60 },
        ))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let has_custom_content_type = req_spec
        .headers
        .keys()
        .any(|k| k.eq_ignore_ascii_case("content-type"));

    let mut req = client
        .request(req_spec.method, &req_spec.url)
        .header(reqwest::header::CONTENT_LENGTH, total_len);

    if !has_custom_content_type {
        if let Some(ct) = default_content_type {
            req = req.header(reqwest::header::CONTENT_TYPE, ct);
        }
    }

    for (k, v) in &req_spec.headers {
        req = req.header(k.as_str(), v.as_str());
    }

    let req = req.body(reqwest::Body::wrap_stream(stream));

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Upload request failed: {e}"))?;
    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read server response: {e}"))?;

    if !status.is_success() {
        let preview: String = text.trim().chars().take(180).collect();
        return Err(format!("HTTP {}: {}", status.as_u16(), preview));
    }

    expand_response_url(&req_spec.url_pattern, &text, &resp_headers, &tpl_ctx)
}
