//! Chat links are untrusted. Only preview direct image links after the desktop
//! conversation policy and spoiler visibility have both been applied.
use super::{DecodedFrame, Media};
use crate::{
    chat::{MUTED, PANEL},
    rich::{Body, Link, SKY},
};
use egui::{vec2, Align2, Color32, FontId, Rect, Sense, Ui};
use fchat_core::{ChatSession, ConversationKind};
use fchat_storage::GeneralSettings;
use std::{net::IpAddr, time::Duration};

pub(crate) fn allowed(chat: &ChatSession, general: &GeneralSettings) -> bool {
    let conv = chat.active_conversation();
    if conv.kind == ConversationKind::Console {
        return false;
    }
    let (friend, bookmark) = conv
        .partner
        .as_ref()
        .map(|name| {
            let (friend, bookmark) = chat
                .with_character(name, |c| (c.is_friend, c.is_bookmarked))
                .unwrap_or_default();
            (friend || chat.is_character_friend(name), bookmark)
        })
        .unwrap_or_default();
    let default = general.media_embed_policy.allows_by_default(
        conv.kind == ConversationKind::Private,
        false,
        friend,
        bookmark,
    );
    chat.char_settings
        .conversation_settings
        .get(&conv.key)
        .map_or(default, |s| s.media_embeds.resolve(default))
}

fn direct(url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.domain().is_some_and(|name| name.contains('.'))
        && url.path().rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif"
            )
        })
}

fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, _, _] = ip.octets();
            !(ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 198 && (18..=19).contains(&b))
                || (a == 192 && b == 0))
        }
        IpAddr::V6(ip) => {
            (0x2000..0x4000).contains(&ip.segments()[0])
                && ip.segments()[0] != 0x2002
                && ip.segments()[..2] != [0x2001, 0xdb8]
        }
    }
}

pub(super) async fn fetch_image(url: &str) -> Option<Vec<DecodedFrame>> {
    if !direct(url) {
        return None;
    }
    let parsed = reqwest::Url::parse(url).ok()?;
    let domain = parsed.domain()?;
    let addrs: Vec<_> = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::net::lookup_host((domain, 443)),
    )
    .await
    .ok()?
    .ok()?
    .filter(|addr| public(addr.ip()))
    .collect();
    if addrs.is_empty() {
        return None;
    }
    // Pin verified addresses for this request. No redirects, cookies or API credentials.
    let client = reqwest::Client::builder()
        .no_proxy()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(domain, &addrs)
        .timeout(Duration::from_secs(20))
        .build()
        .ok()?;
    let response = client.get(parsed).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    super::read_image(response, false, 1280).await
}

pub(crate) fn urls(body: &Body) -> Vec<&str> {
    let mut urls = Vec::new();
    for (_, link) in &body.links {
        if let Link::Url(url) = link {
            if direct(url) && !urls.contains(&url.as_str()) {
                urls.push(url.as_str());
                if urls.len() == 4 {
                    break;
                }
            }
        }
    }
    urls
}

pub(crate) fn cards(
    ui: &mut Ui,
    media: &mut Media,
    body: &Body,
    hidden: &mut u8,
    next: &mut usize,
) -> Option<String> {
    for url in urls(body) {
        if *next >= 4 {
            break;
        }
        let bit = 1 << *next;
        *next += 1;
        if *hidden & bit != 0 {
            if ui.button("Show image").clicked() {
                *hidden &= !bit;
            }
            continue;
        }
        let width = ui.available_width().clamp(1., 480.);
        let (rect, tap) =
            ui.allocate_exact_size(vec2(width, (width * 0.75).min(280.)), Sense::click());
        if ui
            .add(
                egui::Button::new(egui::RichText::new("Hide image").color(SKY))
                    .min_size(vec2(90., 32.)),
            )
            .clicked()
        {
            *hidden |= bit;
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let p = ui.painter();
        p.rect_filled(rect, 10, PANEL);
        match media.chat_image(ui.ctx(), url) {
            Some((tex, [w, h], false)) => {
                let size = vec2(w as f32, h as f32);
                let scale = (rect.width() / size.x).min(rect.height() / size.y);
                p.image(
                    tex,
                    Rect::from_center_size(rect.center(), size * scale),
                    Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    Color32::WHITE,
                );
                if tap.clicked() {
                    return Some(url.to_owned());
                }
            }
            value => {
                let label = if value.is_some() {
                    "Preview unavailable"
                } else {
                    "Loading image…"
                };
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(14.),
                    MUTED,
                );
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_storage::TriState;

    #[test]
    fn previews_respect_spoilers_and_reject_unsafe_targets() {
        let source="[url=https://example.org/a.png?x=1]Image[/url] [spoiler]https://example.org/b.jpg[/spoiler]";
        assert_eq!(
            urls(&Body::parse(source, false)),
            ["https://example.org/a.png?x=1"]
        );
        assert_eq!(urls(&Body::parse(source, true)).len(), 2);
        for url in [
            "http://example.org/a.jpg",
            "https://127.0.0.1/a.png",
            "https://localhost/a.gif",
            "https://example.org/page",
            "https://example.org:9090/a.png",
        ] {
            assert!(!direct(url));
        }
        for ip in [
            "127.0.0.1",
            "::1",
            "::ffff:192.168.0.1",
            "169.254.169.254",
            "fc00::1",
            "fe80::2",
        ] {
            assert!(!public(ip.parse().unwrap()));
        }
    }

    #[test]
    fn per_chat_override_wins_over_friend_policy() {
        let dir = tempfile::tempdir().unwrap();
        let settings = GeneralSettings::default();
        let mut chat = ChatSession::new(
            "demo".into(),
            String::new(),
            "Alice".into(),
            settings.host.clone(),
            crate::syncing::logs(dir.path()),
            fchat_storage::SettingsStore::new(dir.path()),
            Default::default(),
            Default::default(),
        );
        let key = chat.ensure_private_conversation("Bob");
        chat.select_conversation(&key);
        assert!(!allowed(&chat, &settings));
        chat.with_character_mut("Bob", |c| c.is_bookmarked = true);
        assert!(allowed(&chat, &settings));
        chat.char_settings
            .conversation_settings
            .entry(key.clone())
            .or_default()
            .media_embeds = TriState::False;
        assert!(!allowed(&chat, &settings));
        chat.with_character_mut("Bob", |c| c.is_bookmarked = false);
        chat.char_settings
            .conversation_settings
            .get_mut(&key)
            .unwrap()
            .media_embeds = TriState::True;
        assert!(allowed(&chat, &settings));
    }
}
