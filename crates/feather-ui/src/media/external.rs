use super::{decode_image_bytes, DecodedFrame, MAX_EMBED_DIM, MAX_GALLERY_DIM, MAX_MEDIA_BYTES};
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug)]
pub(super) struct LargeVideo;
impl std::fmt::Display for LargeVideo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Video exceeds automatic preview limit")
    }
}
impl std::error::Error for LargeVideo {}

/// Resolve common media wrapper URLs (Imgur gifv, YouTube, Twitter/X via fxtwitter, Redgifs) to direct media URLs.
pub(super) async fn resolve_media_url(http: &reqwest::Client, url: &str) -> (String, bool) {
    let low = url.to_ascii_lowercase();

    // Imgur .gifv -> .mp4
    if low.contains("imgur.com/") && low.split('?').next().unwrap_or("").ends_with(".gifv") {
        let base = url.split('?').next().unwrap_or(url);
        let mp4 = format!("{}.mp4", &base[..base.len() - 5]);
        return (mp4, true);
    }

    // YouTube thumbnail
    if let Some(vid) = extract_youtube_id(url) {
        return (format!("https://i3.ytimg.com/vi/{vid}/hqdefault.jpg"), true);
    }

    // Twitter / X / FixupX / FxTwitter via api.fxtwitter.com
    if let Some(status_path) = extract_twitter_status_path(url) {
        let api_url = format!("https://api.fxtwitter.com/{status_path}");
        if let Ok(resp) = http.get(&api_url).send().await {
            if let Ok(val) = resp.json::<Value>().await {
                if let Some(photo) = val
                    .pointer("/tweet/media/photos/0/url")
                    .and_then(Value::as_str)
                {
                    return (photo.to_string(), false);
                }
                if let Some(video) = val
                    .pointer("/tweet/media/videos/0/url")
                    .and_then(Value::as_str)
                {
                    return (video.to_string(), true);
                }
                if let Some(thumb) = val
                    .pointer("/tweet/media/videos/0/thumbnail_url")
                    .and_then(Value::as_str)
                {
                    return (thumb.to_string(), true);
                }
            }
        }
    }

    // Redgifs watch/ifr -> direct mp4 via public temporary token
    if let Some(rg_id) = extract_redgifs_id(url) {
        if let Ok(tok_resp) = http
            .get("https://api.redgifs.com/v2/auth/temporary")
            .send()
            .await
        {
            if let Ok(tok_val) = tok_resp.json::<Value>().await {
                if let Some(token) = tok_val.get("token").and_then(Value::as_str) {
                    let meta_url = format!("https://api.redgifs.com/v2/gifs/{rg_id}");
                    if let Ok(meta_resp) = http.get(&meta_url).bearer_auth(token).send().await {
                        if let Ok(meta) = meta_resp.json::<Value>().await {
                            if let Some(sd) = meta.pointer("/gif/urls/sd").and_then(Value::as_str) {
                                return (sd.to_string(), true);
                            }
                            if let Some(hd) = meta.pointer("/gif/urls/hd").and_then(Value::as_str) {
                                return (hd.to_string(), true);
                            }
                            if let Some(poster) =
                                meta.pointer("/gif/urls/poster").and_then(Value::as_str)
                            {
                                return (poster.to_string(), true);
                            }
                        }
                    }
                }
            }
        }
    }

    // e621 post page -> direct image/webm file URL
    if let Some(post_id) = extract_e621_post_id(url) {
        let api_url = format!("https://e621.net/posts/{post_id}.json");
        if let Ok(resp) = http.get(&api_url).send().await {
            if let Ok(val) = resp.json::<Value>().await {
                if let Some(file_url) = val.pointer("/post/file/url").and_then(Value::as_str) {
                    let is_vid = file_url.ends_with(".webm") || file_url.ends_with(".mp4");
                    return (file_url.to_string(), is_vid);
                }
            }
        }
    }

    (url.to_string(), false)
}

fn extract_e621_post_id(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "e621.net" && !host.ends_with(".e621.net") {
        return None;
    }
    let segs: Vec<&str> = parsed.path().trim_matches('/').split('/').collect();
    if segs.len() >= 2 && segs[0] == "posts" && segs[1].chars().all(|c| c.is_ascii_digit()) {
        return Some(segs[1].to_string());
    }
    None
}

