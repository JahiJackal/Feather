//! Smooth SVG silhouette loader and pure-Rust anti-aliased SVG rasterizer
//! (even-odd scanline fill with 4x4 supersampling) for the Measurement Visualiser.
//!
//! Built-in silhouettes live as standard `.svg` files under `assets/silhouettes/`.

mod path;

pub use path::parse_svg_path;

use crate::visualiser::detail::Region;
use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use path::tokenize_svg_path;
use std::collections::HashMap;
use std::sync::Arc;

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
                        contours.push(make_ellipse_contour(cx, cy, r, r, 512));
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
                        contours.push(make_ellipse_contour(cx, cy, rx, ry, 512));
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
    Vector {
        contours,
        min: [0., 0.],
        extent: [vb_w, vb_h],
        ink,
    }
    .preview(target_px_h)
}

/// Parse a full user-supplied `.svg` document (extracting `<path>`, `<rect>`, `<circle>`,
/// `<ellipse>`, `<polygon>` elements) tightly cropped to its contour bounds so its height
/// matches the configured preset measurement accurately.
pub fn parse_document(svg_text: &str, ink: Color32) -> Result<Vector, String> {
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

    Ok(Vector {
        contours,
        min: [min_x, min_y],
        extent: [bw, bh],
        ink,
    })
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

pub struct Vector {
    contours: Vec<Vec<[f32; 2]>>,
    min: [f32; 2],
    extent: [f32; 2],
    ink: Color32,
}

impl Vector {
    pub fn preview(&self, height: usize) -> ColorImage {
        let h = height.max(32);
        let w = ((h as f32) * self.extent[0] / self.extent[1])
            .round()
            .clamp(16., 2048.) as usize;
        self.render(Region::whole([w, h]))
    }

    pub(crate) fn render(&self, region: Region) -> ColorImage {
        let [w, h] = region.size;
        let ink = self.ink;
        let [min_x, min_y] = self.min;
        let sx = region.full[0] as f32 / self.extent[0];
        let sy = region.full[1] as f32 / self.extent[1];
        let [ox, oy] = region.origin.map(|v| v as f32);
        let mut edges: Vec<(f32, f32, f32, f32)> = Vec::new();
        for contour in &self.contours {
            let n = contour.len();
            if n < 3 {
                continue;
            }
            for i in 0..n {
                let a = contour[i];
                let b = contour[(i + 1) % n];
                let (x0, y0) = ((a[0] - min_x) * sx - ox, (a[1] - min_y) * sy - oy);
                let (x1, y1) = ((b[0] - min_x) * sx - ox, (b[1] - min_y) * sy - oy);
                // Keep off-tile X intersections for even-odd fill parity.
                if y0.max(y1) < 0. || y0.min(y1) > h as f32 {
                    continue;
                }
                if (y0 - y1).abs() > 1e-5 {
                    if y0 < y1 {
                        edges.push((x0, y0, x1, y1));
                    } else {
                        edges.push((x1, y1, x0, y0));
                    }
                }
            }
        }

        // Sweep only the edges that cross this sample row. Finer curve
        // subdivision should not multiply the work on every row of a preview.
        edges.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        let mut remaining = edges.as_slice();
        let mut active = Vec::<(f32, f32, f32, f32)>::new();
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
                while let Some((edge, rest)) = remaining.split_first() {
                    if edge.1 > sample_y {
                        break;
                    }
                    active.push(*edge);
                    remaining = rest;
                }
                active.retain(|edge| edge.3 > sample_y);
                for &(x0, y0, x1, y1) in &active {
                    let t = (sample_y - y0) / (y1 - y0);
                    xs.push(x0 + t * (x1 - x0));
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
                    // Count the interior samples in one pass, reserving fractional
                    // coverage for the two boundary pixels.
                    let first = (x_start * sub_f - 0.5).ceil() as usize;
                    let last = (x_end * sub_f - 0.5).ceil() as usize;
                    let px_min = x_start.floor() as usize;
                    let px_max = (x_end.ceil() as usize).min(w);
                    for px in px_min..px_max {
                        let hits = last.min((px + 1) * SUB).saturating_sub(first.max(px * SUB));
                        row_cov[px] = row_cov[px].saturating_add(hits as u8);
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
#[derive(Clone)]
pub struct Silhouette {
    pub texture: TextureHandle,
    pub vector: Arc<Vector>,
}
type Cache = HashMap<&'static str, Silhouette>;

pub fn clear_silhouette_cache(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Cache>(egui::Id::new(SILHOUETTE_CACHE_ID)));
    crate::visualiser::detail::clear(ctx);
}

/// Keep one preview for layout and outlines. Zoom uses the same contours.
pub fn get_or_rasterize_silhouette(ctx: &egui::Context, def: SvgSilhouetteDef) -> Silhouette {
    let id = egui::Id::new(SILHOUETTE_CACHE_ID);
    if let Some(item) =
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(id).get(def.key).cloned())
    {
        return item;
    }
    let vector = Arc::new(Vector {
        contours: extract_svg_contours(def.svg_xml),
        min: [0., 0.],
        extent: [def.vb_w, def.vb_h],
        ink: Color32::WHITE,
    });
    let image = vector.preview(1024);
    let outline = crate::visualiser::outline::OutlineProfile::from_color_image(&image);
    let texture = ctx.load_texture(
        format!("svg_sil:{}", def.key),
        image,
        TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
    );
    crate::visualiser::outline::record_outline_profile(ctx, texture.id(), outline);
    let item = Silhouette { texture, vector };
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Cache>(id)
            .insert(def.key, item.clone())
    });
    item
}

// ─── Bundled SVG Silhouettes (generated from `assets/silhouettes/silhouettes.json`) ──

include!(concat!(env!("OUT_DIR"), "/silhouettes_gen.rs"));

/// Look up a bundled SVG silhouette by its key in `assets/silhouettes/silhouettes.json`.
pub fn by_key(key: &str) -> Option<SvgSilhouetteDef> {
    ALL_SILHOUETTES.iter().copied().find(|s| s.key == key)
}

/// Look up a required bundled SVG silhouette by key, falling back to the first bundled entry.
pub fn require(key: &str) -> SvgSilhouetteDef {
    by_key(key).unwrap_or_else(|| {
        debug_assert!(false, "unknown silhouette key '{key}' in silhouettes.json");
        ALL_SILHOUETTES[0]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_svg_silhouettes_rasterize_cleanly() {
        assert!(!ALL_SILHOUETTES.is_empty());
        let ink = Color32::from_rgb(18, 20, 26);
        for &def in ALL_SILHOUETTES {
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

    #[test]
    fn cropped_vector_matches_full_raster_including_holes() {
        let v = parse_document(
            r#"<path d="M0 0 H100 V100 H0 Z M20 20 H80 V80 H20 Z"/>"#,
            Color32::WHITE,
        )
        .unwrap();
        let full = v.preview(200);
        let crop = v.render(Region {
            full: [200, 200],
            origin: [50, 25],
            size: [65, 70],
        });
        for y in 0..70 {
            for x in 0..65 {
                assert_eq!(crop[(x, y)], full[(x + 50, y + 25)]);
            }
        }
        assert_eq!(crop[(1, 1)], Color32::WHITE);
        assert_eq!(crop[(1, 32)], Color32::TRANSPARENT);
    }
}
