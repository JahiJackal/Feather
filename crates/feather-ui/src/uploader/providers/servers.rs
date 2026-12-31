use super::{ImageUploaderSettings, ResolvedRequest, SxcuTemplateContext};
use crate::uploader::sxcu::percent_encode_component as encode;
use reqwest::{Client, Url};

fn base(value: &str) -> Result<&str, String> {
    let value = value.trim().trim_end_matches('/');
    if !Url::parse(value).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
    }) {
        return Err("Enter an HTTPS base URL without credentials, query or fragment.".into());
    }
    Ok(value)
}

fn valid_segment(value: &str) -> bool {
    !matches!(value, "" | "." | "..") && !value.contains(['/', '\\', '\r', '\n'])
}

pub(super) fn validate(up: &ImageUploaderSettings, key: &str) -> Result<(), String> {
    match key {
        "zipline" => {
            base(&up.zipline_url)?;
            if up.zipline_token.trim().is_empty() {
                return Err("Enter your Zipline token.".into());
            }
        }
        "bunny" => {
            base(&up.bunny_cdn_url)?;
            if !matches!(
                up.bunny_region.as_str(),
                "" | "uk" | "ny" | "la" | "sg" | "se" | "br" | "jh" | "syd"
            ) {
                return Err("Select the primary region of the Bunny storage zone.".into());
            }
            if !valid_segment(up.bunny_zone.trim()) || up.bunny_access_key.trim().is_empty() {
                return Err("Enter the storage zone name and its access key.".into());
            }
        }
        "nextcloud" => {
            base(&up.nextcloud_url)?;
            let user = up.nextcloud_user.trim();
            if !valid_segment(user)
                || user.contains(':')
                || up.nextcloud_app_password.trim().is_empty()
            {
                return Err("Enter your Nextcloud user ID and app password.".into());
            }
            let folder = up.nextcloud_folder.trim().trim_matches('/');
            if !folder.is_empty() && !folder.split('/').all(valid_segment) {
                return Err("Use an existing Nextcloud folder such as Photos/Chat.".into());
            }
            if up.nextcloud_expire_days > 3650 {
                return Err("Choose a Nextcloud expiration of at most 3650 days.".into());
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

// Use a distinct remote path even for two uploads with identical filenames.
fn cloud_path(up: &ImageUploaderSettings, ctx: &SxcuTemplateContext) -> String {
    let folder = up.nextcloud_folder.trim().trim_matches('/');
    let file = format!("{}-{}", ctx.uuid, ctx.filename);
    if folder.is_empty() {
        format!("/{file}")
    } else {
        format!("/{folder}/{file}")
    }
}

pub(super) fn resolve(
    up: &ImageUploaderSettings,
    ctx: &SxcuTemplateContext,
) -> Result<ResolvedRequest, String> {
    match up.active_provider.as_str() {
        "zipline" => {
            let mut req = ResolvedRequest::multipart(
                &format!("{}/api/upload", base(&up.zipline_url)?),
                "file",
                "{json:files[0].url}",
            );
            req.headers
                .insert("Authorization".into(), up.zipline_token.trim().into());
            if up.zipline_hours > 0 {
                req.headers.insert(
                    "X-Zipline-Deletes-At".into(),
                    format!("{}h", up.zipline_hours),
                );
            }
            if up.zipline_max_views > 0 {
                req.headers.insert(
                    "X-Zipline-Max-Views".into(),
                    up.zipline_max_views.to_string(),
                );
            }
            if !up.zipline_password.is_empty() {
                req.headers
                    .insert("X-Zipline-Password".into(), up.zipline_password.clone());
            }
            req.error_pattern = "{json:error}".into();
            Ok(req)
        }
        "bunny" => {
            let region = if up.bunny_region.is_empty() {
                String::new()
            } else {
                format!("{}.", up.bunny_region)
            };
            let name = format!("{}-{}", ctx.uuid, encode(&ctx.filename));
            let mut req = ResolvedRequest::binary(
                format!(
                    "https://{region}storage.bunnycdn.com/{}/{name}",
                    encode(up.bunny_zone.trim())
                ),
                format!("{}/{name}", base(&up.bunny_cdn_url)?),
            );
            req.headers
                .insert("AccessKey".into(), up.bunny_access_key.trim().into());
            req.error_pattern = "{json:Message}".into();
            Ok(req)
        }
        "nextcloud" => {
            if !valid_segment(&ctx.filename) {
                return Err("Invalid Nextcloud filename.".into());
            }
            let path = cloud_path(up, ctx)
                .split('/')
                .map(encode)
                .collect::<Vec<_>>()
                .join("/");
            let mut req = ResolvedRequest::binary(
                format!(
                    "{}/remote.php/dav/files/{}{}",
                    base(&up.nextcloud_url)?,
                    encode(up.nextcloud_user.trim()),
                    path
                ),
                "{json:ocs.data.url}".into(),
            );
            req.headers.insert("If-None-Match".into(), "*".into());
            req.error_pattern = "{json:ocs.meta.message}".into();
            Ok(req)
        }
        _ => unreachable!(),
    }
}

fn share_form(
    up: &ImageUploaderSettings,
    ctx: &SxcuTemplateContext,
) -> Vec<(&'static str, String)> {
    let mut fields = vec![
        ("path", cloud_path(up, ctx)),
        ("shareType", "3".into()),
        ("permissions", "1".into()),
    ];
    if !up.nextcloud_share_password.is_empty() {
        fields.push(("password", up.nextcloud_share_password.clone()));
    }
    if up.nextcloud_expire_days > 0 {
        let date =
            chrono::Local::now().date_naive() + chrono::Days::new(up.nextcloud_expire_days.into());
        fields.push(("expireDate", date.to_string()));
    }
    fields
}

pub(in crate::uploader) async fn share_nextcloud(
    client: &Client,
    up: &ImageUploaderSettings,
    ctx: &SxcuTemplateContext,
) -> Result<reqwest::Response, String> {
    client
        .post(format!(
            "{}/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json",
            base(&up.nextcloud_url)?
        ))
        .basic_auth(
            up.nextcloud_user.trim(),
            Some(up.nextcloud_app_password.trim()),
        )
        .header("OCS-APIRequest", "true")
        .form(&share_form(up, ctx))
        .send()
        .await
        .map_err(|e| e.without_url().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dav_and_public_share_refer_to_the_same_file() {
        let up = ImageUploaderSettings {
            active_provider: "nextcloud".into(),
            nextcloud_url: "https://example.org/cloud/".into(),
            nextcloud_user: "a b".into(),
            nextcloud_folder: "/My files/pics/".into(),
            nextcloud_app_password: "private".into(),
            nextcloud_share_password: "guest".into(),
            nextcloud_expire_days: 2,
            ..Default::default()
        };
        let ctx = SxcuTemplateContext::new("test #1.png", "image/png");
        let req = resolve(&up, &ctx).unwrap();
        assert_eq!(req.url, format!("https://example.org/cloud/remote.php/dav/files/a%20b/My%20files/pics/{}-test%20%231.png", ctx.uuid));
        let fields = share_form(&up, &ctx);
        assert_eq!(
            fields[0].1,
            format!("/My files/pics/{}-test #1.png", ctx.uuid)
        );
        assert!(fields.contains(&("password", "guest".into())));
        assert!(fields.iter().any(|(k, _)| *k == "expireDate"));
        assert!(!fields.iter().any(|(_, v)| v == "private"));
    }
}
