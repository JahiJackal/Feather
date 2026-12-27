//! Orthographic depth pass for both full previews and cropped zoom tiles.
use super::super::detail::Region;
use egui::Vec2;
use image::RgbaImage;

pub const SIZE: [usize; 2] = [384, 1024];
// Calibrated from the bottom of the original OBJ, including its attachment geometry.
const BASE_CUTOFF: f32 = 0.25;

#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub normal: [i8; 3],
    pub weights: [u8; 2],
    pub coverage: u8,
}

pub struct Surface {
    pub size: [usize; 2],
    pub width: f32,
    pub length: f32,
    pub pixels: Vec<Sample>,
}

#[derive(Clone, Copy)]
pub(super) struct V(pub f32, pub f32, pub f32);

impl V {
    pub(super) fn add(self, b: Self, scale: f32) -> Self {
        Self(
            self.0 + b.0 * scale,
            self.1 + b.1 * scale,
            self.2 + b.2 * scale,
        )
    }
    pub(super) fn unit(self) -> Self {
        let len = (self.0 * self.0 + self.1 * self.1 + self.2 * self.2)
            .sqrt()
            .max(1e-12);
        Self(self.0 / len, self.1 / len, self.2 / len)
    }
    fn view(self, side: bool) -> Self {
        if side {
            Self(-self.1, self.0, self.2)
        } else {
            self
        }
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    pos: V,
    normal: V,
    uv: Vec2,
    screen: Vec2,
}

pub(super) struct Mesh {
    positions: Vec<V>,
    normals: Vec<V>,
    uvs: Vec<Vec2>,
    faces: Vec<[usize; 3]>,
    map: RgbaImage,
    top: f32,
    start: f32,
}

pub(super) fn load() -> Mesh {
    // This export has matching position, UV and normal indices at every corner.
    let (mut positions, mut normals, mut uvs, mut faces) = (vec![], vec![], vec![], vec![]);
    for line in include_str!("../../../assets/visualiser/johnson.obj").lines() {
        let mut tokens = line.split_whitespace();
        let kind = tokens.next();
        if kind == Some("f") {
            let face: [usize; 3] = std::array::from_fn(|_| {
                let mut indices = tokens.next().unwrap().split('/');
                let index = indices.next().unwrap();
                assert_eq!(indices.next(), Some(index));
                assert_eq!(indices.next(), Some(index));
                index.parse::<usize>().unwrap() - 1
            });
            assert!(tokens.next().is_none());
            faces.push(face);
            continue;
        }
        let mut number = || tokens.next().unwrap().parse().unwrap();
        match kind {
            Some("v") => positions.push(V(number(), number(), number())),
            Some("vn") => normals.push(V(number(), number(), number())),
            Some("vt") => uvs.push(Vec2::new(number(), number())),
            _ => {}
        }
    }
    // Raw data channels, including alpha. Never premultiply.
    let map = image::load_from_memory(include_bytes!("../../../assets/visualiser/material.png"))
        .unwrap()
        .into_rgba8();
    let (bottom, top) = positions
        .iter()
        .map(|p| p.2)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), z| {
            (lo.min(z), hi.max(z))
        });
    let start = bottom + (top - bottom) * BASE_CUTOFF;
    Mesh {
        positions,
        normals,
        uvs,
        faces,
        map,
        top,
        start,
    }
}

#[cfg(test)]
pub fn project() -> [Surface; 2] {
    let mesh = load();
    [false, true].map(|side| mesh.project(side, Region::whole(SIZE)))
}

impl Mesh {
    pub(super) fn project(&self, side: bool, region: Region) -> Surface {
        let Self {
            positions,
            normals,
            uvs,
            faces,
            map,
            top,
            start,
        } = self;
        let length = top - start;
        let (left, right) = visible_bounds(positions, faces, side, *start);
        let width = right - left;
        let vertices: Vec<_> = positions
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let pos = p.view(side);
                Vertex {
                    pos,
                    normal: normals[i].view(side),
                    uv: uvs[i],
                    screen: region.screen((pos.0 - left) / width, (top - pos.2) / length),
                }
            })
            .collect();
        let size = region.size;
        let [w, h] = size.map(|x| x * 2);
        let mut depth = vec![f32::NEG_INFINITY; w * h];
        let mut pixels = vec![Sample::default(); w * h];
        for face in faces {
            triangle(
                face.map(|i| vertices[i]),
                map,
                [w, h],
                &mut depth,
                &mut pixels,
            );
        }
        drop(depth);
        Surface {
            size,
            width,
            length,
            pixels: resolve_samples(&pixels, size),
        }
    }
}

