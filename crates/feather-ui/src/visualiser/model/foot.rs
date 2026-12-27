//! 3D Foot OBJ parser, live alignment parameters, and orthographic projection reusing
//! the shared `raster` depth pass and `shade` pipeline.

use super::super::detail::Region;
use super::raster::{rasterize_flat_triangle, resolve_samples, Sample, Surface, V};
use egui::{Context, Id, Vec2};
use std::sync::OnceLock;

/// Upright sole view resolution (heel bottom → toes top).
pub const SOLE_SIZE: [usize; 2] = [448, 896];
/// Horizontal side view resolution (heel left → toes right, ankle top, sole bottom).
pub const SIDE_SIZE: [usize; 2] = [896, 448];

/// Orientation pose of the 3D foot model on the Visualiser stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FootPose {
    /// Upright sole facing camera (heel bottom → toes top).
    #[default]
    Sole,
    /// Upright top-down view looking down while standing (heel bottom → toes top).
    Top,
    /// Side profile standing upright (heel bottom, toes pointing up in vertical stage).
    SideUp,
    /// Side profile resting flat on the ground (sole bottom, ankle top, heel-to-toe horizontally).
    SideDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FootProjection {
    Sole = 0,
    Top = 1,
    Side = 2,
}

impl FootPose {
    pub(super) fn projection(self) -> FootProjection {
        match self {
            Self::Sole => FootProjection::Sole,
            Self::Top => FootProjection::Top,
            Self::SideUp | Self::SideDown => FootProjection::Side,
        }
    }
}

const ALIGN_ID: &str = "visualiser_foot_alignment_v1";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FootViewAlign {
    /// Tilt around horizontal screen axis (degrees).
    pub pitch_deg: f32,
    /// Turn around vertical screen axis (degrees).
    pub yaw_deg: f32,
    /// In-plane rotation around camera axis (degrees).
    pub roll_deg: f32,
    /// Horizontal framing offset in fractions of projected width (`-0.25..=0.25`).
    pub offset_x: f32,
    /// Vertical framing offset in fractions of projected height (`-0.25..=0.25`).
    pub offset_y: f32,
    /// Optional fraction of upper ankle height to crop off (`0.0..=0.5`).
    pub ankle_cut: f32,
    /// Sole view: mirror left/right; Side view: flip medial ↔ lateral side.
    pub flip: bool,
}

