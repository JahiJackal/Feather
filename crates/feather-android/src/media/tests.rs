
use super::*;
#[test]
fn resizes_valid_images_and_rejects_non_images() {
    assert_eq!(
        decode(include_bytes!("../../../../assets/icon.png"), 128)
            .unwrap()
            .size,
        [128, 128]
    );
    assert!(decode(b"<html>unavailable</html>", 128).is_none());
}

#[test]
fn animated_eicons_follow_frame_delays_and_reject_oversized_canvases() {
    let mut bytes = Vec::new();
    let frames = [60, 130].into_iter().map(|ms| {
        image::Frame::from_parts(
            image::RgbaImage::from_pixel(32, 32, image::Rgba([ms as u8, 0, 0, 255])),
            0,
            0,
            image::Delay::from_numer_denom_ms(ms, 1),
        )
    });
    image::codecs::gif::GifEncoder::new(&mut bytes)
        .encode_frames(frames)
        .unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let icon = Animation::new(rt.block_on(animation(bytes.clone())).unwrap());
    assert_eq!(icon.pixels, 2048);
    assert_eq!(icon.frame(59), (0, 1));
    assert_eq!(icon.frame(60), (1, 130));
    assert_eq!(icon.frame(190), (0, 60));
    bytes[6..8].copy_from_slice(&5000u16.to_le_bytes());
    assert!(rt.block_on(animation(bytes)).is_none());
}

#[test]
fn inline_images_follow_wrapped_glyphs_and_skip_hidden_spoilers() {
    let mut media = Media::default();
    let frame = || DecodedFrame {
        image: ColorImage::new([4, 4], egui::Color32::RED),
        delay: Duration::from_millis(50),
    };
    for key in ["one", "two", "hidden"] {
        media.entries.insert(
            eicon_url(key, true),
            (Instant::now(), Some(Animation::new(vec![frame()]))),
        );
    }
    let mut msg=crate::chat::Message::new("A",
            "🐦 [eicon]one[/eicon][eicon]two[/eicon]\n[eicon]one[/eicon][spoiler][eicon]hidden[/eicon][/spoiler]");
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let output = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.set_max_width(180.);
            msg.show(ui, Some(&mut media), None);
        });
    });
    let tiles: Vec<_> = output
        .shapes
        .into_iter()
        .filter(|s| s.shape.texture_id() != egui::TextureId::default())
        .map(|s| s.shape.visual_bounding_rect())
        .collect();
    assert_eq!(tiles.len(), 3);
    assert!(tiles[2].top() >= tiles[0].bottom());
    assert!(media.entries[&eicon_url("hidden", true)]
        .1
        .as_ref()
        .unwrap()
        .texture
        .is_none());
}

#[test]
fn mosaic_waits_for_every_tile_then_uses_one_clock() {
    let mut media = Media::default();
    let icon = || {
        Animation::new(
            [egui::Color32::RED, egui::Color32::GREEN]
                .map(|color| DecodedFrame {
                    image: ColorImage::new([4, 4], color),
                    delay: Duration::from_millis(100),
                })
                .into(),
        )
    };
    let ctx = egui::Context::default();
    let tiles =
        fchat_bbcode::mosaic::Mosaic::parse("[eicon]one[/eicon][eicon]two[/eicon]").unwrap();
    for name in ["one", "two"] {
        media
            .entries
            .insert(eicon_url(name, true), (Instant::now(), Some(icon())));
        let _ = ctx.run(
            egui::RawInput {
                time: Some(0.15),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    media.mosaic(ui, &tiles, egui::pos2(25., 25.), 32.);
                });
            },
        );
        let one = media.entries[&eicon_url("one", true)].1.as_ref().unwrap();
        if name == "one" {
            assert!(one.first.is_some() && one.texture.is_none());
        } else {
            let two = media.entries[&eicon_url("two", true)].1.as_ref().unwrap();
            assert_eq!(one.texture.as_ref().unwrap().0, 1);
            assert_eq!(two.texture.as_ref().unwrap().0, 1);
        }
    }
}
