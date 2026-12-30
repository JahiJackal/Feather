//! Frame geometry, cropping, Lanczos resizing, color overlay, Square/Circle framing, and slicing.

use super::{
    EiconMakerConfig, FrameShape, GridLayout, ASPECT_RATIO_TOLERANCE, MAX_BORDER_WIDTH,
    MAX_CROP_ZOOM, MIN_BORDER_WIDTH, MIN_CROP_ZOOM, TILE_SIZE,
};
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

pub fn simplify_ratio(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (width, height);
    }
    let d = gcd(width, height);
    (width / d, height / d)
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

pub fn aspect_ratio_matches(width: u32, height: u32, grid: GridLayout) -> bool {
    if width == 0 || height == 0 {
        return false;
    }
    let input_ratio = width as f64 / height as f64;
    let target_ratio = grid.target_ratio();
    (input_ratio - target_ratio).abs() <= ASPECT_RATIO_TOLERANCE
}

/// Choose the grid layout that retains the largest fraction of the source image area
/// (i.e. crops the least). For square (`1:1`) images this selects `2x2`.
pub fn best_grid_for_dimensions(width: u32, height: u32) -> GridLayout {
    if width == 0 || height == 0 {
        return GridLayout::G2x2;
    }
    let src_ratio = width as f64 / height as f64;
    // Candidate grids with distinct aspect ratios; `2x2` represents 1:1.
    const CANDIDATES: [GridLayout; 7] = [
        GridLayout::G2x2,
        GridLayout::G3x2,
        GridLayout::G2x3,
        GridLayout::G2x1,
        GridLayout::G1x2,
        GridLayout::G3x1,
        GridLayout::G1x3,
    ];
    let mut best = GridLayout::G2x2;
    let mut best_kept = -1.0_f64;
    for grid in CANDIDATES {
        let g = grid.target_ratio();
        let kept = (src_ratio / g).min(g / src_ratio);
        if kept > best_kept + 1e-9 {
            best_kept = kept;
            best = grid;
        }
    }
    best
}

pub fn validate_aspect_ratio_dims(width: u32, height: u32, grid: GridLayout) -> Result<(), String> {
    if aspect_ratio_matches(width, height, grid) {
        return Ok(());
    }
    let (in_w, in_h) = simplify_ratio(width, height);
    let (req_w, req_h) = simplify_ratio(grid.cols(), grid.rows());
    Err(format!(
        "Incorrect aspect ratio.\n\n\
         Selected grid: {}\n\
         Required ratio: {req_w}:{req_h}\n\n\
         Your file size: {width}x{height}\n\
         Your file ratio: {in_w}:{in_h}\n\n\
         Switch Fit to \"Crop to grid\", choose a matching grid, or crop/resize the file first.",
        grid.label()
    ))
}

pub fn validate_frame_shape(frame_shape: FrameShape, grid: GridLayout) -> Result<(), String> {
    if frame_shape == FrameShape::Circle && !grid.is_square() {
        return Err(
            "Circle frame only works with square grids.\n\n\
             Use 1x1, 2x2, or 3x3, or switch Frame back to Square."
                .to_string(),
        );
    }
    Ok(())
}

/// Zoom level (`<= 1.0`) that fits the entire source image inside `grid` without cropping.
pub fn fit_zoom_for_dimensions(src_w: u32, src_h: u32, grid: GridLayout) -> f32 {
    if src_w == 0 || src_h == 0 {
        return 1.0;
    }
    let (cw, ch) = grid.canvas_size();
    let sx = cw as f64 / src_w as f64;
    let sy = ch as f64 / src_h as f64;
    let cover = sx.max(sy);
    let contain = sx.min(sy);
    if cover <= 0.0 {
        return 1.0;
    }
    ((contain / cover) as f32).clamp(MIN_CROP_ZOOM, 1.0)
}

/// Compute `(x, y, w, h)` crop rectangle inside `(src_w, src_h)` matching `grid`'s aspect ratio
/// for cover/zoom-in (`zoom >= 1.0`), controlled by `pan_x` / `pan_y` in `[-1.0, 1.0]`.
#[cfg(test)]
pub fn compute_crop_rect(
    src_w: u32,
    src_h: u32,
    grid: GridLayout,
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
) -> (u32, u32, u32, u32) {
    if src_w == 0 || src_h == 0 {
        return (0, 0, 0, 0);
    }
    let target = grid.target_ratio();
    let src_ratio = src_w as f64 / src_h as f64;
    let zoom = (zoom as f64).clamp(1.0, MAX_CROP_ZOOM as f64);

    let (base_w, base_h) = if src_ratio > target {
        let h = src_h as f64;
        let w = (h * target).min(src_w as f64);
        (w, h)
    } else {
        let w = src_w as f64;
        let h = (w / target).min(src_h as f64);
        (w, h)
    };

    let crop_w = (base_w / zoom).round().clamp(1.0, src_w as f64) as u32;
    let crop_h = (base_h / zoom).round().clamp(1.0, src_h as f64) as u32;
    let slack_x = src_w.saturating_sub(crop_w) as f64;
    let slack_y = src_h.saturating_sub(crop_h) as f64;
    let tx = (pan_x.clamp(-1.0, 1.0) as f64 + 1.0) * 0.5;
    let ty = (pan_y.clamp(-1.0, 1.0) as f64 + 1.0) * 0.5;
    let x = (slack_x * tx).round().clamp(0.0, slack_x) as u32;
    let y = (slack_y * ty).round().clamp(0.0, slack_y) as u32;
    (x, y, crop_w, crop_h)
}

