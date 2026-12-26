use super::{
    model::Model,
    outline::{get_texture_outline, OutlineProfile},
};
use egui::{Color32, Mesh, Painter, Pos2, Rect, TextureHandle};

pub(super) enum Artwork {
    Texture(TextureHandle),
    Silhouette(TextureHandle),
    Model(Model),
}

impl Artwork {
    pub fn outline(&self, ctx: &egui::Context) -> OutlineProfile {
        match self {
            Self::Model(model) => model.outline(),
            Self::Texture(tex) | Self::Silhouette(tex) => {
                get_texture_outline(ctx, tex.id()).unwrap_or_else(OutlineProfile::full)
            }
        }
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
        let (texture, tint) = match self {
            Self::Model(model) => {
                // Packing keeps tiny items large enough to click. Keep the rendered
                // girth proportional even when the hit rectangle is wider.
                let size = if from_right.is_some() {
                    egui::vec2(rect.width(), rect.width() * model.aspect())
                } else {
                    egui::vec2(rect.height() * model.aspect(), rect.height())
                };
                rect = Rect::from_center_size(rect.center(), size);
                (model.texture(), Color32::WHITE)
            }
            Self::Texture(tex) => (tex, Color32::WHITE),
            Self::Silhouette(tex) => (tex, svg_tint),
        };
        let mut mesh = Mesh::with_texture(texture.id());
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        let uv = [
            Pos2::ZERO,
            Pos2::new(1., 0.),
            Pos2::new(1., 1.),
            Pos2::new(0., 1.),
        ];
        let order = match (from_right, horizontal_source) {
            (None, false) | (Some(false), true) => [0, 1, 2, 3],
            (None, true) | (Some(true), false) => [1, 2, 3, 0],
            (Some(false), false) => [3, 0, 1, 2],
            (Some(true), true) => [1, 0, 3, 2],
        };
        for (pos, index) in corners.into_iter().zip(order) {
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: uv[index],
                color: tint,
            });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    }
}
