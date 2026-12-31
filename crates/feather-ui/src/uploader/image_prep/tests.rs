use super::*;
use image::{ImageEncoder, RgbImage, Rgba, RgbaImage};

fn encode(image: DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, format).unwrap();
    data.into_inner()
}

fn sample() -> DynamicImage {
    DynamicImage::ImageRgba8(RgbaImage::from_fn(64, 40, |x, y| {
        Rgba([(x * 3) as u8, (y * 4) as u8, 120, (x * 4) as u8])
    }))
}

#[test]
fn test_generate_test_png() {
    let png = generate_test_png();
    assert_eq!(image::guess_format(&png).unwrap(), ImageFormat::Png);
}

#[test]
fn png_jpeg_and_bmp_become_webp_with_matching_name_and_mime() {
    for (ext, format) in [
        ("PNG", ImageFormat::Png),
        ("jpeg", ImageFormat::Jpeg),
        ("bmp", ImageFormat::Bmp),
    ] {
        let bytes = encode(sample().into_rgb8().into(), format);
        let (name, mime, data) =
            optimize_image_bytes(&format!("my.file.{ext}"), bytes, &Default::default());
        assert_eq!(name, "my.file.webp");
        assert_eq!(mime, "image/webp");
        assert_eq!(image::guess_format(&data).unwrap(), ImageFormat::WebP);
        assert_eq!(
            image::load_from_memory(&data).unwrap().dimensions(),
            (64, 40)
        );
    }
}

#[test]
fn lossy_webp_preserves_alpha_and_lossless_preserves_every_pixel() {
    let original = sample();
    let bytes = encode(original.clone(), ImageFormat::Png);
    for quality in [50, 90, 100] {
        let settings = ImageUploaderSettings {
            webp_quality: quality,
            ..Default::default()
        };
        let (_, mime, data) = optimize_image_bytes("alpha.png", bytes.clone(), &settings);
        assert_eq!(mime, "image/webp");
        let decoded = image::load_from_memory(&data).unwrap().into_rgba8();
        for (before, after) in original.to_rgba8().pixels().zip(decoded.pixels()) {
            assert_eq!(before[3], after[3]);
            if quality == 100 {
                assert_eq!(before, after);
            }
        }
    }
}

#[test]
fn exif_rotation_is_applied_before_encoding() {
    let mut bytes = Vec::new();
    let mut jpeg = image::codecs::jpeg::JpegEncoder::new(&mut bytes);
    // Little-endian TIFF with one orientation field (6 = rotate 90 degrees).
    jpeg.set_exif_metadata(vec![
        73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ])
    .unwrap();
    jpeg.encode_image(&RgbImage::new(50, 30)).unwrap();
    let (_, _, data) = optimize_image_bytes("photo.jpg", bytes, &Default::default());
    assert_eq!(
        image::load_from_memory(&data).unwrap().dimensions(),
        (30, 50)
    );
}

#[test]
fn only_resize_existing_webp_when_needed() {
    let source = encode(DynamicImage::new_rgb8(512, 256), ImageFormat::WebP);
    let unchanged = optimize_image_bytes("original.webp", source.clone(), &Default::default());
    assert_eq!(unchanged.2, source);
    let settings = ImageUploaderSettings {
        max_dimension: 256,
        webp_only_if_smaller: true,
        ..Default::default()
    };
    let (_, mime, data) = optimize_image_bytes("original.webp", source, &settings);
    assert_eq!(mime, "image/webp");
    assert_eq!(
        image::load_from_memory(&data).unwrap().dimensions(),
        (256, 128)
    );
}

#[test]
fn smaller_original_can_win_without_a_resize() {
    let mut settings = ImageUploaderSettings {
        webp_only_if_smaller: true,
        webp_quality: 100,
        ..Default::default()
    };
    // A low-quality JPEG is smaller than a lossless re-encode of the same pixels.
    let image = RgbImage::from_fn(128, 128, |x, y| {
        image::Rgb([(x * y) as u8, x as u8, y as u8])
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 15)
        .encode_image(&image)
        .unwrap();
    let result = optimize_image_bytes("small.jpeg", jpeg.clone(), &settings);
    assert_eq!(
        result,
        ("small.jpeg".into(), "image/jpeg".into(), jpeg.clone())
    );
    settings.webp_only_if_smaller = false;
    let result = optimize_image_bytes("small.jpeg", jpeg.clone(), &settings);
    assert_eq!(result.1, "image/webp");
    assert!(result.2.len() > jpeg.len());
    settings.webp_only_if_smaller = true;
    let bmp = encode(DynamicImage::new_rgb8(128, 128), ImageFormat::Bmp);
    assert_eq!(
        optimize_image_bytes("large.bmp", bmp, &settings).1,
        "image/webp"
    );
}

#[test]
fn opt_out_uses_jpeg_and_keeps_even_subtle_transparency_as_png() {
    let mut settings = ImageUploaderSettings::default();
    settings.webp_disabled_hosts.insert("catbox".into());
    let png = generate_test_png();
    assert_eq!(
        optimize_image_bytes("test.png", png.clone(), &settings).1,
        "image/jpeg"
    );
    let almost_opaque =
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(8, 8, Rgba([50, 60, 70, 254])));
    let (_, mime, data) = optimize_image_bytes(
        "test.png",
        encode(almost_opaque, ImageFormat::Png),
        &settings,
    );
    assert_eq!(mime, "image/png");
    assert_eq!(
        image::load_from_memory(&data).unwrap().get_pixel(0, 0)[3],
        254
    );
    settings.active_provider = "tmpfiles".into();
    assert_eq!(
        optimize_image_bytes("test.png", png.clone(), &settings).1,
        "image/webp"
    );
    settings.optimize_images = false;
    assert_eq!(
        optimize_image_bytes("test.png", png.clone(), &settings).2,
        png
    );
}

#[test]
fn animations_and_invalid_data_survive_both_optimization_modes() {
    let mut apng = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut apng, 2, 2);
        encoder.set_animated(2, 0).unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0; 4]).unwrap();
        writer.write_image_data(&[255; 4]).unwrap();
        writer.finish().unwrap();
    }
    assert!(PngDecoder::new(Cursor::new(&apng))
        .unwrap()
        .is_apng()
        .unwrap());
    let config = webp::WebPConfig::new().unwrap();
    let mut animation = webp::AnimEncoder::new(2, 2, &config);
    animation.add_frame(webp::AnimFrame::from_rgb(&[0; 12], 2, 2, 0));
    animation.add_frame(webp::AnimFrame::from_rgb(&[255; 12], 2, 2, 100));
    let webp = animation.try_encode().unwrap().to_vec();
    assert!(WebPDecoder::new(Cursor::new(&webp))
        .unwrap()
        .has_animation());
    let gif = encode(sample(), ImageFormat::Gif);
    for (name, bytes) in [
        ("animated.png", apng),
        ("animated.webp", webp),
        ("test.gif", gif),
        ("bad.png", vec![0, 1, 2]),
    ] {
        for prefer_webp in [true, false] {
            let settings = ImageUploaderSettings {
                prefer_webp,
                ..Default::default()
            };
            assert_eq!(
                optimize_image_bytes(name, bytes.clone(), &settings),
                (name.into(), mime_for_filename(name).into(), bytes.clone())
            );
        }
    }
}
