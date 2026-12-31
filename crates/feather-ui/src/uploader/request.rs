use super::providers::{resolve_provider_request, share_nextcloud};
use super::response::{expand_response_url, resolve_response};
use super::sxcu::{
    build_form_urlencoded_body, build_multipart_body, ShareXBodyType, SxcuTemplateContext,
};
use super::{UploadEvent, UploadFile, UploadPhase};
use fchat_storage::ImageUploaderSettings;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

const CHUNK_SIZE: usize = 16 * 1024;

pub(super) struct Uploaded {
    pub url: String,
    pub deletion_url: Option<String>,
}

pub(super) async fn execute_upload(
    id: u64,
    file: UploadFile,
    settings: ImageUploaderSettings,
    bytes_sent: Arc<AtomicU64>,
    total_bytes: Arc<AtomicU64>,
    tx: mpsc::Sender<UploadEvent>,
    ctx: egui::Context,
) -> Result<Uploaded, String> {
    let (mut final_name, mime, payload_bytes) = file.prepare(&settings).await?;
    if settings.active_provider == "tmpfiles" && payload_bytes.len() > 100 * 1024 * 1024 {
        return Err("TmpFiles accepts files up to 100 MB.".into());
    }
    if settings.randomize_filename {
        final_name = super::file::random_filename(&final_name);
    }

    let _ = tx.send(UploadEvent::Prepared {
        id,
        filename: final_name.clone(),
    });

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

    let mut client = reqwest::Client::builder();
    // Built-in destinations must never forward custom secrets (e.g. AccessKey)
    // or auto-share a redirect target. Preserve existing ShareX redirect behavior.
    if super::BUILT_INS
        .iter()
        .any(|&(key, _)| key == settings.active_provider)
    {
        client = client.redirect(reqwest::redirect::Policy::none());
    }
    let client = client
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

    let nextcloud = settings.active_provider == "nextcloud";
    if nextcloud {
        req = req.basic_auth(
            settings.nextcloud_user.trim(),
            Some(settings.nextcloud_app_password.trim()),
        );
    }
    let req = req.body(reqwest::Body::wrap_stream(stream));

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Upload request failed: {}", e.without_url()))?;
    let sharing = nextcloud && resp.status().is_success();
    let resp = if sharing {
        share_nextcloud(&client, &settings, &tpl_ctx)
            .await
            .map_err(|e| format!("File saved to Nextcloud, but sharing failed: {e}"))?
    } else {
        resp
    };
    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read server response: {}", e.without_url()))?;

    let url = resolve_response(
        status,
        &req_spec.url_pattern,
        &req_spec.error_pattern,
        &text,
        &resp_headers,
        &tpl_ctx,
    )
    .map_err(|e| {
        if sharing {
            format!("File saved to Nextcloud, but sharing failed: {e}")
        } else {
            e
        }
    })?;
    let deletion_url = deletion_link(
        &req_spec.deletion_pattern,
        &text,
        &resp_headers,
        &tpl_ctx,
        &url,
    );
    Ok(Uploaded { url, deletion_url })
}

fn deletion_link(
    pattern: &str,
    text: &str,
    headers: &reqwest::header::HeaderMap,
    ctx: &SxcuTemplateContext,
    public_url: &str,
) -> Option<String> {
    if pattern.trim().is_empty() {
        None
    } else {
        expand_response_url(pattern, text, headers, ctx)
            .ok()
            .filter(|link| link.starts_with("https://") && link != public_url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_deletion_link_must_be_separate_and_https() {
        let cfg = super::super::parse_sxcu(
            r#"{
            "RequestURL":"https://example.org/upload",
            "URL":"{json:url}", "DeletionURL":"{json:delete_url}"
        }"#,
        )
        .unwrap();
        let settings = ImageUploaderSettings {
            active_provider: format!("sharex:{}", cfg.display_name()),
            sharex_uploaders: vec![cfg],
            ..Default::default()
        };
        let ctx = SxcuTemplateContext::new("file.png", "image/png");
        let req = resolve_provider_request(&settings, &ctx).unwrap();
        let extract = |text| {
            deletion_link(
                &req.deletion_pattern,
                text,
                &Default::default(),
                &ctx,
                "https://example.org/view",
            )
        };
        assert_eq!(
            extract(r#"{"delete_url":"https://example.org/remove"}"#).as_deref(),
            Some("https://example.org/remove")
        );
        for text in [
            "{}",
            r#"{"delete_url":"file:///tmp/image"}"#,
            r#"{"delete_url":"http://example.org/delete"}"#,
            r#"{"delete_url":"https://example.org/view"}"#,
        ] {
            assert_eq!(extract(text), None);
        }
    }
}
