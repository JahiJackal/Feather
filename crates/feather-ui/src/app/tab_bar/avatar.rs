use egui::{Sense, Vec2};

/// Paint a profile picture flush with the tab's top, bottom and left edges.
pub(super) fn add_tab_avatar(
    ui: &mut egui::Ui,
    tex: &egui::TextureHandle,
    tex_size: [u32; 2],
    size: f32,
    corner_radius: f32,
) {
    let (slot_rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::empty());
    let radius = corner_radius.round() as u8;
    egui::Image::new((tex.id(), Vec2::splat(size)))
        .uv(avatar_cover_uv(tex_size))
        .corner_radius(egui::CornerRadius {
            nw: radius,
            ne: 0,
            sw: radius,
            se: 0,
        })
        .paint_at(ui, slot_rect);
}

/// Crop a profile picture to cover a square tab slot while keeping its aspect ratio.
fn avatar_cover_uv(tex_size: [u32; 2]) -> egui::Rect {
    let w = tex_size[0].max(1) as f32;
    let h = tex_size[1].max(1) as f32;
    if w > h {
        let crop = (1.0 - h / w) * 0.5;
        egui::Rect::from_min_max(egui::pos2(crop, 0.0), egui::pos2(1.0 - crop, 1.0))
    } else if h > w {
        let crop = (1.0 - w / h) * 0.5;
        egui::Rect::from_min_max(egui::pos2(0.0, crop), egui::pos2(1.0, 1.0 - crop))
    } else {
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_cover_crops_the_longer_image_axis_around_its_center() {
        let square = avatar_cover_uv([100, 100]);
        assert_eq!(square.min, egui::pos2(0.0, 0.0));
        assert_eq!(square.max, egui::pos2(1.0, 1.0));

        let landscape = avatar_cover_uv([200, 100]);
        assert_eq!(landscape.min, egui::pos2(0.25, 0.0));
        assert_eq!(landscape.max, egui::pos2(0.75, 1.0));

        let portrait = avatar_cover_uv([100, 200]);
        assert_eq!(portrait.min, egui::pos2(0.0, 0.25));
        assert_eq!(portrait.max, egui::pos2(1.0, 0.75));

        assert_eq!(avatar_cover_uv([0, 0]), square);
    }
}