impl FootViewAlign {
    pub(super) fn key(self) -> [u32; 7] {
        [
            self.pitch_deg.to_bits(),
            self.yaw_deg.to_bits(),
            self.roll_deg.to_bits(),
            self.offset_x.to_bits(),
            self.offset_y.to_bits(),
            self.ankle_cut.to_bits(),
            self.flip as u32,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FootAlignment {
    pub sole: FootViewAlign,
    pub top: FootViewAlign,
    pub side: FootViewAlign,
}

impl Default for FootAlignment {
    fn default() -> Self {
        Self {
            // Slight natural calibration for Koikatsu FeetMeaty1_Right_Foot.obj:
            // sole has ~4.2 deg heel lift and ~2.5 deg toe-out.
            sole: FootViewAlign {
                pitch_deg: -4.0,
                yaw_deg: 0.0,
                roll_deg: -2.5,
                offset_x: 0.0,
                offset_y: 0.0,
                ankle_cut: 0.0,
                flip: false,
            },
            top: FootViewAlign {
                pitch_deg: 4.0,
                yaw_deg: 0.0,
                roll_deg: 2.5,
                offset_x: 0.0,
                offset_y: 0.0,
                ankle_cut: 0.0,
                flip: false,
            },
            side: FootViewAlign {
                pitch_deg: 0.0,
                yaw_deg: 0.0,
                roll_deg: 4.0,
                offset_x: 0.0,
                offset_y: 0.0,
                ankle_cut: 0.0,
                flip: false,
            },
        }
    }
}

pub fn get_foot_alignment(ctx: &Context) -> FootAlignment {
    ctx.data(|d| d.get_temp::<FootAlignment>(Id::new(ALIGN_ID)))
        .unwrap_or_default()
}

#[cfg(any(debug_assertions, feature = "dev-tools", test))]
pub fn set_foot_alignment(ctx: &Context, align: FootAlignment) {
    ctx.data_mut(|d| d.insert_temp(Id::new(ALIGN_ID), align));
}

struct FootMesh {
    positions: Vec<V>,
    normals: Vec<V>,
    /// `(indices, is_toenail)`
    faces: Vec<([usize; 3], bool)>,
    z_min: f32,
    z_max: f32,
}

fn parsed_mesh() -> &'static FootMesh {
    static MESH: OnceLock<FootMesh> = OnceLock::new();
    MESH.get_or_init(|| {
        let mut positions = Vec::with_capacity(20_000);
        let mut normals = Vec::with_capacity(20_000);
        let mut faces = Vec::with_capacity(37_000);
        let mut is_nail = false;
        for line in include_str!("../../../assets/visualiser/foot.obj").lines() {
            let mut tokens = line.split_whitespace();
            match tokens.next() {
                Some("g") => {
                    is_nail = tokens.next().is_some_and(|g| g.ends_with("_1"));
                }
                Some("v") => {
                    let x: f32 = tokens.next().unwrap().parse().unwrap();
                    let y: f32 = tokens.next().unwrap().parse().unwrap();
                    let z: f32 = tokens.next().unwrap().parse().unwrap();
                    positions.push(V(x, y, z));
                }
                Some("vn") => {
                    let x: f32 = tokens.next().unwrap().parse().unwrap();
                    let y: f32 = tokens.next().unwrap().parse().unwrap();
                    let z: f32 = tokens.next().unwrap().parse().unwrap();
                    normals.push(V(x, y, z).unit());
                }
                Some("f") => {
                    let face: [usize; 3] = std::array::from_fn(|_| {
                        let tok = tokens.next().unwrap();
                        let idx_str = tok.split('/').next().unwrap();
                        idx_str.parse::<usize>().unwrap() - 1
                    });
                    faces.push((face, is_nail));
                }
                _ => {}
            }
        }
        let (mut mn, mut mx) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in &positions {
            mn[0] = mn[0].min(p.0);
            mn[1] = mn[1].min(p.1);
            mn[2] = mn[2].min(p.2);
            mx[0] = mx[0].max(p.0);
            mx[1] = mx[1].max(p.1);
            mx[2] = mx[2].max(p.2);
        }
        let ctr = [
            (mn[0] + mx[0]) * 0.5,
            (mn[1] + mx[1]) * 0.5,
            (mn[2] + mx[2]) * 0.5,
        ];
        for p in &mut positions {
            p.0 -= ctr[0];
            p.1 -= ctr[1];
            p.2 -= ctr[2];
        }
        FootMesh {
            positions,
            normals,
            faces,
            z_min: mn[2] - ctr[2],
            z_max: mx[2] - ctr[2],
        }
    })
}

/// Map centered foot OBJ coords `(x=width, y=toes(-)/heel(+), z=sole(-)/ankle(+))`
/// into our shared `(screen_x, depth_toward_camera, screen_up)` space.
fn map_view(v: V, proj: FootProjection, flip: bool) -> V {
    match proj {
        FootProjection::Side => {
            // Horizontal side view: heel on left (-x), toes on right (+x), sole bottom (-z), ankle top (+z).
            V(-v.1, if flip { -v.0 } else { v.0 }, v.2)
        }
        FootProjection::Sole => {
            // Upright sole view: sole faces camera (+depth = -z), heel bottom (-up), toes top (+up).
            V(if flip { -v.0 } else { v.0 }, -v.2, -v.1)
        }
        FootProjection::Top => {
            // Upright top-down view (looking down while standing): dorsum faces camera (+depth = +z),
            // heel bottom (-up), toes top (+up), big toe on left (-x) for right foot.
            V(if flip { v.0 } else { -v.0 }, v.2, -v.1)
        }
    }
}

/// Apply `(pitch_deg, yaw_deg, roll_deg)` in `(screen_x, depth, screen_up)` space:
/// - `pitch` rotates around `screen_x` (depth ↔ up)
/// - `yaw` rotates around `screen_up` (screen_x ↔ depth)
/// - `roll` rotates around `depth` (screen_x ↔ screen_up, in-plane)
fn rotate_view(v: V, pitch_deg: f32, yaw_deg: f32, roll_deg: f32) -> V {
    let mut x = v.0;
    let mut d = v.1;
    let mut u = v.2;
    if pitch_deg.abs() > 1e-4 {
        let (s, c) = pitch_deg.to_radians().sin_cos();
        let (nd, nu) = (d * c - u * s, d * s + u * c);
        d = nd;
        u = nu;
    }
    if yaw_deg.abs() > 1e-4 {
        let (s, c) = yaw_deg.to_radians().sin_cos();
        let (nx, nd) = (x * c + d * s, -x * s + d * c);
        x = nx;
        d = nd;
    }
    if roll_deg.abs() > 1e-4 {
        let (s, c) = roll_deg.to_radians().sin_cos();
        let (nx, nu) = (x * c - u * s, x * s + u * c);
        x = nx;
        u = nu;
    }
    V(x, d, u)
}

pub(super) fn project_foot(proj: FootProjection, align: FootViewAlign, inline: bool) -> Surface {
    let size = if proj == FootProjection::Side {
        SIDE_SIZE
    } else {
        SOLE_SIZE
    };
    let size = super::projection_size(size, inline);
    project_region(proj, align, Region::whole(size))
}

pub(super) fn project_region(
    proj: FootProjection,
    align: FootViewAlign,
    region: Region,
) -> Surface {
    let mesh = parsed_mesh();
    let is_side = proj == FootProjection::Side;
    let size = region.size;
    let ss_w = size[0] * 2;
    let ss_h = size[1] * 2;
    let z_cut = if align.ankle_cut > 1e-4 {
        mesh.z_max - (mesh.z_max - mesh.z_min) * align.ankle_cut.clamp(0.0, 0.5)
    } else {
        f32::INFINITY
    };

    let transformed_pos: Vec<V> = mesh
        .positions
        .iter()
        .map(|&p| {
            rotate_view(
                map_view(p, proj, align.flip),
                align.pitch_deg,
                align.yaw_deg,
                align.roll_deg,
            )
        })
        .collect();
    let transformed_nrm: Vec<V> = mesh
        .normals
        .iter()
        .map(|&n| {
            rotate_view(
                map_view(n, proj, align.flip),
                align.pitch_deg,
                align.yaw_deg,
                align.roll_deg,
            )
            .unit()
        })
        .collect();

    let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_u, mut max_u) = (f32::INFINITY, f32::NEG_INFINITY);
    for (i, &orig) in mesh.positions.iter().enumerate() {
        if orig.2 <= z_cut {
            let p = transformed_pos[i];
            min_x = min_x.min(p.0);
            max_x = max_x.max(p.0);
            min_u = min_u.min(p.2);
            max_u = max_u.max(p.2);
        }
    }
    let raw_w = (max_x - min_x).max(1e-5);
    let raw_h = (max_u - min_u).max(1e-5);
    // Expanding symmetrically on offset keeps toes/heel from ever clipping out of the frame.
    let pad_x = raw_w * align.offset_x.abs().min(0.4);
    let pad_y = raw_h * align.offset_y.abs().min(0.4);
    let left = min_x - pad_x - align.offset_x.clamp(-0.4, 0.4) * raw_w;
    let right = max_x + pad_x - align.offset_x.clamp(-0.4, 0.4) * raw_w;
    let bottom = min_u - pad_y - align.offset_y.clamp(-0.4, 0.4) * raw_h;
    let top = max_u + pad_y - align.offset_y.clamp(-0.4, 0.4) * raw_h;
    let box_w = (right - left).max(1e-5);
    let box_h = (top - bottom).max(1e-5);

    let screens: Vec<Vec2> = transformed_pos
        .iter()
        .map(|p| region.screen((p.0 - left) / box_w, (top - p.2) / box_h))
        .collect();

    let mut depth = vec![f32::NEG_INFINITY; ss_w * ss_h];
    let mut pixels = vec![Sample::default(); ss_w * ss_h];

    for &(face, is_nail) in &mesh.faces {
        if z_cut.is_finite() && face.iter().all(|&idx| mesh.positions[idx].2 > z_cut) {
            continue;
        }
        // Group 1 is toenails (`weights[0]` = full nail color), subtle sole tint (`weights[1]`) where raw normal points down (-Z).
        let weights = if is_nail {
            [255, 0]
        } else {
            let sole_n =
                -(mesh.normals[face[0]].2 + mesh.normals[face[1]].2 + mesh.normals[face[2]].2)
                    / 3.0;
            let sole_w = ((sole_n - 0.35).clamp(0.0, 0.65) / 0.65 * 140.0).round() as u8;
            [0, sole_w]
        };
        rasterize_flat_triangle(
            face.map(|i| screens[i]),
            face.map(|i| transformed_pos[i].1),
            face.map(|i| transformed_nrm[i]),
            weights,
            ss_w,
            ss_h,
            &mut depth,
            &mut pixels,
        );
    }

    // Convention shared with `Model` and `Artwork`: `length` is heel-to-toe, `width` is cross-thickness.
    let (width, length) = if is_side {
        (box_h, box_w)
    } else {
        (box_w, box_h)
    };
    Surface {
        size,
        width,
        length,
        pixels: resolve_samples(&pixels, size),
    }
}
