//! Local orthographic 3D models (penis & foot) for the comparison stage and settings preview.
#[cfg(any(debug_assertions, feature = "dev-tools"))]
pub(crate) mod dev_align;
pub(crate) mod foot;
mod raster;

use super::{outline::OutlineProfile, views::diameter_cm};
use egui::{Color32, ColorImage, Context, Id, TextureHandle};
use fchat_storage::GeneralSettings;
pub use foot::FootPose;
use foot::{get_foot_alignment, FootProjection};
#[cfg(test)]
use foot::set_foot_alignment;
use std::sync::{Arc, Mutex};

pub(crate) const SKIN_TONES: [[u8; 3]; 7] = [
    [250, 217, 193],
    [231, 176, 144],
    [194, 133, 103],
    [164, 100, 75],
    [127, 76, 56],
    [93, 54, 42],
    [65, 39, 34],
];

pub type Tones = [[u8; 3]; 3];

pub fn tones(general: &GeneralSettings) -> Tones {
    character_tones(general, None)
}

pub(super) fn character_tones(general: &GeneralSettings, profile: Option<[u8; 3]>) -> Tones {
    let shaft = profile.unwrap_or(general.visualiser_skin_tone);
    let [r, g, b] = shaft;
    [
        shaft,
        general.visualiser_tip_tone.unwrap_or([
            r.saturating_add(14),
            (g as f32 * 0.84) as u8,
            b.saturating_add(8),
        ]),
        general
            .visualiser_base_tone
            .unwrap_or_else(|| shaft.map(|v| (v as f32 * 0.84) as u8)),
    ]
}

// Perimeter of the OBJ section at Z=0 divided by pi, in export units.
// Cropping the attachment changes length and projected bounds, never girth.
const SHAFT_DIAMETER: f32 = 0.063966106;
const CACHE: &str = "visualiser_obj_views";
const FOOT_CACHE: &str = "visualiser_foot_obj_views";

pub(crate) struct Model {
    aspect: f32,
    horizontal_source: bool,
    height_scale: f32,
    render: Arc<Render>,
}

struct Render {
    texture: TextureHandle,
    outline: OutlineProfile,
}

#[derive(PartialEq, Eq)]
struct RenderKey {
    side: bool,
    level: usize,
    tones: Tones,
}

struct Cache {
    surfaces: [raster::Surface; 2],
    renders: std::collections::VecDeque<(RenderKey, Arc<Render>)>,
}

struct FootCache {
    align_keys: [[u32; 7]; 3],
    surfaces: [Option<raster::Surface>; 3],
    renders: std::collections::VecDeque<([u32; 7], usize, Tones, Arc<Render>)>,
}

type Shared = Arc<Mutex<Cache>>;
type SharedFoot = Arc<Mutex<FootCache>>;

pub(crate) fn clear_cache(ctx: &Context) {
    ctx.data_mut(|data| {
        data.remove::<Shared>(Id::new(CACHE));
        data.remove::<SharedFoot>(Id::new(FOOT_CACHE));
    });
}

impl Model {
    pub fn new(ctx: &Context, cm: f64, width: Option<f64>, side: bool, tones: Tones) -> Self {
        let length = cm.max(0.5);
        let ratio = (diameter_cm(length, width) / length) as f32;
        let id = Id::new(CACHE);
        let shared = ctx.data(|d| d.get_temp::<Shared>(id)).unwrap_or_else(|| {
            let cache = Arc::new(Mutex::new(Cache {
                surfaces: raster::project(),
                renders: Default::default(),
            }));
            ctx.data_mut(|d| d.insert_temp(id, cache.clone()));
            cache
        });
        let mut cache = shared.lock().unwrap();
        let view = side as usize;
        let surface = &cache.surfaces[view];
        let aspect = ratio * surface.width / SHAFT_DIAMETER;
        // Bound cached lighting variants. Geometry always uses the exact ratio.
        let stretch = ratio * surface.length / SHAFT_DIAMETER;
        let level = (stretch * 2.).round().clamp(1., 5.) as usize - 1;
        // Share projections across characters and retain the ten most recent
        // shaded variants (the previous two views × five levels budget).
        let key = RenderKey { side, level, tones };
        let render = if let Some(i) = cache.renders.iter().position(|(k, _)| *k == key) {
            cache.renders.remove(i).unwrap().1
        } else {
            let image = shade(surface, tones, (level + 1) as f32 * 0.5);
            let outline = OutlineProfile::from_color_image(&image);
            let texture = ctx.load_texture(
                CACHE,
                image,
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
            );
            Arc::new(Render { texture, outline })
        };
        cache.renders.push_front((key, render.clone()));
        cache.renders.truncate(10);
        Self {
            aspect,
            horizontal_source: false,
            height_scale: 1.0,
            render,
        }
    }