/// Render `raw` onto a `(canvas_w, canvas_h)` canvas at any `zoom` in `[0.25, 4.0]`.
///
/// - At `zoom = 1.0`, the image covers the full canvas (cropping only the longer relative axis).
/// - At `zoom > 1.0`, it zooms in and crops more tightly.
/// - At `zoom < 1.0`, it zooms out so the full width/height can fit inside the grid with
///   transparent padding, while `pan_x`/`pan_y` move the image smoothly in the drag direction.
pub fn render_cropped_to_canvas(
    raw: &RgbaImage,
    canvas_w: u32,
    canvas_h: u32,
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
) -> RgbaImage {
    let (src_w, src_h) = raw.dimensions();
    if src_w == 0 || src_h == 0 || canvas_w == 0 || canvas_h == 0 {
        return RgbaImage::from_pixel(canvas_w.max(1), canvas_h.max(1), Rgba([0, 0, 0, 0]));
    }

    let base_scale = (canvas_w as f64 / src_w as f64).max(canvas_h as f64 / src_h as f64);
    let scale = base_scale * (zoom as f64).clamp(MIN_CROP_ZOOM as f64, MAX_CROP_ZOOM as f64);
    let draw_w = (src_w as f64 * scale).max(1.0);
    let draw_h = (src_h as f64 * scale).max(1.0);

    let px = pan_x.clamp(-1.0, 1.0) as f64;
    let py = pan_y.clamp(-1.0, 1.0) as f64;

    let offset_x = if draw_w >= canvas_w as f64 {
        -(draw_w - canvas_w as f64) * (px + 1.0) * 0.5
    } else {
        (canvas_w as f64 - draw_w) * (1.0 - px) * 0.5
    };
    let offset_y = if draw_h >= canvas_h as f64 {
        -(draw_h - canvas_h as f64) * (py + 1.0) * 0.5
    } else {
        (canvas_h as f64 - draw_h) * (1.0 - py) * 0.5
    };

    let dst_x0 = offset_x.round().clamp(0.0, canvas_w as f64) as u32;
    let dst_y0 = offset_y.round().clamp(0.0, canvas_h as f64) as u32;
    let dst_x1 = (offset_x + draw_w)
        .round()
        .clamp(dst_x0 as f64, canvas_w as f64) as u32;
    let dst_y1 = (offset_y + draw_h)
        .round()
        .clamp(dst_y0 as f64, canvas_h as f64) as u32;
    let dst_w = dst_x1.saturating_sub(dst_x0);
    let dst_h = dst_y1.saturating_sub(dst_y0);

    if dst_w == 0 || dst_h == 0 {
        return RgbaImage::from_pixel(canvas_w, canvas_h, Rgba([0, 0, 0, 0]));
    }

    let src_x0 = (((dst_x0 as f64) - offset_x) / scale)
        .floor()
        .clamp(0.0, (src_w - 1) as f64) as u32;
    let src_y0 = (((dst_y0 as f64) - offset_y) / scale)
        .floor()
        .clamp(0.0, (src_h - 1) as f64) as u32;
    let src_x1 = (((dst_x1 as f64) - offset_x) / scale)
        .ceil()
        .clamp((src_x0 + 1) as f64, src_w as f64) as u32;
    let src_y1 = (((dst_y1 as f64) - offset_y) / scale)
        .ceil()
        .clamp((src_y0 + 1) as f64, src_h as f64) as u32;

    let cropped = imageops::crop_imm(raw, src_x0, src_y0, src_x1 - src_x0, src_y1 - src_y0)
        .to_image();
    let resized = resize_exact(&cropped, dst_w, dst_h);

    if dst_x0 == 0 && dst_y0 == 0 && dst_w == canvas_w && dst_h == canvas_h {
        return resized;
    }

    let mut canvas = RgbaImage::from_pixel(canvas_w, canvas_h, Rgba([0, 0, 0, 0]));
    imageops::replace(&mut canvas, &resized, dst_x0 as i64, dst_y0 as i64);
    canvas
}

/// Resize a single RGBA frame cleanly to the full grid canvas dimensions using Lanczos3.
pub fn resize_exact(frame: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    if frame.width() == width && frame.height() == height {
        return frame.clone();
    }
    imageops::resize(frame, width, height, FilterType::Lanczos3)
}

