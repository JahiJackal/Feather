use super::*;
use crate::uploader::{is_uploader_configured, response::resolve_response};
use reqwest::{header::HeaderMap, StatusCode};

fn resolve(settings: &ImageUploaderSettings) -> ResolvedRequest {
    resolve_provider_request(settings, &SxcuTemplateContext::new("test.png", "image/png")).unwrap()
}

fn response(req: &ResolvedRequest, text: &str) -> String {
    resolve_response(
        StatusCode::OK,
        &req.url_pattern,
        &req.error_pattern,
        text,
        &HeaderMap::new(),
        &SxcuTemplateContext::new("test.png", "image/png"),
    )
    .unwrap()
}

#[test]
fn built_in_readiness_and_labels_match_settings() {
    for &(id, label) in BUILT_INS {
        let mut up = ImageUploaderSettings {
            active_provider: id.into(),
            ..Default::default()
        };
        assert_eq!(super::label(id), label);
        assert_eq!(
            is_uploader_configured(&up),
            matches!(id, "catbox" | "litterbox" | "tmpfiles")
        );
        up.freeimage_api_key = "example".into();
        up.pixeldrain_api_key = "example".into();
        up.zipline_url = "https://zip.example".into();
        up.zipline_token = "example".into();
        up.bunny_zone = "files".into();
        up.bunny_cdn_url = "https://cdn.example".into();
        up.bunny_access_key = "example".into();
        up.nextcloud_url = "https://cloud.example".into();
        up.nextcloud_user = "alex".into();
        up.nextcloud_app_password = "example".into();
        up.imgbb_api_key = "example".into();
        up.imgchest_api_key = "example".into();
        up.chevereto_upload_url = "https://example.org/api/1/upload".into();
        up.chevereto_api_key = "example".into();
        assert!(is_uploader_configured(&up));
        let binary = matches!(id, "pixeldrain" | "bunny" | "nextcloud");
        assert_eq!(resolve(&up).body_type == ShareXBodyType::Binary, binary);
        up.enabled = false;
        assert!(!is_uploader_configured(&up));
    }
}

#[test]
fn litterbox_sends_expiration_without_catbox_credentials() {
    let mut up = ImageUploaderSettings {
        catbox_userhash: "private".into(),
        ..Default::default()
    };
    assert!(resolve(&up)
        .fields
        .contains(&("userhash".into(), "private".into())));
    up.active_provider = "litterbox".into();
    for hours in [1, 12, 24, 72] {
        up.litterbox_hours = hours;
        let req = resolve(&up);
        assert_eq!(
            req.url,
            "https://litterbox.catbox.moe/resources/internals/api.php"
        );
        assert_eq!(req.file_form_name, "fileToUpload");
        assert_eq!(
            req.fields,
            [
                ("reqtype".into(), "fileupload".into()),
                ("time".into(), format!("{hours}h"))
            ]
        );
        assert!(req.headers.is_empty());
        assert_eq!(
            response(&req, "https://example.org/tmp.png\n"),
            "https://example.org/tmp.png"
        );
    }
    up.litterbox_hours = 6;
    assert!(validate_provider(&up).is_err());
}

#[test]
fn imgbb_expiration_is_optional_and_links_are_selectable() {
    let mut up = ImageUploaderSettings {
        active_provider: "imgbb".into(),
        imgbb_api_key: " example ".into(),
        ..Default::default()
    };
    let text = r#"{"data":{"url":"https://cdn.example/file.png","url_viewer":"https://example/view","delete_url":"https://example/private"}}"#;
    let req = resolve(&up);
    assert_eq!(req.url, "https://api.imgbb.com/1/upload");
    assert_eq!(req.file_form_name, "image");
    assert_eq!(req.fields, [("key".into(), "example".into())]);
    assert_eq!(response(&req, text), "https://cdn.example/file.png");
    up.imgbb_viewer_link = true;
    up.imgbb_expiration_seconds = 3600;
    let req = resolve(&up);
    assert!(req.fields.contains(&("expiration".into(), "3600".into())));
    assert_eq!(response(&req, text), "https://example/view");
    up.imgbb_expiration_seconds = 1;
    assert!(validate_provider(&up).is_err());
}

#[test]
fn chevereto_requires_https_and_only_uses_its_own_key() {
    let mut up = ImageUploaderSettings {
        active_provider: "chevereto".into(),
        chevereto_api_key: "test".into(),
        imgbb_api_key: "other".into(),
        ..Default::default()
    };
    for url in [
        "http://example.org/api/1/upload",
        "https://user:pass@example.org",
        "invalid",
    ] {
        up.chevereto_upload_url = url.into();
        assert!(!is_uploader_configured(&up));
    }
    up.chevereto_upload_url = "https://example.org/api/1/upload".into();
    let req = resolve(&up);
    assert_eq!(req.url, up.chevereto_upload_url);
    assert_eq!(req.file_form_name, "source");
    assert_eq!(
        req.fields,
        [
            ("key".into(), "test".into()),
            ("format".into(), "json".into())
        ]
    );
    let text = r#"{"image":{"url":"https://example/file","url_viewer":"https://example/view"}}"#;
    assert_eq!(response(&req, text), "https://example/file");
    up.chevereto_viewer_link = true;
    assert_eq!(response(&resolve(&up), text), "https://example/view");
}

