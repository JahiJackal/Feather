use super::*;

#[test]
fn inline_playback_stops_when_not_visible_and_full_playback_stops_on_close() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut cache = ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let ctx = Context::default();
    let url = "video.mp4";
    let data = Arc::new(vec![0; INLINE_LIMIT]);
    cache.loaded.insert(
        url.into(),
        super::super::CachedTexture {
            frames: vec![],
            total_duration: Duration::ZERO,
            started_at: Instant::now(),
            size: [1, 1],
            bytes: data.len(),
            is_video: true,
            original: Some(data),
            last_used_frame: 0,
            last_used_at: Instant::now(),
        },
    );
    assert!(cache.video_player(&ctx, url, false).is_none());
    cache.loaded.get_mut(url).unwrap().original = Some(Arc::new(vec![0; 1]));
    assert!(cache.video_player(&ctx, url, false).is_some());
    cache.current_frame += 1;
    cache.finish_playback(&ctx, None);
    assert!(cache.player.is_none());
    assert!(cache.video_player(&ctx, url, true).is_some());
    cache.finish_playback(&ctx, Some(url));
    assert!(cache.player.is_some());
    cache.finish_playback(&ctx, None);
    assert!(cache.player.is_none());
}

// This integration check is optional on machines without the FFmpeg CLI or its test filters.
#[tokio::test]
async fn native_frames_past_preview_end_and_paused_seek() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let Ok(sample) = tokio::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=5:duration=8",
            "-c:v",
            "mpeg4",
            "-f",
            "mp4",
            "-y",
        ])
        .arg(file.path())
        .output()
        .await
    else {
        return;
    };
    if !sample.status.success() {
        return;
    }
    let ctx = Context::default();
    let mut player = Player::new(
        &ctx,
        Handle::current(),
        "sample",
        true,
        Source::Cached(Arc::new(std::fs::read(file.path()).unwrap())),
    );
    let wait = |player: &mut Player| {
        player.update(&ctx);
        assert!(player.error.is_none(), "{:?}", player.error);
        !player.first_frame
    };
    tokio::time::timeout(Duration::from_secs(10), async {
        while !wait(&mut player) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(player.texture().unwrap().size(), [640, 360]);
        assert_eq!(player.duration, Some(8.));
        player.set_paused(true);
        player.decode(&ctx, 6.5, None);
        while !wait(&mut player) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let texture = player.texture().unwrap().id();
        for _ in 0..4 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            player.update(&ctx);
        }
        assert!(player.next.is_some());
        assert_eq!(player.clock(), 0.);
        player.set_paused(false);
        while !player.ended {
            player.update(&ctx);
            assert!(player.error.is_none(), "{:?}", player.error);
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(player.texture().unwrap().id(), texture);
        assert!(player.clock() > 1.);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| player.controls(ui));
        });
        assert!(player.ended);
        let path = player.path.as_ref().unwrap().to_path_buf();
        drop(player);
        assert!(!path.exists());
    })
    .await
    .unwrap();
}

#[test]
fn lightbox_controls_are_visible_and_clicking_pause_keeps_the_viewer_open() {
    use crate::theme::ThemePalette;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut cache = ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let url = "video.mp4";
    let mut player = Player::new(
        &ctx,
        rt.handle().clone(),
        url,
        true,
        Source::Cached(Arc::new(vec![])),
    );
    player.duration = Some(15.);
    player.first_frame = false;
    player.texture = Some(ctx.load_texture(
        "movie",
        egui::ColorImage::new([320, 180], egui::Color32::BLACK),
        TextureOptions::LINEAR,
    ));
    player.running = Some(Instant::now());
    cache.player = Some(player);
    let mut zoom = None;
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960., 540.),
                )),
                events,
                predicted_dt: 0.2,
                ..Default::default()
            },
            |ctx| {
                assert!(!crate::media_ui::render_media_lightbox(
                    ctx,
                    url,
                    &mut zoom,
                    &palette,
                    &mut cache,
                    &mut vec![]
                ));
            },
        )
    };
    frame(vec![]);
    let output = frame(vec![]);
    let pos = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "Pause" => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("visible pause button");
    assert!(pos.y < 540.);
    frame(vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Default::default(),
        }]);
    }
    assert!(cache.player.as_ref().unwrap().paused);
}
