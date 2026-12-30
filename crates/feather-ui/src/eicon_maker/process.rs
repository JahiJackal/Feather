//! Image and animated GIF processing, slicing, and <=499 KB export pipeline.

use super::canvas::{process_single_frame, slice_canvas};
use super::quantize::{build_global_palette, map_frame_to_indices, Palette};
use super::{
    validate_aspect_ratio_dims, validate_frame_shape, CropMode, EiconMakerConfig, GridLayout,
    InputMode, MAX_SIZE_BYTES, MAX_SIZE_KB, TILE_SIZE,
};
use image::codecs::gif::GifDecoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::{AnimationDecoder, ImageEncoder, ImageReader, RgbaImage};
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const FRAME_STEPS: &[usize] = &[1, 2, 3, 4, 5, 6, 8, 10];
const COLOR_COUNTS: &[usize] = &[256, 224, 192, 160, 128, 96, 80, 64, 48, 32, 24, 16];

#[derive(Debug, Clone)]
pub struct ExportRequest {
    pub input_path: PathBuf,
    pub output_dir_override: Option<PathBuf>,
    pub config: EiconMakerConfig,
}

#[derive(Debug, Clone)]
pub struct ExportSummary {
    pub output_dir: PathBuf,
    pub files: Vec<(String, usize)>,
}

/// Resolve the default output directory next to the input file, matching `eiconmaker.py`.
pub fn default_output_dir(input_path: &Path, mode: InputMode, grid: GridLayout) -> PathBuf {
    let parent = input_path.parent().unwrap_or_else(|| Path::new("."));
    let folder = match mode {
        InputMode::Gif => format!("eicon_output_{}", grid.label()),
        InputMode::Image => format!("eicon_image_output_{}", grid.label()),
    };
    parent.join(folder)
}

pub fn run_export(
    req: ExportRequest,
    cancel: &AtomicBool,
    log: &dyn Fn(String),
) -> Result<ExportSummary, String> {
    if !req.input_path.exists() {
        return Err("Input file does not exist.".to_string());
    }
    let Some(mode) = InputMode::detect_from_path(&req.input_path) else {
        return Err(
            "Unsupported file type. Select a .gif, .png, .jpg, .jpeg, or .webp file.".to_string(),
        );
    };

    let mut config = req.config;
    config.sanitize();
    validate_frame_shape(config.frame_shape, config.grid)?;
    let border_rgb = config.resolved_border_rgb()?;
    let overlay_rgb = config.resolved_overlay_rgb()?;

    let output_dir = req
        .output_dir_override
        .unwrap_or_else(|| default_output_dir(&req.input_path, mode, config.grid));

    match mode {
        InputMode::Gif => export_gif(
            &req.input_path,
            &output_dir,
            &config,
            border_rgb,
            overlay_rgb,
            cancel,
            log,
        ),
        InputMode::Image => export_image(
            &req.input_path,
            &output_dir,
            &config,
            border_rgb,
            overlay_rgb,
            log,
        ),
    }
}

fn log_header(
    input_path: &Path,
    output_dir: &Path,
    mode: InputMode,
    config: &EiconMakerConfig,
    log: &dyn Fn(String),
) {
    let fname = input_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("input");
    log(format!("Input: {fname}"));
    log(format!("Detected format: {}", mode.label()));
    log(format!("Grid: {}", config.grid.label()));
    log(format!("Frame: {}", config.frame_shape.label()));
    log(format!("Fit: {}", config.crop_mode.label()));
    log(format!(
        "Border: {} ({}px)",
        config.border_color.label(),
        config.border_width
    ));
    log(format!(
        "Overlay: {} at {}%",
        config.overlay_color.label(),
        config.overlay_opacity
    ));
    log(format!("Output folder: {}", output_dir.display()));
    log(String::new());
}