/// Porter-Duff source-over color overlay (matching Pillow's `Image.alpha_composite`).
pub fn apply_overlay(frame: &mut RgbaImage, color: [u8; 3], opacity: u8) {
    if opacity == 0 {
        return;
    }
    let alpha = ((255.0 * (opacity.min(100) as f32 / 100.0)) as u8) as f32 / 255.0;
    if alpha <= 0.0 {
        return;
    }
    let src_r = color[0] as f32;
    let src_g = color[1] as f32;
    let src_b = color[2] as f32;
    let inv_sa = 1.0 - alpha;

    for px in frame.pixels_mut() {
        if px[3] == 0 {
            continue;
        }
        let da = px[3] as f32 / 255.0;
        let out_a = alpha + da * inv_sa;
        if out_a <= 0.0 {
            *px = Rgba([0, 0, 0, 0]);
            continue;
        }
        let dr = px[0] as f32;
        let dg = px[1] as f32;
        let db = px[2] as f32;
        let out_r = (src_r * alpha + dr * da * inv_sa) / out_a;
        let out_g = (src_g * alpha + dg * da * inv_sa) / out_a;
        let out_b = (src_b * alpha + db * da * inv_sa) / out_a;
        *px = Rgba([
            out_r.round().clamp(0.0, 255.0) as u8,
            out_g.round().clamp(0.0, 255.0) as u8,
            out_b.round().clamp(0.0, 255.0) as u8,
            (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        ]);
    }
}

/// Apply Square border or Circle mask + circular border to the full grid canvas before slicing.
pub fn apply_frame_shape(
    frame: &mut RgbaImage,
    shape: FrameShape,
    border_color: Option<[u8; 3]>,
    border_width: u32,
) -> Result<(), String> {
    let w = frame.width();
    let h = frame.height();
    let bw = border_width.clamp(MIN_BORDER_WIDTH, MAX_BORDER_WIDTH);

    match shape {
        FrameShape::Square => {
            if let Some([r, g, b]) = border_color {
                let col = Rgba([r, g, b, 255]);
                for y in 0..h {
                    let top_or_bot = y < bw || y + bw >= h;
                    for x in 0..w {
                        if top_or_bot || x < bw || x + bw >= w {
                            frame.put_pixel(x, y, col);
                        }
                    }
                }
            }
            Ok(())
        }
        FrameShape::Circle => {
            if w != h {
                return Err(
                    "Circle frame only works with square grids such as 1x1, 2x2, or 3x3."
                        .to_string(),
                );
            }
            let size = w as f32;
            let cx = size * 0.5;
            let cy = size * 0.5;
            let r_outer = size * 0.5;
            let r_inner = (r_outer - bw as f32).max(0.0);
            let r_outer_sq = r_outer * r_outer;
            let r_inner_sq = r_inner * r_inner;
            let border_rgba = border_color.map(|[r, g, b]| Rgba([r, g, b, 255]));

            for y in 0..h {
                let dy = (y as f32 + 0.5) - cy;
                let dy2 = dy * dy;
                for x in 0..w {
                    let dx = (x as f32 + 0.5) - cx;
                    let dist2 = dx * dx + dy2;
                    if dist2 > r_outer_sq {
                        frame.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    } else if let Some(col) = border_rgba {
                        if dist2 >= r_inner_sq {
                            frame.put_pixel(x, y, col);
                        }
                    }
                }
            }
            Ok(())
        }
    }
}

/// Process a single raw frame through crop -> resize -> overlay -> frame shape.
pub fn process_single_frame(
    raw: &RgbaImage,
    config: &EiconMakerConfig,
    border_rgb: Option<[u8; 3]>,
    overlay_rgb: Option<[u8; 3]>,
) -> Result<RgbaImage, String> {
    let (canvas_w, canvas_h) = config.grid.canvas_size();
    let mut canvas = if config.crop_mode == super::CropMode::Crop {
        render_cropped_to_canvas(
            raw,
            canvas_w,
            canvas_h,
            config.crop_pan_x,
            config.crop_pan_y,
            config.crop_zoom,
        )
    } else {
        resize_exact(raw, canvas_w, canvas_h)
    };
    if let Some(color) = overlay_rgb {
        apply_overlay(&mut canvas, color, config.overlay_opacity);
    }
    apply_frame_shape(&mut canvas, config.frame_shape, border_rgb, config.border_width)?;
    Ok(canvas)
}

/// Slice a `(cols * 100) × (rows * 100)` canvas into row-major `100 × 100` tiles.
pub fn slice_canvas(canvas: &RgbaImage, grid: GridLayout) -> Vec<RgbaImage> {
    let mut parts = Vec::with_capacity(grid.tile_count());
    for row in 0..grid.rows() {
        for col in 0..grid.cols() {
            let x = col * TILE_SIZE;
            let y = row * TILE_SIZE;
            parts.push(imageops::crop_imm(canvas, x, y, TILE_SIZE, TILE_SIZE).to_image());
        }
    }
    parts
}