#[test]
fn unnamed_sharex_uploader_matches_its_display_name() {
    let cfg = crate::uploader::parse_sxcu(
        r#"{
            "RequestURL":"https://example.org/upload","URL":"{regex:https://[^ ]+}",
            "ErrorMessage":"{json:error}"
        }"#,
    )
    .unwrap();
    let up = ImageUploaderSettings {
        active_provider: format!("sharex:{}", cfg.display_name()),
        sharex_uploaders: vec![cfg],
        ..Default::default()
    };
    assert!(is_uploader_configured(&up));
    let req = resolve(&up);
    assert_eq!(req.error_pattern, "{json:error}");
    assert_eq!(
        response(&req, "file https://example/file done"),
        "https://example/file"
    );
}

#[test]
fn file_hosts_use_their_own_credentials_and_return_public_links() {
    let mut up = ImageUploaderSettings {
        active_provider: "tmpfiles".into(),
        tmpfiles_seconds: 600,
        pixeldrain_api_key: "file-key".into(),
        freeimage_api_key: "image-key".into(),
        ..Default::default()
    };
    let req = resolve(&up);
    assert_eq!(req.file_form_name, "file");
    assert!(req.headers.is_empty());
    assert_eq!(req.fields, [("expire".into(), "600".into())]);
    assert_eq!(
        response(
            &req,
            r#"{"data":{"url":"https://tmpfiles.org/1/test.png"}}"#
        ),
        "https://tmpfiles.org/1/test.png"
    );
    up.active_provider = "pixeldrain".into();
    let ctx = SxcuTemplateContext::new("a #1.webm", "video/webm");
    let req = resolve_provider_request(&up, &ctx).unwrap();
    assert_eq!(req.method, reqwest::Method::PUT);
    assert_eq!(req.url, "https://pixeldrain.com/api/file/a%20%231.webm");
    assert_eq!(req.headers["Authorization"], "Bearer file-key");
    assert_eq!(
        response(&req, r#"{"id":"abc"}"#),
        "https://pixeldrain.com/u/abc"
    );
    up.active_provider = "freeimage".into();
    let req = resolve(&up);
    assert_eq!(req.file_form_name, "source");
    assert!(req.fields.contains(&("key".into(), "image-key".into())));
    assert!(req.headers.is_empty());
    let text =
        r#"{"image":{"url":"https://example.org/pic","url_viewer":"https://example.org/page"}}"#;
    assert_eq!(response(&req, text), "https://example.org/pic");
    up.freeimage_viewer_link = true;
    assert_eq!(response(&resolve(&up), text), "https://example.org/page");
}

#[test]
fn zipline_options_and_bunny_remote_paths() {
    let mut up = ImageUploaderSettings {
        active_provider: "zipline".into(),
        zipline_token: "token".into(),
        zipline_url: "https://files.example.org/".into(),
        bunny_zone: "myzone".into(),
        bunny_region: "br".into(),
        bunny_access_key: "storage-key".into(),
        bunny_cdn_url: "https://cdn.example.org/".into(),
        ..Default::default()
    };
    assert_eq!(resolve(&up).headers.len(), 1);
    up.zipline_password = "private".into();
    up.zipline_hours = 24;
    up.zipline_max_views = 3;
    let req = resolve(&up);
    assert_eq!(req.url, "https://files.example.org/api/upload");
    assert_eq!(req.headers["Authorization"], "token");
    assert_eq!(req.headers["X-Zipline-Deletes-At"], "24h");
    assert_eq!(req.headers["X-Zipline-Max-Views"], "3");
    assert_eq!(req.headers["X-Zipline-Password"], "private");
    assert_eq!(
        response(
            &req,
            r#"{"files":[{"url":"https://files.example.org/u/a"}]}"#
        ),
        "https://files.example.org/u/a"
    );
    up.active_provider = "bunny".into();
    let ctx = SxcuTemplateContext::new("photo #2.png", "image/png");
    let req = resolve_provider_request(&up, &ctx).unwrap();
    let path = format!("{}-photo%20%232.png", ctx.uuid);
    assert_eq!(
        req.url,
        format!("https://br.storage.bunnycdn.com/myzone/{path}")
    );
    assert_eq!(req.headers["AccessKey"], "storage-key");
    assert_eq!(req.headers.len(), 1);
    assert_eq!(
        response(&req, ""),
        format!("https://cdn.example.org/{path}")
    );
    up.bunny_region = "not-a-region".into();
    assert!(!is_uploader_configured(&up));
}

#[test]
fn cloud_providers_validate_endpoints_before_sending() {
    for id in ["zipline", "nextcloud", "bunny"] {
        let mut up = ImageUploaderSettings {
            active_provider: id.into(),
            zipline_token: "test".into(),
            nextcloud_user: "alex".into(),
            nextcloud_app_password: "test".into(),
            bunny_access_key: "test".into(),
            bunny_zone: "myzone".into(),
            ..Default::default()
        };
        for url in [
            "http://example.org",
            "https://user:pass@example.org",
            "https://example.org/?query",
        ] {
            up.zipline_url = url.into();
            up.bunny_cdn_url = url.into();
            up.nextcloud_url = url.into();
            assert!(!is_uploader_configured(&up));
        }
    }
}
