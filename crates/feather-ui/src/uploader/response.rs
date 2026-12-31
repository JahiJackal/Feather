use super::sxcu::{expand_request_template, json_value_to_string, SxcuTemplateContext};
use regex::Regex;
use reqwest::{header::HeaderMap, StatusCode};
use std::sync::LazyLock;

fn lookup_json_path<'a>(root: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let path = path.strip_prefix("$.").unwrap_or(path);
    let normalized = path.replace('[', ".").replace(']', "");
    let mut cur = root;
    for part in normalized.split('.').filter(|p| !p.is_empty()) {
        match cur {
            serde_json::Value::Object(map) => {
                cur = map.get(part)?;
            }
            serde_json::Value::Array(arr) => {
                let idx: usize = part.parse().ok()?;
                cur = arr.get(idx)?;
            }
            _ => return None,
        }
    }
    Some(cur)
}

/// Expand only tokens from the template. Host-provided strings are data and
/// must never be reinterpreted as more template expressions.
fn expand(
    pattern: &str,
    text: &str,
    headers: &HeaderMap,
    ctx: &SxcuTemplateContext,
    url: bool,
) -> Result<String, String> {
    static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\{(response|(?:header|json|regex):(?:\\.|[^\\}])*)\}|\$(response|(?:header|json):[^$]*)\$").unwrap()
    });
    let template = expand_request_template(pattern.trim(), ctx, url);
    let mut result = String::new();
    let mut offset = 0;
    let mut json = None;
    for cap in TOKENS.captures_iter(&template) {
        let whole = cap.get(0).unwrap();
        result.push_str(&template[offset..whole.start()]);
        let token = cap.get(1).or_else(|| cap.get(2)).unwrap().as_str();
        if let Some(path) = token.strip_prefix("json:") {
            let parsed = json.get_or_insert_with(|| serde_json::from_str(text));
            let root = parsed
                .as_ref()
                .map_err(|_| "Expected a JSON upload response.")?;
            let value = lookup_json_path(root, path)
                .filter(|v| !v.is_null())
                .ok_or_else(|| format!("JSON path '{path}' not found in response"))?;
            result.push_str(&json_value_to_string(value));
        } else if let Some(name) = token.strip_prefix("header:") {
            let value = headers
                .get(name.trim())
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| format!("Missing response header '{}'.", name.trim()))?;
            result.push_str(value);
        } else if let Some(spec) = token.strip_prefix("regex:") {
            result.push_str(regex_value(spec, text)?);
        } else {
            result.push_str(text);
        }
        offset = whole.end();
    }
    result.push_str(&template[offset..]);
    Ok(result)
}

/// ShareX escapes its own delimiters before passing the pattern to the regex engine.
fn regex_value<'a>(spec: &str, text: &'a str) -> Result<&'a str, String> {
    let mut pattern = String::new();
    let mut chars = spec.chars().peekable();
    let mut group = None;
    while let Some(c) = chars.next() {
        match c {
            '\\' if matches!(chars.peek(), Some('{' | '}' | '|' | '\\')) => {
                pattern.push(chars.next().unwrap());
            }
            '|' => {
                group = Some(chars.collect::<String>());
                break;
            }
            _ => pattern.push(c),
        }
    }
    let regex =
        Regex::new(&pattern).map_err(|_| "Invalid or unsupported ShareX response regex.")?;
    let captures = regex
        .captures(text)
        .ok_or("Upload response did not match the regex.")?;
    let group = group.as_deref().unwrap_or("0");
    match group.parse::<usize>() {
        Ok(index) => captures.get(index),
        Err(_) => captures.name(group),
    }
    .map(|value| value.as_str())
    .ok_or_else(|| format!("Missing regex group '{group}' in upload response."))
}