// Include cut-plane intersections so the visible base fits tightly even
// when the widest point on a triangle lies between two OBJ vertices.
fn visible_bounds(positions: &[V], faces: &[[usize; 3]], side: bool, start: f32) -> (f32, f32) {
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    let mut include = |x: f32| {
        left = left.min(x);
        right = right.max(x);
    };
    for face in faces {
        let [a, b, c] = face.map(|i| positions[i].view(side));
        for (p, q) in [(a, b), (b, c), (c, a)] {
            if p.2 >= start {
                include(p.0);
            }
            if (p.2 >= start) != (q.2 >= start) {
                let t = (start - p.2) / (q.2 - p.2);
                include(p.0 + t * (q.0 - p.0));
            }
        }
    }
    (left, right)
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

fn triangle(
    [a, b, c]: [Vertex; 3],
    map: &RgbaImage,
    [w, h]: [usize; 2],
    depth: &mut [f32],
    pixels: &mut [Sample],
) {
    let origin = a.screen;
    let ab = b.screen - origin;
    let ac = c.screen - origin;
    let area = cross(ab, ac);
    if area.abs() < 1e-6 {
        return;
    }
    let min = origin.min(b.screen).min(c.screen);
    let max = origin.max(b.screen).max(c.screen);
    if max.x <= 0. || max.y <= 0. || min.x >= w as f32 || min.y >= h as f32 {
        return;
    }
    let u = b.uv - a.uv;
    let v = c.uv - a.uv;
    let e = b.pos.add(a.pos, -1.);
    let f = c.pos.add(a.pos, -1.);
    let det = cross(u, v);
    let sign = if det.abs() < 1e-10 { 0. } else { det.signum() };
    let tangent = V(0., 0., 0.).add(e, v.y).add(f, -u.y).unit();
    let bitangent = V(0., 0., 0.).add(f, u.x).add(e, -v.x).unit();
    for y in min.y as usize..(max.y.ceil() as usize).min(h) {
        for x in min.x as usize..(max.x.ceil() as usize).min(w) {
            let delta = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - origin;
            let s = cross(delta, ac) / area;
            let t = cross(ab, delta) / area;
            if s.min(t).min(1. - s - t) < -1e-5 {
                continue;
            }
            let i = y * w + x;
            let z = a.pos.1 + s * e.1 + t * f.1;
            if z <= depth[i] {
                continue;
            }
            depth[i] = z;
            let uv = a.uv + u * s + v * t;
            // Smooth the material map independently of the projected geometry.
            let [r, g, tip, base] = image::imageops::sample_bilinear(
                map,
                uv.x.clamp(0., 1.),
                (1. - uv.y).clamp(0., 1.),
            )
            .expect("embedded material has nonzero dimensions")
            .0;
            let nx = (r as f32 - 127.5) / 127.5;
            let ny = (g as f32 - 127.5) / 127.5;
            let nz = (1. - nx * nx - ny * ny).max(0.).sqrt();
            let n = a
                .normal
                .add(b.normal.add(a.normal, -1.), s)
                .add(c.normal.add(a.normal, -1.), t)
                .unit();
            let n = V(0., 0., 0.)
                .add(n, nz)
                .add(tangent, nx * sign)
                .add(bitangent, ny * sign)
                .unit();
            pixels[i] = Sample {
                normal: [n.0, n.1, n.2].map(|v| (v * 127.).round() as i8),
                weights: [tip, base],
                coverage: 255,
            };
        }
    }
}

// Resolve 2×2 supersampling before caching. Empty samples affect coverage only,
// so the transparent background never darkens an edge or dilutes its masks.
pub(super) fn resolve_samples(samples: &[Sample], size: [usize; 2]) -> Vec<Sample> {
    let ss_w = size[0] * 2;
    let mut pixels = Vec::with_capacity(size[0] * size[1]);
    for rows in samples.chunks_exact(2 * ss_w) {
        for x in (0..ss_w).step_by(2) {
            let mut normal = [0i16; 3];
            let mut weights = [0u16; 2];
            let mut count = 0u16;
            for i in [x, x + 1, x + ss_w, x + ss_w + 1] {
                let sample = rows[i];
                if sample.coverage == 0 {
                    continue;
                }
                count += 1;
                for (sum, n) in normal.iter_mut().zip(sample.normal) {
                    *sum += n as i16;
                }
                for (sum, w) in weights.iter_mut().zip(sample.weights) {
                    *sum += w as u16;
                }
            }
            let divisor = count.max(1);
            pixels.push(Sample {
                normal: normal.map(|sum| (sum / divisor as i16) as i8),
                weights: weights.map(|sum| ((sum + divisor / 2) / divisor) as u8),
                coverage: ((count * 255 + 2) / 4) as u8,
            });
        }
    }
    pixels
}

/// Shared orthographic triangle rasterizer for untextured smooth-normal meshes
/// (e.g. the 3D foot model), writing directly into the same `Sample` buffer used by `shade`.
#[allow(clippy::too_many_arguments)]
pub(super) fn rasterize_flat_triangle(
    screens: [Vec2; 3],
    depths: [f32; 3],
    normals: [V; 3],
    weights: [u8; 2],
    ss_w: usize,
    ss_h: usize,
    depth: &mut [f32],
    pixels: &mut [Sample],
) {
    let origin = screens[0];
    let ab = screens[1] - origin;
    let ac = screens[2] - origin;
    let area = cross(ab, ac);
    if area.abs() < 1e-6 {
        return;
    }
    let min = origin.min(screens[1]).min(screens[2]);
    let max = origin.max(screens[1]).max(screens[2]);
    let y0 = (min.y.floor() as isize).max(0) as usize;
    let y1 = (max.y.ceil() as usize).min(ss_h);
    let x0 = (min.x.floor() as isize).max(0) as usize;
    let x1 = (max.x.ceil() as usize).min(ss_w);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let d_ab = depths[1] - depths[0];
    let d_ac = depths[2] - depths[0];
    let n_ab = normals[1].add(normals[0], -1.0);
    let n_ac = normals[2].add(normals[0], -1.0);
    let inv_area = 1.0 / area;
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        for x in x0..x1 {
            let delta = Vec2::new(x as f32 + 0.5, py) - origin;
            let s = cross(delta, ac) * inv_area;
            let t = cross(ab, delta) * inv_area;
            if s.min(t).min(1.0 - s - t) < -1e-5 {
                continue;
            }
            let i = y * ss_w + x;
            let z = depths[0] + s * d_ab + t * d_ac;
            if z <= depth[i] {
                continue;
            }
            depth[i] = z;
            let n = normals[0].add(n_ab, s).add(n_ac, t).unit();
            pixels[i] = Sample {
                normal: [n.0, n.1, n.2].map(|v| (v * 127.0).round() as i8),
                weights,
                coverage: 255,
            };
        }
    }
}
