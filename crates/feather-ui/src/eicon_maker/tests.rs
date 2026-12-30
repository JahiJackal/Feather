//! Unit, export, and egui layout tests for Eicon Studio.

use super::canvas::{
    apply_frame_shape, apply_overlay, best_grid_for_dimensions, compute_crop_rect,
    fit_zoom_for_dimensions, render_cropped_to_canvas, simplify_ratio,
};
use super::process::{run_export, ExportRequest};
use super::{
    parse_hex_rgb, ColorPreset, CropMode, EiconMakerConfig, FrameShape, GridLayout,
    MAX_SIZE_BYTES,
};
use crate::modals::{render_modals, ActiveModal, ModalStates};
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use fchat_storage::{LogStore, ThemeKind};
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, Rgba, RgbaImage};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn make_synthetic_gif(path: &Path, w: u16, h: u16, frame_count: usize) {
    let mut out = File::create(path).unwrap();
    let mut enc = gif::Encoder::new(&mut out, w, h, &[]).unwrap();
    enc.set_repeat(gif::Repeat::Infinite).unwrap();
    for f in 0..frame_count {
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let off = (y * w as usize + x) * 4;
                rgba[off] = ((x * 3 + f * 25) % 256) as u8;
                rgba[off + 1] = ((y * 5 + f * 15) % 256) as u8;
                rgba[off + 2] = (((x + y) * 2) % 256) as u8;
                rgba[off + 3] = 255;
            }
        }
        let mut frame = gif::Frame::from_rgba_speed(w, h, &mut rgba, 10);
        frame.delay = 5;
        enc.write_frame(&frame).unwrap();
    }
}

#[test]
fn exports_2x2_circle_gif_under_limit() {
    let dir = tempfile::tempdir().unwrap();
    let gif_path = dir.path().join("sample.gif");
    make_synthetic_gif(&gif_path, 200, 200, 6);

    let mut cfg = EiconMakerConfig::default();
    cfg.grid = GridLayout::G2x2;
    cfg.frame_shape = FrameShape::Circle;
    cfg.border_color = ColorPreset::Purple;
    cfg.border_width = 5;
    cfg.overlay_color = ColorPreset::Cyan;
    cfg.overlay_opacity = 20;

    let cancel = AtomicBool::new(false);
    let summary = run_export(
        ExportRequest {
            input_path: gif_path,
            output_dir_override: None,
            config: cfg,
        },
        &cancel,
        &|_| {},
    )
    .expect("2x2 circle GIF export should succeed");

    assert_eq!(summary.files.len(), 4);
    assert!(summary.output_dir.ends_with("eicon_output_2x2"));
    for (name, sz) in &summary.files {
        assert!(*sz <= MAX_SIZE_BYTES, "{name} exceeded 499 KB");
        let file_path = summary.output_dir.join(name);
        assert!(file_path.exists());
        let dec = GifDecoder::new(BufReader::new(File::open(&file_path).unwrap())).unwrap();
        let frames = dec.into_frames().collect_frames().unwrap();
        assert_eq!(frames.len(), 6);
        assert_eq!(frames[0].buffer().dimensions(), (100, 100));
        if name == "1.gif" {
            assert_eq!(frames[0].buffer().get_pixel(0, 0)[3], 0);
        }
    }
}

#[test]
fn exports_3x2_square_png_with_border_and_overlay() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("banner.png");
    RgbaImage::from_pixel(300, 200, Rgba([40, 80, 120, 255]))
        .save(&img_path)
        .unwrap();

    let mut cfg = EiconMakerConfig::default();
    cfg.grid = GridLayout::G3x2;
    cfg.frame_shape = FrameShape::Square;
    cfg.border_color = ColorPreset::Custom;
    cfg.border_hex = "#ff0000".to_string();
    cfg.border_width = 4;
    cfg.overlay_color = ColorPreset::White;
    cfg.overlay_opacity = 50;

    let cancel = AtomicBool::new(false);
    let summary = run_export(
        ExportRequest {
            input_path: img_path,
            output_dir_override: None,
            config: cfg,
        },
        &cancel,
        &|_| {},
    )
    .expect("3x2 square PNG export should succeed");

    assert_eq!(summary.files.len(), 6);
    assert!(summary.output_dir.ends_with("eicon_image_output_3x2"));

    let tile1 = image::open(summary.output_dir.join("1.png"))
        .unwrap()
        .into_rgba8();
    assert_eq!(tile1.dimensions(), (100, 100));
    assert_eq!(*tile1.get_pixel(0, 0), Rgba([255, 0, 0, 255]));
    assert_ne!(*tile1.get_pixel(99, 50), Rgba([255, 0, 0, 255]));

    let tile6 = image::open(summary.output_dir.join("6.png"))
        .unwrap()
        .into_rgba8();
    assert_eq!(*tile6.get_pixel(99, 99), Rgba([255, 0, 0, 255]));
}