pub(super) fn expand_response_url(
    pattern: &str,
    text: &str,
    headers: &HeaderMap,
    ctx: &SxcuTemplateContext,
) -> Result<String, String> {
    let result = if pattern.trim().is_empty() {
        text.trim().to_string()
    } else {
        expand(pattern, text.trim(), headers, ctx, true)?
    };
    let url = result.trim();
    if !url.contains(['\n', '\r'])
        && reqwest::Url::parse(url)
            .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
    {
        return Ok(url.to_string());
    }
    if pattern.trim().is_empty() {
        return Err(format!(
            "Unexpected upload response: {}",
            url.chars().take(160).collect::<String>()
        ));
    }
    Err("The uploader did not return a valid HTTP(S) URL.".into())
}

pub(super) fn resolve_response(
    status: StatusCode,
    url_pattern: &str,
    error_pattern: &str,
    text: &str,
    headers: &HeaderMap,
    ctx: &SxcuTemplateContext,
) -> Result<String, String> {
    let fallback = if status.is_success() {
        match expand_response_url(url_pattern, text, headers, ctx) {
            Ok(url) => return Ok(url),
            Err(err) => err,
        }
    } else {
        text.trim().chars().take(180).collect()
    };
    let message = if error_pattern.trim().is_empty() {
        fallback
    } else {
        expand(error_pattern, text.trim(), headers, ctx, false)
            .ok()
            .filter(|msg| !msg.trim().is_empty())
            .map(|msg| msg.trim().chars().take(180).collect())
            .unwrap_or(fallback)
    };
    if status.is_success() {
        Err(message)
    } else {
        Err(format!("HTTP {}: {message}", status.as_u16()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uploader::sxcu::extract_sharex_url;

    #[test]
    fn regex_matches_whole_numbered_and_named_groups_with_sharex_escapes() {
        let response = r#"<a href="https://example.org/123.png">Image</a>"#;
        for pattern in [
            r#"{regex:https://[^"]+}"#,
            r#"{regex:href="([^"]+)"|1}"#,
            r#"{regex:href="(?<url>[^"]+)"|url}"#,
            r"https://example.org/{regex:(\d\{3\}\.(?:png\|gif))|1}",
        ] {
            assert_eq!(
                extract_sharex_url(pattern, response).unwrap(),
                "https://example.org/123.png"
            );
        }
        for bad in [
            "{regex:(}",
            "{regex:absent}",
            "{regex:href|2}",
            "{regex:href|missing}",
        ] {
            assert!(extract_sharex_url(bad, response).is_err());
        }
    }

    #[test]
    fn response_data_is_never_expanded_as_a_template() {
        let url = extract_sharex_url(
            "https://example.org/{json:id}/$json:ext$",
            r#"{"id":"{json:id}", "ext":"$json:ext$"}"#,
        )
        .unwrap();
        assert_eq!(url, "https://example.org/{json:id}/$json:ext$");
        for bad in [
            "file:///tmp/image",
            "https://",
            "https://example.org/\nmore",
        ] {
            assert!(extract_sharex_url("", bad).is_err());
        }
    }

    #[test]
    fn error_pattern_handles_failed_http_and_missing_links_but_preserves_success() {
        let ctx = SxcuTemplateContext::new("photo.png", "image/png");
        let resolve = |status, text| {
            resolve_response(
                status,
                "{json:url}",
                "{filename}: {json:error.message}",
                text,
                &HeaderMap::new(),
                &ctx,
            )
        };
        let error = r#"{"error":{"message":"Too large"}}"#;
        assert_eq!(
            resolve(StatusCode::BAD_REQUEST, error).unwrap_err(),
            "HTTP 400: photo.png: Too large"
        );
        assert_eq!(
            resolve(StatusCode::OK, error).unwrap_err(),
            "photo.png: Too large"
        );
        assert_eq!(
            resolve(StatusCode::BAD_GATEWAY, "Offline").unwrap_err(),
            "HTTP 502: Offline"
        );
        assert_eq!(
            resolve(StatusCode::OK, r#"{"url":"https://example.org/a"}"#).unwrap(),
            "https://example.org/a"
        );
    }
}
