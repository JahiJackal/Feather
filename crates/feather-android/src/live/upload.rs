//! Android hands us bytes for the current editor generation. Nothing leaves the
//! device until the preview is confirmed. One manager belongs to one character.
use super::{widgets, Live, Screen};
use crate::{
    chat::MUTED,
    rich::CORAL,
    uploader::{self, ImageUploadManager, UploadFile, UploadPhase},
};
use egui::{Context, TextureHandle, Ui};
use fchat_core::{ChatSession, ConnectionStatus, CONSOLE_KEY};
use fchat_storage::ImageUploaderSettings;
use std::{io::Cursor, sync::mpsc, time::Duration};

struct Photo {
    bytes: Vec<u8>,
    filename: String,
    preview: TextureHandle,
}

enum Phase {
    Reading(mpsc::Receiver<Option<Photo>>),
    Review(Photo),
    Sending,
    Failed(String),
    Link(String),
}

pub(super) struct Upload {
    key: String,
    is_ad: bool,
    phase: Phase,
    manager: ImageUploadManager,
    settings: ImageUploaderSettings,
}

fn prepare(ctx: &Context, bytes: Vec<u8>) -> Option<Photo> {
    if bytes.len() > 12 * 1024 * 1024 {
        return None;
    }
    let reader = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?;
    let ext = match reader.format()? {
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::Png => "png",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::WebP => "webp",
        _ => return None,
    };
    let (w, h) = reader.into_dimensions().ok()?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 16_000_000 {
        return None;
    }
    let image = crate::media::decode(&bytes, 640)?;
    let preview = ctx.load_texture("Selected photo", image, egui::TextureOptions::LINEAR);
    Some(Photo {
        bytes,
        filename: format!("image.{ext}"),
        preview,
    })
}