#[test]
fn rejects_mismatched_aspect_ratio_in_exact_mode_and_succeeds_by_default_in_crop_mode() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("wide.png");
    let img = RgbaImage::from_pixel(300, 100, Rgba([200, 80, 40, 255]));
    img.save(&img_path).unwrap();

    // Default config uses CropMode::Crop and succeeds immediately.
    let default_cfg = EiconMakerConfig::default();
    assert_eq!(default_cfg.crop_mode, CropMode::Crop);

    let cancel = AtomicBool::new(false);
    let summary = run_export(
        ExportRequest {
            input_path: img_path.clone(),
            output_dir_override: None,
            config: default_cfg.clone(),
        },
        &cancel,
        &|_| {},
    )
    .expect("default crop mode should succeed for non-matching aspect ratio");
    assert_eq!(summary.files.len(), 4);
    assert!(summary.output_dir.ends_with("eicon_image_output_2x2"));

    let mut exact_cfg = default_cfg;
    exact_cfg.crop_mode = CropMode::Exact;
    let err = run_export(
        ExportRequest {
            input_path: img_path,
            output_dir_override: None,
            config: exact_cfg,
        },
        &cancel,
        &|_| {},
    )
    .unwrap_err();
    assert!(err.contains("Incorrect aspect ratio"));
}

#[test]
fn rejects_circle_frame_on_non_square_grid() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("rect.png");
    RgbaImage::from_pixel(200, 100, Rgba([10, 20, 30, 255]))
        .save(&img_path)
        .unwrap();

    let mut cfg = EiconMakerConfig::default();
    cfg.grid = GridLayout::G2x1;
    cfg.frame_shape = FrameShape::Circle;

    let cancel = AtomicBool::new(false);
    let err = run_export(
        ExportRequest {
            input_path: img_path,
            output_dir_override: None,
            config: cfg,
        },
        &cancel,
        &|_| {},
    )
    .unwrap_err();
    assert!(err.contains("Circle frame only works with square grids"));
}

#[test]
fn best_grid_for_dimensions_minimizes_crop() {
    // 1:1 square chooses 2x2
    assert_eq!(best_grid_for_dimensions(500, 500), GridLayout::G2x2);
    // 3:2 and 4:3 landscape choose 3x2
    assert_eq!(best_grid_for_dimensions(900, 600), GridLayout::G3x2);
    assert_eq!(best_grid_for_dimensions(800, 600), GridLayout::G3x2);
    // 2:3 and 3:4 portrait choose 2x3
    assert_eq!(best_grid_for_dimensions(600, 900), GridLayout::G2x3);
    assert_eq!(best_grid_for_dimensions(600, 800), GridLayout::G2x3);
    // 16:9 landscape chooses 2x1 (keeps 88.9% vs 84.4% for 3x2)
    assert_eq!(best_grid_for_dimensions(1920, 1080), GridLayout::G2x1);
    // 9:16 portrait chooses 1x2 (keeps 88.9% vs 84.4% for 2x3)
    assert_eq!(best_grid_for_dimensions(1080, 1920), GridLayout::G1x2);
    // 3:1 ultra-wide & 1:3 ultra-tall
    assert_eq!(best_grid_for_dimensions(900, 300), GridLayout::G3x1);
    assert_eq!(best_grid_for_dimensions(300, 900), GridLayout::G1x3);
}