    /// Render the 3D foot model in `Sole`, `Top`, `SideUp`, or `SideDown` pose,
    /// reusing the shared orthographic shading, outline, and texture cache pipeline.
    pub fn new_foot(
        ctx: &Context,
        pose: FootPose,
        tones: Tones,
        nail_color: Option<[u8; 3]>,
    ) -> Self {
        let proj = pose.projection();
        let skin = tones[0];
        let foot_tones = foot_tones_from_skin(skin, nail_color);
        let align = get_foot_alignment(ctx);
        let view_align = match proj {
            FootProjection::Sole => align.sole,
            FootProjection::Top => align.top,
            FootProjection::Side => align.side,
        };
        let align_key = view_align.key();
        let id = Id::new(FOOT_CACHE);
        let shared = ctx
            .data(|d| d.get_temp::<SharedFoot>(id))
            .unwrap_or_else(|| {
                let cache = Arc::new(Mutex::new(FootCache {
                    align_keys: [[0; 7]; 3],
                    surfaces: [None, None, None],
                    renders: Default::default(),
                }));
                ctx.data_mut(|d| d.insert_temp(id, cache.clone()));
                cache
            });
        let mut cache = shared.lock().unwrap();
        let view = proj as usize;
        if cache.surfaces[view].is_none() || cache.align_keys[view] != align_key {
            cache.surfaces[view] = Some(foot::project_foot(proj, view_align));
            cache.align_keys[view] = align_key;
            cache.renders.retain(|(_, v, _, _)| *v != view);
        }
        let surface = cache.surfaces[view].as_ref().unwrap();
        let raw_ratio = (surface.width / surface.length.max(1e-5)).clamp(0.1, 4.0);
        let (aspect, horizontal_source, height_scale) = match pose {
            FootPose::Sole | FootPose::Top => (raw_ratio, false, 1.0),
            FootPose::SideUp => (raw_ratio, true, 1.0),
            FootPose::SideDown => ((1.0 / raw_ratio).clamp(0.25, 8.0), false, raw_ratio),
        };
        let render = if let Some(i) = cache
            .renders
            .iter()
            .position(|(ak, v, ft, _)| *ak == align_key && *v == view && *ft == foot_tones)
        {
            cache.renders.remove(i).unwrap().3
        } else {
            let image = shade(surface, foot_tones, 1.0);
            let outline = OutlineProfile::from_color_image(&image);
            let tex_name = match proj {
                FootProjection::Sole => "visualiser_foot_sole",
                FootProjection::Top => "visualiser_foot_top",
                FootProjection::Side => "visualiser_foot_side",
            };
            let texture = ctx.load_texture(
                tex_name,
                image,
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
            );
            Arc::new(Render { texture, outline })
        };
        cache
            .renders
            .push_front((align_key, view, foot_tones, render.clone()));
        cache.renders.truncate(16);
        Self {
            aspect,
            horizontal_source,
            height_scale,
            render,
        }
    }

    pub fn aspect(&self) -> f32 {
        self.aspect
    }
    pub fn horizontal_source(&self) -> bool {
        self.horizontal_source
    }
    pub fn height_scale(&self) -> f32 {
        self.height_scale
    }
    pub fn outline(&self) -> OutlineProfile {
        self.render.outline
    }
    pub fn texture(&self) -> &TextureHandle {
        &self.render.texture
    }
}

fn foot_tones_from_skin(skin: [u8; 3], nail_color: Option<[u8; 3]>) -> Tones {
    let lerp =
        |a: u8, b: u8, t: f32| -> u8 { ((a as f32) * (1.0 - t) + (b as f32) * t).round() as u8 };
    // Use explicit FPM nail color when set; otherwise derive a subtle natural nail tone from skin.
    let nail = nail_color.unwrap_or([
        lerp(skin[0], 246, 0.30),
        lerp(skin[1], 224, 0.27),
        lerp(skin[2], 216, 0.25),
    ]);
    let sole = [
        skin[0].saturating_add(10),
        (skin[1] as f32 * 0.94) as u8,
        (skin[2] as f32 * 0.93) as u8,
    ];
    [skin, nail, sole]
}

