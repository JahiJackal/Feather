use super::{
    detail::{self, Region, Source, TILE},
    model::Model,
    outline::{get_texture_outline, OutlineProfile},
};
use crate::svg_silhouettes::{Silhouette, Vector};
use egui::{Color32, Mesh, Painter, Pos2, Rect, TextureHandle, TextureId, Vec2};
use std::sync::Arc;

pub(super) enum Artwork {
    Texture(TextureHandle, Option<Arc<Vector>>),
    Silhouette(Silhouette),
    Model(Model),
}

impl Artwork {
    pub fn outline(&self, ctx: &egui::Context) -> OutlineProfile {
        let id = match self {
            Self::Model(model) => return model.outline(),
            Self::Texture(tex, _) => tex.id(),
            Self::Silhouette(svg) => svg.texture.id(),
        };
        get_texture_outline(ctx, id).unwrap_or_else(OutlineProfile::full)
    }

    /// None stands upright. Horizontal stages supply which side holds the base.
    pub fn paint(
        &self,
        painter: &Painter,
        mut rect: Rect,
        from_right: Option<bool>,
        horizontal_source: bool,
        svg_tint: Color32,
    ) {
        let (texture, tint, source) = match self {
            Self::Model(model) => {
                // Keep the rendered girth proportional even if the hit area is wider.
                let size = if from_right.is_some() {
                    egui::vec2(rect.width(), rect.width() * model.aspect())
                } else {
                    egui::vec2(rect.height() * model.aspect(), rect.height())
                };
                rect = Rect::from_center_size(rect.center(), size);
                (
                    model.texture(),
                    Color32::WHITE,
                    model.source.clone().map(Source::Model),
                )
            }
            Self::Texture(tex, svg) => (tex, Color32::WHITE, svg.clone().map(Source::Svg)),
            Self::Silhouette(svg) => (
                &svg.texture,
                svg_tint,
                Some(Source::Svg(svg.vector.clone())),
            ),
        };
        let clip = painter.clip_rect().intersect(rect);
        if !clip.is_positive() || !rect.is_finite() {
            return;
        }
        let view = Mapping::new(rect, from_right, horizontal_source);
        let pixels = view.size() * painter.ctx().pixels_per_point();
        let base = texture.size_vec2();
        if let Some(src) = source.filter(|_| pixels.x > base.x || pixels.y > base.y) {
            view.tiles(painter, clip, pixels, texture.id(), tint, &src);
        } else {
            let unit = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
            view.draw(painter, texture.id(), tint, unit, unit);
        }
    }
}

/// Map the original artwork's axes onto the screen, including 90° turns and flips.
struct Mapping {
    origin: Pos2,
    u: Vec2,
    v: Vec2,
}

impl Mapping {
    fn new(rect: Rect, right: Option<bool>, horizontal: bool) -> Self {
        let [tl, tr, br, bl] = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        let (origin, x, y) = match (right, horizontal) {
            (None, false) | (Some(false), true) => (tl, tr, bl),
            (None, true) | (Some(true), false) => (bl, tl, br),
            (Some(false), false) => (tr, br, tl),
            (Some(true), true) => (tr, tl, br),
        };
        Self {
            origin,
            u: x - origin,
            v: y - origin,
        }
    }

    fn size(&self) -> Vec2 {
        Vec2::new(self.u.length(), self.v.length())
    }

    fn uv(&self, point: Pos2) -> Pos2 {
        let d = point - self.origin;
        Pos2::new(
            d.dot(self.u) / self.u.length_sq(),
            d.dot(self.v) / self.v.length_sq(),
        )
    }

    fn draw(&self, painter: &Painter, id: TextureId, tint: Color32, area: Rect, uv: Rect) {
        let mut mesh = Mesh::with_texture(id);
        mesh.add_rect_with_uv(area, uv, tint);
        for vertex in &mut mesh.vertices {
            vertex.pos = self.origin + self.u * vertex.pos.x + self.v * vertex.pos.y;
        }
        painter.add(egui::Shape::mesh(mesh));
    }

    fn tiles(
        &self,
        painter: &Painter,
        clip: Rect,
        pixels: Vec2,
        base: TextureId,
        tint: Color32,
        src: &Source,
    ) {
        // Round up to reuse tiles across minor layout changes, never downsample
        // a large view just to fit the GPU's maximum texture dimensions.
        let full = [pixels.x, pixels.y]
            .map(|v| (v.ceil().clamp(1., u32::MAX as f32 / 2.) as usize).next_multiple_of(32));
        let visible = Rect::from_two_pos(self.uv(clip.min), self.uv(clip.max));
        let range = |lo: f32, hi: f32, n: usize| {
            let start = (lo.max(0.) * n as f32) as usize / TILE * TILE;
            let end = ((hi.min(1.) * n as f32).ceil() as usize).min(n);
            (start..end).step_by(TILE)
        };
        for y in range(visible.min.y, visible.max.y, full[1]) {
            for x in range(visible.min.x, visible.max.x, full[0]) {
                let start = [x, y];
                let end = [(x + TILE).min(full[0]), (y + TILE).min(full[1])];
                let region = Region::padded(full, start, end);
                let bounds = |r: Region| {
                    let point = |p: [usize; 2]| {
                        Pos2::new(
                            (p[0] - r.origin[0]) as f32 / r.size[0] as f32,
                            (p[1] - r.origin[1]) as f32 / r.size[1] as f32,
                        )
                    };
                    Rect::from_min_max(point(start), point(end))
                };
                let area = bounds(Region::whole(full));
                if let Some(tex) = detail::lookup(painter.ctx(), base, region, src) {
                    self.draw(painter, tex.id(), tint, area, bounds(region));
                } else {
                    self.draw(painter, base, tint, area, area);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotated_and_mirrored_views_select_the_same_source_corners_as_previews() {
        let r = Rect::from_min_size(Pos2::new(-500., 12.), Vec2::new(1024., 256.));
        let corners = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
        let uv = [
            Pos2::ZERO,
            Pos2::new(1., 0.),
            Pos2::new(1., 1.),
            Pos2::new(0., 1.),
        ];
        for (right, horizontal, indices) in [
            (None, false, [0, 1, 2, 3]),
            (None, true, [1, 2, 3, 0]),
            (Some(false), false, [3, 0, 1, 2]),
            (Some(true), false, [1, 2, 3, 0]),
            (Some(false), true, [0, 1, 2, 3]),
            (Some(true), true, [1, 0, 3, 2]),
        ] {
            let m = Mapping::new(r, right, horizontal);
            assert_eq!(corners.map(|p| m.uv(p)), indices.map(|i| uv[i]));
        }
    }
}