#[test]
fn hex_parsing_ratio_simplification_and_crop_math() {
    assert_eq!(parse_hex_rgb("#a03cff").unwrap(), [0xa0, 0x3c, 0xff]);
    assert!(parse_hex_rgb("a03cff").is_err());
    assert!(parse_hex_rgb("#gggggg").is_err());

    assert_eq!(simplify_ratio(1920, 1080), (16, 9));
    assert_eq!(simplify_ratio(300, 300), (1, 1));

    assert_eq!(
        compute_crop_rect(400, 200, GridLayout::G2x2, 0.0, 0.0, 1.0),
        (100, 0, 200, 200)
    );
    assert_eq!(
        compute_crop_rect(400, 200, GridLayout::G2x2, -1.0, 0.0, 1.0),
        (0, 0, 200, 200)
    );
    assert_eq!(
        compute_crop_rect(400, 200, GridLayout::G2x2, 0.0, 0.0, 2.0),
        (150, 50, 100, 100)
    );
}

#[test]
fn zoom_below_one_fits_wide_image_inside_square_grid_with_transparent_padding() {
    // 300x200 (3:2) image placed inside a 3x3 (300x300) square canvas
    let src = RgbaImage::from_pixel(300, 200, Rgba([120, 180, 240, 255]));
    let fit_z = fit_zoom_for_dimensions(300, 200, GridLayout::G3x3);
    assert!((fit_z - (2.0 / 3.0)).abs() < 0.01, "expected ~0.667, got {fit_z}");

    // Centered at fit_z: fills full width (300px), height=200px centered at y=50..250
    let centered = render_cropped_to_canvas(&src, 300, 300, 0.0, 0.0, fit_z);
    assert_eq!(centered.get_pixel(150, 10)[3], 0, "top margin should be transparent");
    assert_eq!(centered.get_pixel(0, 150)[3], 255, "left edge should reach canvas border");
    assert_eq!(centered.get_pixel(299, 150)[3], 255, "right edge should reach canvas border");
    assert_eq!(centered.get_pixel(150, 290)[3], 0, "bottom margin should be transparent");

    // Panning up (pan_y = 1.0 shifts image to top edge)
    let top = render_cropped_to_canvas(&src, 300, 300, 0.0, 1.0, fit_z);
    assert_eq!(top.get_pixel(150, 10)[3], 255, "top edge filled when panned to top");
    assert_eq!(top.get_pixel(150, 290)[3], 0, "bottom margin transparent when panned to top");

    // Panning down (pan_y = -1.0 shifts image to bottom edge)
    let bottom = render_cropped_to_canvas(&src, 300, 300, 0.0, -1.0, fit_z);
    assert_eq!(bottom.get_pixel(150, 10)[3], 0, "top margin transparent when panned to bottom");
    assert_eq!(bottom.get_pixel(150, 290)[3], 255, "bottom edge filled when panned to bottom");
}

#[test]
fn overlay_and_circle_border_apply_expected_pixels() {
    let mut img = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 255]));
    apply_overlay(&mut img, [200, 100, 0], 50);
    let mid = *img.get_pixel(50, 50);
    assert!((mid[0] as i32 - 100).abs() <= 2);
    assert!((mid[1] as i32 - 50).abs() <= 2);
    assert_eq!(mid[3], 255);

    apply_frame_shape(&mut img, FrameShape::Circle, Some([255, 255, 255]), 5).unwrap();
    assert_eq!(img.get_pixel(0, 0)[3], 0);
    assert_eq!(*img.get_pixel(50, 1), Rgba([255, 255, 255, 255]));
}

