//! Smooth SVG silhouette loader and pure-Rust anti-aliased SVG rasterizer
//! (even-odd scanline fill with 4x4 supersampling) for the Measurement Visualiser.
//!
//! Built-in silhouettes live as standard `.svg` files under `assets/silhouettes/`.

mod path;

pub use path::parse_svg_path;

use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use path::tokenize_svg_path;
use std::collections::HashMap;

/// Extract flattened polygon contours from supported SVG elements (`<path>`, `<rect>`,
/// `<circle>`, `<ellipse>`, `<polygon>`, `<polyline>`).
fn extract_svg_contours(svg_text: &str) -> Vec<Vec<[f32; 2]>> {
    let mut contours: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut pos = 0usize;

    while let Some(rel_lt) = svg_text[pos..].find('<') {
        let tag_start = pos + rel_lt;
        let Some(rel_gt) = svg_text[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_gt;
        let tag_body = svg_text[tag_start + 1..tag_end].trim();
        pos = tag_end + 1;

        if tag_body.starts_with('/') || tag_body.starts_with('!') || tag_body.starts_with('?') {
            continue;
        }
        let name_end = tag_body
            .find(|c: char| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(tag_body.len());
        let tag_name = tag_body[..name_end].to_ascii_lowercase();
        let attrs = &tag_body[name_end..];

        match tag_name.as_str() {
            "path" => {
                if let Some(d) = extract_xml_attr(attrs, "d") {
                    contours.extend(parse_svg_path(&d));
                }
            }
            "rect" => {
                let x = extract_xml_attr(attrs, "x")
                    .and_then(|s| parse_svg_num(&s))
                    .unwrap_or(0.0);
                let y = extract_xml_attr(attrs, "y")
                    .and_then(|s| parse_svg_num(&s))
                    .unwrap_or(0.0);
                if let (Some(w), Some(h)) = (
                    extract_xml_attr(attrs, "width").and_then(|s| parse_svg_num(&s)),
                    extract_xml_attr(attrs, "height").and_then(|s| parse_svg_num(&s)),
                ) {
                    if w > 0.0 && h > 0.0 {
                        contours.push(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
                    }
                }
            }
            "circle" => {
                let cx = extract_xml_attr(attrs, "cx")
                    .and_then(|s| parse_svg_num(&s))
                    .unwrap_or(0.0);
                let cy = extract_xml_attr(attrs, "cy")
                    .and_then(|s| parse_svg_num(&s))
                    .unwrap_or(0.0);
                if let Some(r) = extract_xml_attr(attrs, "r").and_then(|s| parse_svg_num(&s)) {
                    if r > 0.0 {
                        contours.push(make_ellipse_contour(cx, cy, r, r, 96));
                    }
                }
            }
            "ellipse" => {
                let cx = extract_xml_attr(attrs, "cx")
                    .and_then(|s| parse_svg_num(&s))
                    .unwrap_or(0.0);
                let cy = extract_xml_attr(attrs, "cy")
                    .and_then(|s| parse_svg_num(&s))
                    .unwrap_or(0.0);
                if let (Some(rx), Some(ry)) = (
                    extract_xml_attr(attrs, "rx").and_then(|s| parse_svg_num(&s)),
                    extract_xml_attr(attrs, "ry").and_then(|s| parse_svg_num(&s)),
                ) {
                    if rx > 0.0 && ry > 0.0 {
                        contours.push(make_ellipse_contour(cx, cy, rx, ry, 96));
                    }
                }
            }
            "polygon" | "polyline" => {
                if let Some(pts_str) = extract_xml_attr(attrs, "points") {
                    let nums: Vec<f32> = tokenize_svg_path(&pts_str)
                        .into_iter()
                        .filter_map(|t| t.parse::<f32>().ok())
                        .collect();
                    let pts: Vec<[f32; 2]> = nums.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
                    if pts.len() >= 3 {
                        contours.push(pts);
                    }
                }
            }
            _ => {}
        }
    }

    contours
}

/// Rasterize an `.svg` silhouette document using its explicit viewBox `(0, 0, vb_w, vb_h)`.
pub fn rasterize_svg_silhouette(
    svg_xml: &str,
    vb_w: f32,
    vb_h: f32,
    target_px_h: usize,
    ink: Color32,
) -> ColorImage {
    let contours = extract_svg_contours(svg_xml);
    rasterize_contours(&contours, 0.0, 0.0, vb_w, vb_h, target_px_h, ink)
}

/// Rasterize a full user-supplied `.svg` document (extracting `<path>`, `<rect>`, `<circle>`,
/// `<ellipse>`, `<polygon>` elements) tightly cropped to its contour bounds so its height
/// matches the configured preset measurement accurately.
pub fn rasterize_svg_document(
    svg_text: &str,
    target_px_h: usize,
    ink: Color32,
) -> Result<ColorImage, String> {
    let contours = extract_svg_contours(svg_text);
    if contours.is_empty() {
        return Err(
            "No supported SVG shapes (<path>, <rect>, <circle>, <ellipse>, <polygon>) found."
                .into(),
        );
    }

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for c in &contours {
        for &[x, y] in c {
            if x.is_finite() && y.is_finite() {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    let bw = max_x - min_x;
    let bh = max_y - min_y;
    if !bw.is_finite() || !bh.is_finite() || bw <= 1e-4 || bh <= 1e-4 {
        return Err("SVG geometry has zero width or height.".into());
    }

    Ok(rasterize_contours(
        &contours,
        min_x,
        min_y,
        bw,
        bh,
        target_px_h,
        ink,
    ))
}

fn make_ellipse_contour(cx: f32, cy: f32, rx: f32, ry: f32, segs: usize) -> Vec<[f32; 2]> {
    (0..segs)
        .map(|i| {
            let a = std::f32::consts::TAU * (i as f32 / segs as f32);
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}

fn parse_svg_num(s: &str) -> Option<f32> {
    let trimmed = s
        .trim()
        .trim_end_matches("px")
        .trim_end_matches("pt")
        .trim_end_matches('%');
    trimmed.parse::<f32>().ok()
}

fn extract_xml_attr(attrs: &str, name: &str) -> Option<String> {
    let bytes = attrs.as_bytes();
    let name_bytes = name.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = &bytes[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        let val_end = i;
        if i < bytes.len() {
            i += 1;
        }
        if key.eq_ignore_ascii_case(name_bytes) {
            return Some(attrs[val_start..val_end].to_string());
        }
    }
    None
}

fn rasterize_contours(
    contours: &[Vec<[f32; 2]>],
    min_x: f32,
    min_y: f32,
    vb_w: f32,
    vb_h: f32,
    target_px_h: usize,
    ink: Color32,
) -> ColorImage {
    let h = target_px_h.max(32);
    let w = ((h as f32) * (vb_w / vb_h)).round().clamp(16.0, 2048.0) as usize;
    let sx = w as f32 / vb_w;
    let sy = h as f32 / vb_h;

    let mut edges: Vec<(f32, f32, f32, f32)> = Vec::new();
    for contour in contours {
        let n = contour.len();
        if n < 3 {
            continue;
        }
        for i in 0..n {
            let a = contour[i];
            let b = contour[(i + 1) % n];
            let (x0, y0) = ((a[0] - min_x) * sx, (a[1] - min_y) * sy);
            let (x1, y1) = ((b[0] - min_x) * sx, (b[1] - min_y) * sy);
            if (y0 - y1).abs() > 1e-5 {
                if y0 < y1 {
                    edges.push((x0, y0, x1, y1));
                } else {
                    edges.push((x1, y1, x0, y0));
                }
            }
        }
    }

    let mut pixels = vec![Color32::TRANSPARENT; w * h];
    let mut row_cov = vec![0u8; w];
    let mut xs: Vec<f32> = Vec::with_capacity(32);

    // 4x4 supersampling for smooth anti-aliased curves
    const SUB: usize = 4;
    let sub_f = SUB as f32;

    for py in 0..h {
        row_cov.fill(0);
        for sy_sub in 0..SUB {
            let sample_y = py as f32 + (sy_sub as f32 + 0.5) / sub_f;
            xs.clear();
            for &(x0, y0, x1, y1) in &edges {
                if sample_y >= y0 && sample_y < y1 {
                    let t = (sample_y - y0) / (y1 - y0);
                    xs.push(x0 + t * (x1 - x0));
                }
            }
            if xs.len() < 2 {
                continue;
            }
            xs.sort_unstable_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let x_start = pair[0].max(0.0);
                let x_end = pair[1].min(w as f32);
                if x_end <= x_start {
                    continue;
                }
                let px_min = x_start.floor() as usize;
                let px_max = (x_end.ceil() as usize).min(w);
                for px in px_min..px_max {
                    for sx_sub in 0..SUB {
                        let sample_x = px as f32 + (sx_sub as f32 + 0.5) / sub_f;
                        if sample_x >= x_start && sample_x < x_end {
                            row_cov[px] = row_cov[px].saturating_add(1);
                        }
                    }
                }
            }
        }

        let row_offset = py * w;
        for px in 0..w {
            let cov = row_cov[px];
            if cov > 0 {
                let alpha = ((cov as u32 * 255 + 8) / 16).min(255) as u8;
                pixels[row_offset + px] =
                    Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), alpha);
            }
        }
    }

    ColorImage {
        size: [w, h],
        pixels,
    }
}

/// Definition of a smooth SVG silhouette loaded from `assets/silhouettes/<key>.svg`.
#[derive(Debug, Clone, Copy)]
pub struct SvgSilhouetteDef {
    pub key: &'static str,
    pub vb_w: f32,
    pub vb_h: f32,
    pub svg_xml: &'static str,
}

impl SvgSilhouetteDef {
    pub fn aspect(&self) -> f32 {
        self.vb_w / self.vb_h
    }
}

const SILHOUETTE_CACHE_ID: &str = "fchat_rs_svg_silhouette_tex_cache";
const SILHOUETTE_RASTER_PX_H: usize = 1024;

/// Release all cached built-in silhouette textures (called when the Visualiser closes).
pub fn clear_silhouette_cache(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<HashMap<&'static str, TextureHandle>>(egui::Id::new(SILHOUETTE_CACHE_ID));
    });
}

/// Get or lazily rasterize & upload a cached `TextureHandle` for an `SvgSilhouetteDef`.
pub fn get_or_rasterize_silhouette(ctx: &egui::Context, def: SvgSilhouetteDef) -> TextureHandle {
    let cache_id = egui::Id::new(SILHOUETTE_CACHE_ID);
    if let Some(existing) = ctx.data(|d| {
        d.get_temp::<HashMap<&'static str, TextureHandle>>(cache_id)
            .and_then(|m| m.get(def.key).cloned())
    }) {
        return existing;
    }

    let ink = Color32::from_rgb(18, 20, 26);
    let img = rasterize_svg_silhouette(
        def.svg_xml,
        def.vb_w,
        def.vb_h,
        SILHOUETTE_RASTER_PX_H,
        ink,
    );
    let outline = crate::visualiser::outline::OutlineProfile::from_color_image(&img);
    let opts = TextureOptions {
        magnification: egui::TextureFilter::Linear,
        minification: egui::TextureFilter::Linear,
        wrap_mode: egui::TextureWrapMode::ClampToEdge,
        mipmap_mode: Some(egui::TextureFilter::Linear),
    };
    let handle = ctx.load_texture(format!("svg_sil:{}", def.key), img, opts);
    crate::visualiser::outline::record_outline_profile(ctx, handle.id(), outline);
    ctx.data_mut(|d| {
        let map = d.get_temp_mut_or_default::<HashMap<&'static str, TextureHandle>>(cache_id);
        map.insert(def.key, handle.clone());
    });
    handle
}

macro_rules! silhouette {
    ($name:ident, $key:literal, $vb_w:expr, $vb_h:expr) => {
        pub const $name: SvgSilhouetteDef = SvgSilhouetteDef {
            key: $key,
            vb_w: $vb_w,
            vb_h: $vb_h,
            svg_xml: include_str!(concat!("../../assets/silhouettes/", $key, ".svg")),
        };
    };
}

// ─── Bundled SVG Silhouettes (`crates/feather-ui/assets/silhouettes/*.svg`) ──

silhouette!(SVG_HUMAN_MALE, "human_male", 100.0, 280.0);
silhouette!(SVG_HUMAN_FEMALE, "human_female", 100.0, 280.0);
silhouette!(SVG_CYLINDER, "cylinder", 64.0, 240.0);
silhouette!(SVG_BOX_PILLAR, "box_pillar", 72.0, 240.0);
silhouette!(SVG_SPHERE, "sphere", 200.0, 200.0);
silhouette!(SVG_SODA_CAN, "soda_can", 110.0, 200.0);
silhouette!(SVG_SMARTPHONE, "smartphone", 100.0, 204.0);
silhouette!(SVG_SODA_BOTTLE, "soda_bottle", 84.0, 240.0);
silhouette!(SVG_SODA_BOTTLE_2L, "soda_bottle_2l", 94.0, 260.0);
silhouette!(SVG_HOUSE_CAT, "house_cat", 200.0, 190.0);
silhouette!(SVG_RULER, "ruler_1ft", 38.0, 260.0);
silhouette!(SVG_BASEBALL_BAT, "baseball_bat", 40.0, 280.0);
silhouette!(SVG_CAR_SEDAN, "car_sedan", 320.0, 116.0);
silhouette!(SVG_DOORWAY, "doorway", 110.0, 240.0);
silhouette!(SVG_SCHOOL_BUS, "school_bus", 320.0, 118.0);
silhouette!(SVG_ELEPHANT, "elephant", 280.0, 200.0);
silhouette!(SVG_GIRAFFE, "giraffe", 160.0, 280.0);
silhouette!(SVG_TWO_STORY_HOUSE, "two_story_house", 240.0, 190.0);
silhouette!(SVG_STATUE_OF_LIBERTY, "statue_of_liberty", 110.0, 280.0);
silhouette!(SVG_BIG_BEN, "big_ben", 66.0, 280.0);
silhouette!(SVG_GREAT_PYRAMID, "great_pyramid", 280.0, 176.0);
silhouette!(SVG_EIFFEL_TOWER, "eiffel_tower", 120.0, 280.0);
silhouette!(SVG_EMPIRE_STATE, "empire_state", 84.0, 280.0);
silhouette!(SVG_PHALLIC, "phallic", 100.0, 300.0);
silhouette!(SVG_PHALLIC_SIDE, "phallic_side", 300.0, 110.0);
silhouette!(SVG_BURJ_KHALIFA, "burj_khalifa", 74.0, 280.0);
silhouette!(SVG_MEASURING_CUP, "measuring_cup", 180.0, 180.0);
silhouette!(SVG_MILK_JUG, "milk_jug", 180.0, 240.0);
silhouette!(SVG_BARREL, "barrel", 160.0, 220.0);
silhouette!(SVG_OLYMPIC_POOL, "olympic_pool", 260.0, 130.0);
silhouette!(SVG_OCEAN, "ocean", 260.0, 130.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_svg_silhouettes_rasterize_cleanly() {
        let all = [
            SVG_HUMAN_MALE,
            SVG_HUMAN_FEMALE,
            SVG_CYLINDER,
            SVG_PHALLIC,
            SVG_PHALLIC_SIDE,
            SVG_BOX_PILLAR,
            SVG_SPHERE,
            SVG_SODA_CAN,
            SVG_SMARTPHONE,
            SVG_SODA_BOTTLE,
            SVG_SODA_BOTTLE_2L,
            SVG_HOUSE_CAT,
            SVG_RULER,
            SVG_BASEBALL_BAT,
            SVG_CAR_SEDAN,
            SVG_DOORWAY,
            SVG_SCHOOL_BUS,
            SVG_ELEPHANT,
            SVG_GIRAFFE,
            SVG_TWO_STORY_HOUSE,
            SVG_STATUE_OF_LIBERTY,
            SVG_BIG_BEN,
            SVG_GREAT_PYRAMID,
            SVG_EIFFEL_TOWER,
            SVG_EMPIRE_STATE,
            SVG_BURJ_KHALIFA,
            SVG_MEASURING_CUP,
            SVG_MILK_JUG,
            SVG_BARREL,
            SVG_OLYMPIC_POOL,
            SVG_OCEAN,
        ];
        let ink = Color32::from_rgb(18, 20, 26);
        for def in all {
            let img = rasterize_svg_silhouette(def.svg_xml, def.vb_w, def.vb_h, 96, ink);
            assert!(
                img.size[0] >= 16 && img.size[1] == 96,
                "bad size for {}",
                def.key
            );
            let opaque = img.pixels.iter().filter(|p| p.a() > 200).count();
            assert!(opaque > 50, "silhouette '{}' rendered empty", def.key);
        }
    }
}
