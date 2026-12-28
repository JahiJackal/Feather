//! Local orthographic 3D models (penis & foot) for the comparison stage and settings preview.
#[cfg(any(debug_assertions, feature = "dev-tools"))]
pub(crate) mod dev_align;
pub(crate) mod foot;
mod raster;

use super::detail::Region;
use super::{outline::OutlineProfile, views::diameter_cm};
use egui::{Color32, ColorImage, Context, Id, TextureHandle};
use fchat_storage::GeneralSettings;
#[cfg(test)]
use foot::set_foot_alignment;
pub use foot::FootPose;
use foot::{get_foot_alignment, FootProjection};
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
    let mut tones = matched_tones(shaft);
    tones[1] = general.visualiser_tip_tone.unwrap_or(tones[1]);
    tones[2] = general.visualiser_base_tone.unwrap_or(tones[2]);
    tones
}

pub(super) fn matched_tones(shaft: [u8; 3]) -> Tones {
    let [r, g, b] = shaft;
    [
        shaft,
        [
            r.saturating_add(14),
            (g as f32 * 0.84) as u8,
            b.saturating_add(8),
        ],
        shaft.map(|v| (v as f32 * 0.84) as u8),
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
    pub(super) source: Option<Projection>,
}

#[derive(Clone)]
pub(super) struct Projection {
    mesh: Geometry,
    tones: Tones,
    stretch: f32,
}

#[derive(Clone)]
enum Geometry {
    Textured(Arc<raster::Mesh>, bool),
    Foot(FootProjection, foot::FootViewAlign),
}

impl Projection {
    pub(super) fn render(&self, region: Region) -> ColorImage {
        let surface = match &self.mesh {
            Geometry::Textured(mesh, side) => mesh.project(*side, region),
            Geometry::Foot(proj, align) => foot::project_region(*proj, *align, region),
        };
        shade(&surface, self.tones, self.stretch)
    }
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
    mesh: Option<Arc<raster::Mesh>>,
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

fn projection_size(size: [usize; 2], inline: bool) -> [usize; 2] {
    if inline {
        // Chat embeds are at most 276 points tall.
        size.map(|v| v * 384 / size[0].max(size[1]))
    } else {
        size
    }
}

impl Model {
    pub fn new(ctx: &Context, cm: f64, width: Option<f64>, side: bool, tones: Tones) -> Self {
        Self::projected(ctx, cm, width, side, tones, false)
    }

    pub(super) fn projected(
        ctx: &Context,
        cm: f64,
        width: Option<f64>,
        side: bool,
        tones: Tones,
        inline: bool,
    ) -> Self {
        let length = cm.clamp(super::measurements::MIN_CM, super::measurements::MAX_CM);
        let ratio = (diameter_cm(length, width) / length) as f32;
        let id = if inline {
            Id::new("visualiser_inline_obj")
        } else {
            Id::new(CACHE)
        };
        let shared = ctx.data(|d| d.get_temp::<Shared>(id)).unwrap_or_else(|| {
            let mesh = Arc::new(raster::load());
            // Chat can release the mesh and material map once projected.
            let size = projection_size(raster::SIZE, inline);
            let cache = Arc::new(Mutex::new(Cache {
                surfaces: [false, true].map(|side| mesh.project(side, Region::whole(size))),
                mesh: (!inline).then_some(mesh),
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
        let stretch = (level + 1) as f32 * 0.5;
        let key = RenderKey { side, level, tones };
        let render = if let Some(i) = cache.renders.iter().position(|(k, _)| *k == key) {
            cache.renders.remove(i).unwrap().1
        } else {
            let image = shade(surface, tones, stretch);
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
            source: cache.mesh.as_ref().map(|mesh| Projection {
                mesh: Geometry::Textured(mesh.clone(), side),
                tones,
                stretch,
            }),
            render,
        }
    }

    /// Render the 3D foot model in `Sole`, `Top`, `SideUp`, or `SideDown` pose,
    /// reusing the shared orthographic shading, outline, and texture cache pipeline.
    #[cfg(any(debug_assertions, feature = "dev-tools", test))]
    pub fn new_foot(
        ctx: &Context,
        pose: FootPose,
        tones: Tones,
        nail_color: Option<[u8; 3]>,
    ) -> Self {
        Self::projected_foot(ctx, pose, foot_tones_from_skin(tones[0], nail_color), false)
    }

    pub(super) fn projected_foot(
        ctx: &Context,
        pose: FootPose,
        foot_tones: Tones,
        inline: bool,
    ) -> Self {
        let proj = pose.projection();
        let align = get_foot_alignment(ctx);
        let view_align = match proj {
            FootProjection::Sole => align.sole,
            FootProjection::Top => align.top,
            FootProjection::Side => align.side,
        };
        let align_key = view_align.key();
        let id = if inline {
            Id::new("visualiser_inline_foot")
        } else {
            Id::new(FOOT_CACHE)
        };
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
            cache.surfaces[view] = Some(foot::project_foot(proj, view_align, inline));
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
            source: (!inline).then_some(Projection {
                mesh: Geometry::Foot(proj, view_align),
                tones: foot_tones,
                stretch: 1.,
            }),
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

pub(super) fn foot_tones_from_skin(skin: [u8; 3], nail_color: Option<[u8; 3]>) -> Tones {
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
mod tests;