fn export_image(
    input_path: &Path,
    output_dir: &Path,
    config: &EiconMakerConfig,
    border_rgb: Option<[u8; 3]>,
    overlay_rgb: Option<[u8; 3]>,
    log: &dyn Fn(String),
) -> Result<ExportSummary, String> {
    let img = ImageReader::open(input_path)
        .map_err(|e| format!("Failed to open image: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Failed to detect image format: {e}"))?
        .decode()
        .map_err(|e| format!("Failed to decode image: {e}"))?
        .into_rgba8();

    if config.crop_mode == CropMode::Exact {
        validate_aspect_ratio_dims(img.width(), img.height(), config.grid)?;
    }

    log_header(input_path, output_dir, InputMode::Image, config, log);
    if config.crop_mode == CropMode::Exact {
        log("Aspect ratio validated.".to_string());
    } else {
        log("Cropping to grid aspect ratio.".to_string());
    }
    log("Processing image...".to_string());

    let processed = process_single_frame(&img, config, border_rgb, overlay_rgb)?;
    let parts = slice_canvas(&processed, config.grid);

    let mut encoded: Vec<(String, Vec<u8>)> = Vec::with_capacity(parts.len());
    for (idx, part) in parts.iter().enumerate() {
        let mut buf = Vec::new();
        let encoder = PngEncoder::new_with_quality(
            &mut buf,
            CompressionType::Best,
            PngFilter::Adaptive,
        );
        encoder
            .write_image(
                part.as_raw(),
                part.width(),
                part.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| format!("PNG encoding failed: {e}"))?;
        encoded.push((format!("{}.png", idx + 1), buf));
    }

    let sizes_kb: Vec<String> = encoded
        .iter()
        .map(|(_, b)| format!("{:.2}", b.len() as f64 / 1024.0))
        .collect();
    log(format!("Sizes: [{}] KB", sizes_kb.join(", ")));

    let oversized: Vec<String> = encoded
        .iter()
        .filter(|(_, b)| b.len() > MAX_SIZE_BYTES)
        .map(|(name, b)| format!("{name}: {:.2} KB", b.len() as f64 / 1024.0))
        .collect();
    if !oversized.is_empty() {
        return Err(format!(
            "Could not keep every image under {MAX_SIZE_KB} KB. Oversized files:\n{}",
            oversized.join("\n")
        ));
    }

    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("Could not create output folder: {e}"))?;

    let mut files = Vec::with_capacity(encoded.len());
    for (name, bytes) in encoded {
        let dest = output_dir.join(&name);
        std::fs::write(&dest, &bytes)
            .map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
        files.push((name, bytes.len()));
    }

    log(String::new());
    log("DONE.".to_string());
    log("Generated PNG eicons.".to_string());
    log(String::new());
    for (name, sz) in &files {
        log(format!("{name}: {:.2} KB", *sz as f64 / 1024.0));
    }

    Ok(ExportSummary {
        output_dir: output_dir.to_path_buf(),
        files,
    })
}