fn extract_youtube_id(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host == "youtu.be" {
        let seg = parsed.path().trim_start_matches('/').split('/').next()?;
        if !seg.is_empty() {
            return Some(seg.to_string());
        }
    } else if host.ends_with("youtube.com") {
        if parsed.path() == "/watch" {
            for (k, v) in parsed.query_pairs() {
                if k == "v" && !v.is_empty() {
                    return Some(v.into_owned());
                }
            }
        } else if let Some(rest) = parsed.path().strip_prefix("/shorts/") {
            let seg = rest.split('/').next()?;
            if !seg.is_empty() {
                return Some(seg.to_string());
            }
        }
    }
    None
}

fn extract_twitter_status_path(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let is_tw = matches!(
        host.trim_start_matches("www."),
        "twitter.com" | "x.com" | "fxtwitter.com" | "fixupx.com" | "vxtwitter.com" | "fixvx.com"
    );
    if !is_tw {
        return None;
    }
    let segs: Vec<&str> = parsed.path().trim_matches('/').split('/').collect();
    if segs.len() >= 3 && segs[1] == "status" && segs[2].chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("{}/status/{}", segs[0], segs[2]));
    }
    None
}

fn extract_redgifs_id(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if !host.ends_with("redgifs.com") {
        return None;
    }
    let segs: Vec<&str> = parsed.path().trim_matches('/').split('/').collect();
    if segs.len() >= 2 && matches!(segs[0], "watch" | "ifr") && !segs[1].is_empty() {
        return Some(segs[1].to_ascii_lowercase());
    }
    None
}

pub(super) async fn fetch_and_decode_media(
    http: &reqwest::Client,
    original_url: &str,
) -> Result<
    (Vec<DecodedFrame>, [u32; 2], bool, Option<Arc<Vec<u8>>>),
    Box<dyn std::error::Error + Send + Sync>,
> {
    let (resolved_url, hinted_video) = resolve_media_url(http, original_url).await;

    let resp = http.get(&resolved_url).send().await?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()).into());
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    let clean_path = resolved_url
        .split('?')
        .next()
        .unwrap_or(&resolved_url)
        .to_ascii_lowercase();

    let is_video_stream = content_type.starts_with("video/")
        || clean_path.ends_with(".mp4")
        || clean_path.ends_with(".webm")
        || clean_path.ends_with(".mov")
        || clean_path.ends_with(".m4v");

    let is_image_stream = content_type.starts_with("image/")
        || clean_path.ends_with(".png")
        || clean_path.ends_with(".jpg")
        || clean_path.ends_with(".jpeg")
        || clean_path.ends_with(".gif")
        || clean_path.ends_with(".webp")
        || clean_path.ends_with(".bmp");

    if !is_video_stream && !is_image_stream {
        return Err(format!("Not media content-type: {content_type}").into());
    }

    let too_large = || -> Box<dyn std::error::Error + Send + Sync> {
        if is_video_stream {
            Box::new(LargeVideo)
        } else {
            "Media exceeds 25 MB preview limit".into()
        }
    };
    let length = resp.content_length().unwrap_or(0);
    if length > MAX_MEDIA_BYTES as u64 {
        return Err(too_large());
    }
    let mut bytes = Vec::with_capacity(length as usize);
    let mut resp = resp;
    while let Some(chunk) = resp.chunk().await? {
        if bytes.len() + chunk.len() > MAX_MEDIA_BYTES {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }
    if is_video_stream {
        let (frames, size) = super::video::decode_video_with_ffmpeg(&bytes).await?;
        return Ok((frames, size, true, Some(Arc::new(bytes))));
    }

    let is_gif = content_type.contains("gif")
        || clean_path.ends_with(".gif")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a");

    let max_dim = if clean_path.contains("static.f-list.net/images/charimage/")
        || clean_path.contains("static.f-list.net/images/charinline/")
    {
        MAX_GALLERY_DIM
    } else {
        MAX_EMBED_DIM
    };

    let (frames, size) = decode_image_bytes(bytes, is_gif, max_dim).await?;
    Ok((frames, size, hinted_video, None))
}