fn link(url: &str, wrap: bool) -> Option<String> {
    let url = url.trim();
    let parsed = reqwest::Url::parse(url).ok()?;
    if parsed.scheme() != "https"
        || !parsed.has_host()
        || url.contains(['[', ']'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    Some(if wrap {
        format!("[url={url}]Image[/url]")
    } else {
        url.to_owned()
    })
}

fn insert(chat: &mut ChatSession, key: &str, is_ad: bool, link: &str) -> bool {
    let ad_max = chat.vars.lfrp_max;
    let Some(conv) = chat.conversation_mut(key) else {
        return false;
    };
    if conv.is_sending_ads != is_ad {
        return false;
    }
    let draft = if is_ad {
        &mut conv.entered_ad
    } else {
        &mut conv.entered_chat
    };
    let space = !draft.is_empty() && !draft.ends_with(char::is_whitespace);
    let mut candidate = draft.clone();
    if space {
        candidate.push(' ');
    }
    candidate.push_str(link);
    let ok = if is_ad {
        fchat_bbcode::format_eicon_message(&candidate).len() <= ad_max
    } else {
        candidate.encode_utf16().count() <= 2000
    };
    if !ok {
        return false;
    }
    *draft = candidate;
    chat.flush_drafts();
    true
}

impl Live {
    pub(crate) fn review_image(&mut self, ctx: &Context, key: &str, is_ad: bool, bytes: Vec<u8>) {
        let session = self.session.lock().unwrap();
        if self.screen != Screen::Feed
            || !self.tools.chat_visible()
            || self.upload.is_some()
            || key == CONSOLE_KEY
            || session.chat.selected_key != key
            || session
                .chat
                .conversation(key)
                .is_none_or(|c| c.is_sending_ads != is_ad)
        {
            return;
        }
        let settings = session.settings.image_uploader.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(prepare(&ctx, bytes));
            ctx.request_repaint();
        });
        self.upload = Some(Upload {
            key: key.to_owned(),
            is_ad,
            phase: Phase::Reading(rx),
            manager: ImageUploadManager::new(),
            settings,
        });
    }

    pub(super) fn upload_view(&mut self, ui: &mut Ui, chat: &mut ChatSession) -> bool {
        let Some(upload) = &mut self.upload else {
            return false;
        };
        if let Some(done) = upload.manager.poll().pop() {
            if let Some(text) = link(&done.url, done.wrap_in_url_tag) {
                if insert(chat, &done.target_conv_key, upload.is_ad, &text) {
                    self.upload = None;
                    ui.ctx().request_repaint();
                    return false;
                }
                upload.phase = Phase::Link(text);
            } else {
                upload.phase = Phase::Failed("The host returned an invalid image link.".into());
            }
        }
        if let Some(UploadPhase::Error(_)) = upload.manager.uploads.first().map(|v| &v.phase) {
            upload.phase = Phase::Failed(
                "Upload failed. Check the image host or connection and try again.".into(),
            );
        }
        if self.screen != Screen::Feed
            || chat.selected_key != upload.key
            || chat.conversation(&upload.key).is_none()
        {
            if !matches!(upload.phase, Phase::Sending) {
                self.upload = None;
            }
            return false;
        }
        if let Phase::Reading(rx) = &upload.phase {
            match rx.try_recv() {
                Ok(Some(photo)) => upload.phase = Phase::Review(photo),
                Err(mpsc::TryRecvError::Empty) => {}
                _ => {
                    upload.phase = Phase::Failed(
                        "Choose a valid PNG, JPEG, GIF or WebP up to 12 MiB and 16 megapixels."
                            .into(),
                    )
                }
            }
        }
        let provider = ImageUploadManager::active_provider_label(&upload.settings);
        let title = format!(
            "{} · {}",
            chat.own_character,
            chat.active_conversation().name
        );
        let mut confirm = false;
        let mut dismiss = false;
        if matches!(upload.phase, Phase::Sending) {
            ui.heading(format!("Uploading to {provider}"));
        } else {
            dismiss = widgets::title(ui, "Image", &title, "Cancel");
        }
        match &upload.phase {
            Phase::Reading(_) => {
                ui.spinner();
            }
            Phase::Review(photo) => {
                if !uploader::is_uploader_configured(&upload.settings) {
                    ui.colored_label(CORAL, "The selected uploader is disabled or unconfigured.");
                } else if chat.status != ConnectionStatus::Connected {
                    ui.colored_label(MUTED, "Waiting for connection…");
                } else {
                    ui.colored_label(MUTED,format!("Anyone with the link may see this image on {provider}. The link will be added to your unsent draft."));
                    confirm = widgets::tab(ui, &format!("Upload to {provider}"), true);
                }
                let size = photo.preview.size_vec2();
                let scale = (ui.available_width() / size.x)
                    .min(ui.available_height() / size.y)
                    .clamp(0.01, 1.);
                ui.vertical_centered(|ui| {
                    ui.image((photo.preview.id(), size * scale));
                });
            }
            Phase::Sending => {
                if let Some(active) = upload.manager.uploads.first() {
                    ui.add(egui::ProgressBar::new(active.progress_fraction()).show_percentage());
                }
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
            Phase::Failed(reason) => {
                ui.colored_label(CORAL, reason);
            }
            Phase::Link(text) => {
                ui.label("There is no room in this draft. Copy the image link to keep it.");
                if widgets::tab(ui, "Copy link", false) {
                    (self.bg.copy_text)(text);
                    dismiss = true;
                }
            }
        }
        if confirm {
            if let (Some((runtime, _)), Phase::Review(photo)) =
                (self.media.network(), &mut upload.phase)
            {
                let file =
                    UploadFile::Bytes(photo.filename.clone(), std::mem::take(&mut photo.bytes));
                upload.manager.start_upload(
                    &runtime,
                    ui.ctx().clone(),
                    upload.key.clone(),
                    file,
                    upload.settings.clone(),
                );
                upload.phase = Phase::Sending;
            }
        }
        if dismiss {
            self.upload = None;
            ui.ctx().request_repaint();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Prompt;
    use crate::uploader::image_prep::generate_test_png;

    #[test]
    fn selected_photo_is_reviewed_and_only_the_original_draft_gets_the_link() {
        let ctx = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut live = Live::new(dir.path(), "demo".into(), String::new(), "Alice".into());
        live.finish(Prompt::Private, "SBob");
        assert!(prepare(&ctx, b"not an image".to_vec()).is_none());
        assert!(prepare(&ctx, generate_test_png()).is_some());
        live.review_image(&ctx, "carol", false, generate_test_png());
        assert!(live.upload.is_none());
        live.review_image(&ctx, "bob", false, generate_test_png());
        assert!(live.upload.as_ref().unwrap().manager.uploads.is_empty());
        let Phase::Reading(rx) = &live.upload.as_ref().unwrap().phase else {
            panic!()
        };
        assert!(rx.recv_timeout(Duration::from_secs(2)).unwrap().is_some());
        live.upload = None;
        live.finish(Prompt::Private, "SCarol");
        let mut session = live.session.lock().unwrap();
        let chat = &mut session.chat;
        let text = link("https://example.org/abc.png", true).unwrap();
        assert_eq!(text, "[url=https://example.org/abc.png]Image[/url]");
        assert!(link("https://example.org/]bad[/url]", true).is_none());
        assert!(link("not a URL", false).is_none());
        chat.conversation_mut("bob").unwrap().entered_chat = "my photo".into();
        assert!(insert(chat, "bob", false, &text));
        assert_eq!(
            chat.conversation("bob").unwrap().entered_chat,
            format!("my photo {text}")
        );
        assert!(chat.active_conversation().entered_chat.is_empty());
        chat.close_conversation("bob");
        assert!(!insert(chat, "bob", false, &text));
    }

    #[test]
    #[ignore = "requires loopback TCP"]
    fn desktop_upload_manager_sends_synthetic_image_to_local_mock() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            time::Instant,
        };
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let mock = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut body = Vec::new();
            let mut buf = [0; 4096];
            loop {
                let n = socket.read(&mut buf).unwrap();
                assert_ne!(n, 0);
                body.extend_from_slice(&buf[..n]);
                if let Some(end) = body.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&body[..end]).to_lowercase();
                    assert!(headers.contains("multipart/form-data"));
                    let len = headers
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .unwrap()
                        .parse::<usize>()
                        .unwrap();
                    if body.len() >= end + 4 + len {
                        break;
                    }
                }
            }
            assert!(String::from_utf8_lossy(&body).contains("image/jpeg"));
            let reply = "https://example.org/photo.jpg";
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            )
            .unwrap();
        });
        let settings = ImageUploaderSettings {
            active_provider: "sharex:mock".into(),
            sharex_uploaders: vec![fchat_storage::ShareXUploaderConfig {
                name: "mock".into(),
                request_url: format!("http://{addr}/image"),
                body: "MultipartFormData".into(),
                url_pattern: "$response$".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut manager = ImageUploadManager::new();
        manager.start_upload(
            rt.handle(),
            Context::default(),
            "bob".into(),
            UploadFile::Bytes("image.png".into(), generate_test_png()),
            settings,
        );
        let start = Instant::now();
        loop {
            if let Some(done) = manager.poll().pop() {
                assert_eq!(done.target_conv_key, "bob");
                assert_eq!(done.url, "https://example.org/photo.jpg");
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "{:?}",
                manager.uploads
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        mock.join().unwrap();
    }
}

impl Upload {
    pub(super) fn dismissible(&self) -> bool {
        !matches!(self.phase, Phase::Sending)
    }
}