fn export_gif(
    gif_path: &Path,
    output_dir: &Path,
    config: &EiconMakerConfig,
    border_rgb: Option<[u8; 3]>,
    overlay_rgb: Option<[u8; 3]>,
    cancel: &AtomicBool,
    log: &dyn Fn(String),
) -> Result<ExportSummary, String> {
    let file = File::open(gif_path).map_err(|e| format!("Failed to open GIF: {e}"))?;
    let decoder = GifDecoder::new(BufReader::new(file))
        .map_err(|e| format!("Failed to decode GIF header: {e}"))?;

    let raw_frames: Vec<image::Frame> = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("Failed to decode GIF frames: {e}"))?;

    if raw_frames.is_empty() {
        return Err("GIF contains no frames.".to_string());
    }

    let first_buf = raw_frames[0].buffer();
    if config.crop_mode == CropMode::Exact {
        validate_aspect_ratio_dims(first_buf.width(), first_buf.height(), config.grid)?;
    }

    log_header(gif_path, output_dir, InputMode::Gif, config, log);
    if config.crop_mode == CropMode::Exact {
        log("Aspect ratio validated.".to_string());
    } else {
        log("Cropping to grid aspect ratio.".to_string());
    }
    log(format!("Processing {} GIF frames...", raw_frames.len()));

    let mut processed_frames = Vec::with_capacity(raw_frames.len());
    let mut durations_ms = Vec::with_capacity(raw_frames.len());

    for raw in raw_frames {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled by user.".to_string());
        }
        let (num, den) = raw.delay().numer_denom_ms();
        let ms = num.checked_div(den).unwrap_or(40);
        let ms = if ms == 0 { 40 } else { ms };
        let processed = process_single_frame(raw.buffer(), config, border_rgb, overlay_rgb)?;
        processed_frames.push(processed);
        durations_ms.push(ms);
    }

    let has_transparency = processed_frames
        .iter()
        .any(|f| f.pixels().any(|p| p[3] < 128));

    log(format!("Frames loaded: {}", processed_frames.len()));
    log("Starting compression loop...".to_string());
    log(String::new());

    let mut best_failed: Option<(usize, usize, Vec<String>)> = None;

    for &frame_step in FRAME_STEPS {
        if frame_step > 1 && processed_frames.len() <= 1 {
            break;
        }
        let (sampled_frames, sampled_durations) =
            sample_frames(&processed_frames, &durations_ms, frame_step);
        let tile_count = config.grid.tile_count();
        let mut sliced_tiles: Vec<Vec<RgbaImage>> =
            (0..tile_count).map(|_| Vec::with_capacity(sampled_frames.len())).collect();
        for frame in &sampled_frames {
            for (idx, tile) in slice_canvas(frame, config.grid).into_iter().enumerate() {
                sliced_tiles[idx].push(tile);
            }
        }

        for &colors in COLOR_COUNTS {
            if cancel.load(Ordering::Relaxed) {
                return Err("Cancelled by user.".to_string());
            }
            log(format!("Trying: {colors} colors | frame_step={frame_step}"));

            let palette = build_global_palette(&sampled_frames, colors, has_transparency);
            let dither = colors >= 48;

            let mut tile_bytes: Vec<Vec<u8>> = Vec::with_capacity(tile_count);
            for tile_seq in &sliced_tiles {
                let bytes = encode_tile_gif(tile_seq, &sampled_durations, &palette, dither)?;
                tile_bytes.push(bytes);
            }

            let sizes_kb: Vec<String> = tile_bytes
                .iter()
                .map(|b| format!("{:.2}", b.len() as f64 / 1024.0))
                .collect();
            log(format!("Sizes: [{}] KB", sizes_kb.join(", ")));

            if tile_bytes.iter().all(|b| b.len() <= MAX_SIZE_BYTES) {
                std::fs::create_dir_all(output_dir)
                    .map_err(|e| format!("Could not create output folder: {e}"))?;
                let mut files = Vec::with_capacity(tile_count);
                for (idx, bytes) in tile_bytes.into_iter().enumerate() {
                    let name = format!("{}.gif", idx + 1);
                    let dest = output_dir.join(&name);
                    let out_file = File::create(&dest)
                        .map_err(|e| format!("Failed creating {}: {e}", dest.display()))?;
                    let mut writer = BufWriter::new(out_file);
                    std::io::Write::write_all(&mut writer, &bytes)
                        .map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
                    files.push((name, bytes.len()));
                }

                log(String::new());
                log("DONE.".to_string());
                log(format!(
                    "Final shared settings: {colors} colors | frame_step={frame_step}"
                ));
                log(String::new());
                for (name, sz) in &files {
                    log(format!("{name}: {:.2} KB", *sz as f64 / 1024.0));
                }

                return Ok(ExportSummary {
                    output_dir: output_dir.to_path_buf(),
                    files,
                });
            }

            best_failed = Some((colors, frame_step, sizes_kb));
        }
    }

    let detail = best_failed
        .map(|(c, s, kb)| format!("{c} colors, frame_step={s}, sizes=[{}] KB", kb.join(", ")))
        .unwrap_or_else(|| "no valid attempt".to_string());
    Err(format!(
        "Could not compress every GIF under {MAX_SIZE_KB} KB. Best last attempt: {detail}"
    ))
}

fn sample_frames(
    frames: &[RgbaImage],
    durations: &[u32],
    frame_step: usize,
) -> (Vec<RgbaImage>, Vec<u32>) {
    let step = frame_step.max(1);
    let mut out_frames = Vec::with_capacity(frames.len().div_ceil(step));
    let mut out_durs = Vec::with_capacity(frames.len().div_ceil(step));
    let mut i = 0;
    while i < frames.len() {
        out_frames.push(frames[i].clone());
        let end = (i + step).min(durations.len());
        let sum_ms: u32 = durations[i..end].iter().copied().sum();
        out_durs.push(sum_ms.max(20));
        i += step;
    }
    (out_frames, out_durs)
}