#[test]
fn eicon_studio_modal_cards_fill_left_column_and_never_clip_right_column() {
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let logs = LogStore::new(dir.path());
    let mut images = crate::media::ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.path().into(),
    );

    for (font_size, screen_size) in [(14.0, [1280.0, 820.0]), (16.0, [1280.0, 850.0]), (20.0, [1000.0, 720.0])] {
        let ctx = egui::Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        palette.apply_to_egui(&ctx, font_size);
        let mut modals = ModalStates::default();
        modals.active = ActiveModal::EiconMaker;
        modals.eicon_maker.last_output_dir = Some(dir.path().to_path_buf());
        let mut general = Preferences::new(Default::default());
        general.font_size = font_size;

        let mut run = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(screen_size[0], screen_size[1]),
                    )),
                    predicted_dt: 0.5,
                    ..Default::default()
                },
                |ctx| {
                    render_modals(
                        ctx,
                        &mut modals,
                        None,
                        &mut general,
                        &palette,
                        &mut images,
                        &Default::default(),
                        &HashSet::new(),
                        &HashMap::new(),
                        &HashSet::new(),
                        None,
                        &Default::default(),
                        false,
                        &logs,
                        &mut HashSet::new(),
                    );
                },
            )
        };
        run();
        let output = run();

        let modal_rect = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == palette.body_bg && r.rect.width() > 600.0 => {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("Eicon Studio modal rect");

        let card_rects: Vec<egui::Rect> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if r.fill == palette.sidebar_bg && r.rect.width() > 150.0 && r.rect.height() > 50.0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();

        let expected_cards = if font_size <= 16.0 { 6 } else { 5 };
        assert!(
            card_rects.len() >= expected_cards,
            "expected >= {expected_cards} visible cards at {font_size}pt/{screen_size:?}, got {}: {card_rects:?} (modal={modal_rect:?})",
            card_rects.len()
        );

        let inner_right = modal_rect.right() - 14.0;
        let inner_bottom = modal_rect.bottom() - 14.0;
        let mut left_widths = Vec::new();
        for rect in &card_rects {
            assert!(
                rect.right() <= inner_right + 1.5,
                "card {rect:?} clipped past modal inner right {inner_right} at {font_size}pt"
            );
            // Cards inside the scrollable left column may extend below the scroll viewport at 20pt;
            // right-column cards must always fit strictly inside the modal bottom.
            if (rect.left() - (modal_rect.left() + 14.0)).abs() < 6.0 {
                left_widths.push(rect.width());
            } else {
                assert!(
                    rect.bottom() <= inner_bottom + 1.5,
                    "right-column card {rect:?} clipped past modal inner bottom {inner_bottom} at {font_size}pt"
                );
            }
        }
        let expected_left = if font_size <= 16.0 { 4 } else { 3 };
        assert!(
            left_widths.len() >= expected_left,
            "expected >= {expected_left} visible left-column cards at {font_size}pt"
        );
        let min_w = left_widths.iter().copied().fold(f32::INFINITY, f32::min);
        let max_w = left_widths.iter().copied().fold(0.0_f32, f32::max);
        assert!(
            (max_w - min_w) <= 2.0,
            "left cards should have uniform width, got {left_widths:?}"
        );
        assert!(
            min_w >= (modal_rect.width() - 28.0) * 0.50,
            "left cards too narrow ({min_w}px inside {}px modal)",
            modal_rect.width()
        );

        // Verify bottom action buttons ("Generate Eicons" and "Open Output Folder") never clip.
        for label in ["Generate Eicons", "Open Output Folder"] {
            let center = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing action button text '{label}' at {font_size}pt"));
            let btn_rect = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Rect(r) if r.rect.contains(center) && r.rect.height() < 50.0 => {
                        Some(r.rect)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing action button rect '{label}' at {font_size}pt"));
            assert!(
                btn_rect.bottom() <= inner_bottom + 1.0,
                "action button '{label}' {btn_rect:?} clipped past modal inner bottom {inner_bottom} at {font_size}pt"
            );
        }

        // Verify Grid: and Frame: labels sit on the exact same vertical midline and no '?' buttons remain.
        let text_center_y = |needle: &str| -> f32 {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == needle => {
                        Some(t.pos.y + t.galley.size().y * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing label '{needle}' at {font_size}pt"))
        };
        let grid_y = text_center_y("Grid:");
        let frame_y = text_center_y("Frame:");
        let grid_val_y = text_center_y("2x2");
        let frame_val_y = text_center_y("Square");
        assert!(
            (grid_y - frame_y).abs() <= 1.0,
            "Grid: ({grid_y}) and Frame: ({frame_y}) labels not aligned at {font_size}pt"
        );
        assert!(
            (grid_y - grid_val_y).abs() <= 1.5 && (frame_y - frame_val_y).abs() <= 1.5,
            "Labels not vertically centered with ComboBoxes at {font_size}pt: Grid:={grid_y} vs 2x2={grid_val_y}, Frame:={frame_y} vs Square={frame_val_y}"
        );
        assert!(
            !output.shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) => t.galley.text() == "?",
                _ => false,
            }),
            "expected '?' help buttons to be replaced by hover tooltips"
        );
    }
}