fn shade(surface: &raster::Surface, tones: Tones, stretch: f32) -> ColorImage {
    let pixels = surface
        .pixels
        .iter()
        .map(|sample| {
            if sample.normal == [0; 3] {
                return Color32::TRANSPARENT;
            }
            let [x, y, z] = sample.normal.map(f32::from);
            // Inverse transpose of the model's radial/axial scale, then a matte ramp.
            let z = z * stretch;
            let light = (-0.48 * x + 0.74 * y + 0.47 * z) / (x * x + y * y + z * z).sqrt();
            let intensity = 0.62 + 0.46 * light.max(0.);
            let [tip, base] = sample.weights.map(|v| v as f32 / 255.);
            let channel = |i: usize| {
                let color = tones[0][i] as f32 * (1. - tip - base)
                    + tones[1][i] as f32 * tip
                    + tones[2][i] as f32 * base;
                (color * intensity).round() as u8
            };
            Color32::from_rgba_unmultiplied(channel(0), channel(1), channel(2), sample.coverage)
        })
        .collect();
    ColorImage {
        size: surface.size,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_views_have_three_regions_and_transparent_background() {
        for surface in raster::project() {
            let image = shade(&surface, [[255, 0, 0], [0, 255, 0], [0, 0, 255]], 1.);
            assert_eq!(image.pixels[0], Color32::TRANSPARENT);
            assert!(image.pixels.iter().any(|c| (1..255).contains(&c.a())));
            let [w, h] = image.size;
            for (row, channel) in [(h / 10, 1), (h / 3, 0), (h * 4 / 5, 2)] {
                assert!(image.pixels[row * w..(row + 1) * w]
                    .iter()
                    .any(|c| c.to_array()[channel] > 120));
            }
        }
    }

    #[test]
    fn measurement_starts_one_quarter_up_the_original_obj() {
        for (surface, width) in raster::project().into_iter().zip([0.08251998, 0.11390074]) {
            assert!((surface.length - 0.3830453 * 0.75).abs() < 1e-6);
            assert!((surface.width - width).abs() < 1e-6);
            let bottom = surface
                .pixels
                .rchunks_exact(raster::SIZE[0])
                .next()
                .unwrap();
            assert!(bottom.iter().any(|sample| sample.normal != [0; 3]));
        }
    }

    #[test]
    fn scaling_reuses_projections_and_releases_them_on_close() {
        let ctx = Context::default();
        let colors = tones(&GeneralSettings::default());
        let auto = Model::new(&ctx, 20., None, false, colors);
        let explicit = Model::new(&ctx, 10., Some(2.8), false, colors);
        assert_eq!(auto.texture().id(), explicit.texture().id());
        assert!((auto.aspect() - explicit.aspect()).abs() < 1e-6);
        let side = Model::new(&ctx, 20., Some(5.), true, colors);
        let wider = Model::new(&ctx, 20., Some(10.), true, colors);
        assert!((side.aspect() * 2. - wider.aspect()).abs() < 1e-6);
        assert_ne!(side.texture().id(), auto.texture().id());
        let mut changed = colors;
        changed[1] = [12, 34, 56];
        let recolored = Model::new(&ctx, 20., None, false, changed);
        assert_ne!(auto.texture().id(), recolored.texture().id());
        let original = Model::new(&ctx, 20., None, false, colors);
        assert_eq!(auto.texture().id(), original.texture().id());
        clear_cache(&ctx);
        assert!(ctx.data(|d| d.get_temp::<Shared>(Id::new(CACHE))).is_none());
    }

    #[test]
    fn foot_model_renders_both_views_updates_on_alignment_and_clears_cache() {
        let ctx = Context::default();
        let colors = tones(&GeneralSettings::default());
        let sole = Model::new_foot(&ctx, FootPose::Sole, colors, None);
        let top = Model::new_foot(&ctx, FootPose::Top, colors, None);
        let side = Model::new_foot(&ctx, FootPose::SideUp, colors, None);
        let side_down = Model::new_foot(&ctx, FootPose::SideDown, colors, None);
        assert!(!sole.horizontal_source());
        assert!(!top.horizontal_source());
        assert!(side.horizontal_source());
        assert!(!side_down.horizontal_source());
        assert!((0.25..0.65).contains(&sole.aspect()));
        assert!((0.25..0.65).contains(&top.aspect()));
        assert!((0.35..0.85).contains(&side.aspect()));
        assert!(side_down.aspect() > 1.0);
        assert!((side_down.aspect() * side_down.height_scale() - 1.0).abs() < 1e-4);
        assert_ne!(sole.texture().id(), top.texture().id());
        assert_ne!(sole.texture().id(), side.texture().id());
        assert_ne!(top.texture().id(), side.texture().id());
        // SideDown reuses the exact cached SideUp texture without re-rasterizing
        assert_eq!(side.texture().id(), side_down.texture().id());

        // Cached reuse for identical alignment & tone
        let sole_again = Model::new_foot(&ctx, FootPose::Sole, colors, None);
        assert_eq!(sole.texture().id(), sole_again.texture().id());

        // Custom nail color produces a distinct shaded texture
        let painted = Model::new_foot(&ctx, FootPose::Sole, colors, Some([220, 30, 70]));
        assert_ne!(sole.texture().id(), painted.texture().id());

        // Live alignment change invalidates and re-projects only the affected view
        let mut align = get_foot_alignment(&ctx);
        align.sole.roll_deg += 8.0;
        set_foot_alignment(&ctx, align);
        let sole_rotated = Model::new_foot(&ctx, FootPose::Sole, colors, None);
        let side_unchanged = Model::new_foot(&ctx, FootPose::SideUp, colors, None);
        assert_ne!(sole.texture().id(), sole_rotated.texture().id());
        assert_eq!(side.texture().id(), side_unchanged.texture().id());

        clear_cache(&ctx);
        assert!(ctx
            .data(|d| d.get_temp::<SharedFoot>(Id::new(FOOT_CACHE)))
            .is_none());
    }
}