fn encode_tile_gif(
    frames: &[RgbaImage],
    durations_ms: &[u32],
    palette: &Palette,
    dither: bool,
) -> Result<Vec<u8>, String> {
    let w = TILE_SIZE as usize;
    let h = TILE_SIZE as usize;
    let indexed: Vec<Vec<u8>> = frames
        .iter()
        .map(|f| map_frame_to_indices(f, palette, dither))
        .collect();

    let transparent = palette.transparent_index;
    // Detect if any pixel transitions from opaque -> transparent between consecutive frames.
    // Static transparent masks (like Circle mode on opaque GIFs) never make this transition,
    // allowing tight frame-diff bounding boxes and `DisposalMethod::Keep`.
    let needs_bg_disposal = transparent.is_some_and(|t_idx| {
        indexed.windows(2).any(|pair| {
            pair[0]
                .iter()
                .zip(pair[1].iter())
                .any(|(&prev, &curr)| prev != t_idx && curr == t_idx)
        })
    });

    let mut out = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut out, TILE_SIZE as u16, TILE_SIZE as u16, &palette.rgb)
            .map_err(|e| format!("GIF encoder init failed: {e}"))?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|e| format!("GIF repeat header failed: {e}"))?;

        for (idx, pixels) in indexed.iter().enumerate() {
            let delay_cs = ((durations_ms[idx] + 5) / 10).clamp(2, u16::MAX as u32) as u16;
            if idx == 0 || needs_bg_disposal {
                let mut gf = gif::Frame::from_indexed_pixels(
                    TILE_SIZE as u16,
                    TILE_SIZE as u16,
                    pixels.clone(),
                    transparent,
                );
                gf.delay = delay_cs;
                gf.dispose = if needs_bg_disposal {
                    gif::DisposalMethod::Background
                } else {
                    gif::DisposalMethod::Keep
                };
                encoder
                    .write_frame(&gf)
                    .map_err(|e| format!("GIF frame write failed: {e}"))?;
            } else {
                let prev = &indexed[idx - 1];
                let mut min_x = w;
                let mut min_y = h;
                let mut max_x = 0usize;
                let mut max_y = 0usize;
                for y in 0..h {
                    let row_off = y * w;
                    for x in 0..w {
                        if pixels[row_off + x] != prev[row_off + x] {
                            min_x = min_x.min(x);
                            min_y = min_y.min(y);
                            max_x = max_x.max(x);
                            max_y = max_y.max(y);
                        }
                    }
                }
                if min_x > max_x {
                    // Identical frame: emit a 1x1 unchanged pixel to preserve frame timing cheaply.
                    let mut gf = gif::Frame::from_indexed_pixels(1, 1, vec![pixels[0]], transparent);
                    gf.delay = delay_cs;
                    gf.dispose = gif::DisposalMethod::Keep;
                    encoder
                        .write_frame(&gf)
                        .map_err(|e| format!("GIF frame write failed: {e}"))?;
                } else {
                    let sub_w = max_x - min_x + 1;
                    let sub_h = max_y - min_y + 1;
                    let mut sub_pixels = Vec::with_capacity(sub_w * sub_h);
                    for y in min_y..=max_y {
                        let start = y * w + min_x;
                        if let Some(t_idx) = transparent {
                            for x in 0..sub_w {
                                let p = pixels[start + x];
                                // Unchanged pixels inside the dirty rect can use transparent index
                                // to improve LZW run lengths when `DisposalMethod::Keep` is active.
                                sub_pixels.push(if p == prev[start + x] { t_idx } else { p });
                            }
                        } else {
                            sub_pixels.extend_from_slice(&pixels[start..start + sub_w]);
                        }
                    }
                    let mut gf = gif::Frame::from_indexed_pixels(
                        sub_w as u16,
                        sub_h as u16,
                        sub_pixels,
                        transparent,
                    );
                    gf.left = min_x as u16;
                    gf.top = min_y as u16;
                    gf.delay = delay_cs;
                    gf.dispose = gif::DisposalMethod::Keep;
                    encoder
                        .write_frame(&gf)
                        .map_err(|e| format!("GIF frame write failed: {e}"))?;
                }
            }
        }
    }
    Ok(out)
}
