use super::outline::OutlineProfile;
use egui::{Pos2, Rect};
/// A figure on the stage whose opaque alpha contour cards should avoid overlapping,
/// while freely using any unoccupied transparent alpha space inside `rect`.
#[derive(Debug, Clone, Copy)]
pub struct StageObstacle {
    pub rect: Rect,
    pub outline: OutlineProfile,
    pub horizontal_source: bool,
    pub from_right: bool,
    pub vertical_stage: bool,
}

impl StageObstacle {
    pub fn solid(rect: Rect) -> Self {
        Self {
            rect,
            outline: OutlineProfile::full(),
            horizontal_source: false,
            from_right: false,
            vertical_stage: true,
        }
    }

    /// Return the topmost opaque point `(x, y)` of this figure on a vertical stage,
    /// ignoring any transparent alpha margin at the top of `self.rect`.
    pub fn opaque_top_anchor(&self) -> Pos2 {
        let bins = super::outline::OUTLINE_BINS;
        if self.horizontal_source {
            // Spun -90° CCW: tip is at u = 1.0 (highest bin), base at u = 0.0 (ground).
            for b in (0..bins).rev() {
                let v0 = self.outline.min_v[b];
                let v1 = self.outline.max_v[b];
                if v0 < v1 {
                    let frac_from_ground = ((b + 1) as f32) / (bins as f32);
                    let y = self.rect.max.y - frac_from_ground * self.rect.height();
                    let x = self.rect.min.x + ((v0 + v1) * 0.5) * self.rect.width();
                    return Pos2::new(x, y);
                }
            }
        } else {
            for b in 0..bins {
                let u0 = self.outline.min_u[b];
                let u1 = self.outline.max_u[b];
                if u0 < u1 {
                    let frac_from_top = (b as f32) / (bins as f32);
                    let y = self.rect.min.y + frac_from_top * self.rect.height();
                    let x = self.rect.min.x + ((u0 + u1) * 0.5) * self.rect.width();
                    return Pos2::new(x, y);
                }
            }
        }
        Pos2::new(self.rect.center().x, self.rect.min.y)
    }

    /// Return the farthest opaque tip point `(x, y)` from where a horizontal item is rooted
    /// (rightmost opaque point when `from_right == false`, leftmost when `from_right == true`),
    /// ignoring any transparent alpha margin past the tip.
    pub fn opaque_tip_anchor(&self) -> Pos2 {
        let bins = super::outline::OUTLINE_BINS;
        if self.horizontal_source {
            for b in (0..bins).rev() {
                let v0 = self.outline.min_v[b];
                let v1 = self.outline.max_v[b];
                if v0 < v1 {
                    let frac_from_base = ((b + 1) as f32) / (bins as f32);
                    let x = if self.from_right {
                        self.rect.max.x - frac_from_base * self.rect.width()
                    } else {
                        self.rect.min.x + frac_from_base * self.rect.width()
                    };
                    let y = self.rect.min.y + ((v0 + v1) * 0.5) * self.rect.height();
                    return Pos2::new(x, y);
                }
            }
        } else {
            for b in 0..bins {
                let u0 = self.outline.min_u[b];
                let u1 = self.outline.max_u[b];
                if u0 < u1 {
                    let frac_from_tip = (b as f32) / (bins as f32);
                    let x = if self.from_right {
                        self.rect.min.x + frac_from_tip * self.rect.width()
                    } else {
                        self.rect.max.x - frac_from_tip * self.rect.width()
                    };
                    let u_mid = (u0 + u1) * 0.5;
                    let rel_y = if self.from_right { 1.0 - u_mid } else { u_mid };
                    let y = self.rect.min.y + rel_y * self.rect.height();
                    return Pos2::new(x, y);
                }
            }
        }
        let x = if self.from_right {
            self.rect.min.x
        } else {
            self.rect.max.x
        };
        Pos2::new(x, self.rect.center().y)
    }

    /// Estimate the opaque pixel area of this obstacle intersecting `card_rect`.
    /// Returns `0.0` when `card_rect` sits completely inside transparent alpha space.
    pub fn opaque_overlap_area(&self, card_rect: Rect) -> f32 {
        let inter = card_rect.intersect(self.rect);
        if !inter.is_positive() {
            return 0.0;
        }
        const SAMPLES: usize = 16;
        let mut area = 0.0_f32;
        if self.vertical_stage {
            let h = self.rect.height().max(1.0);
            let w = self.rect.width().max(1.0);
            let dy = inter.height() / (SAMPLES as f32);
            for s in 0..SAMPLES {
                let y0 = inter.min.y + (s as f32) * dy;
                let y1 = y0 + dy;
                let span = if self.horizontal_source {
                    let u0 = ((self.rect.max.y - y1) / h).clamp(0.0, 1.0);
                    let u1 = ((self.rect.max.y - y0) / h).clamp(0.0, 1.0);
                    self.outline.sample_horizontal_source_range(u0, u1)
                } else {
                    let v0 = ((y0 - self.rect.min.y) / h).clamp(0.0, 1.0);
                    let v1 = ((y1 - self.rect.min.y) / h).clamp(0.0, 1.0);
                    self.outline.sample_rotated_range(v0, v1, false)
                };
                if let Some((rel_l, rel_r)) = span {
                    let ox0 = self.rect.min.x + rel_l * w;
                    let ox1 = self.rect.min.x + rel_r * w;
                    let ov = (inter.max.x.min(ox1) - inter.min.x.max(ox0)).max(0.0);
                    area += ov * dy;
                }
            }
        } else {
            let len = self.rect.width().max(1.0);
            let thick = self.rect.height().max(1.0);
            let dx = inter.width() / (SAMPLES as f32);
            for s in 0..SAMPLES {
                let x0 = inter.min.x + (s as f32) * dx;
                let x1 = x0 + dx;
                let span = if self.horizontal_source {
                    let (u0, u1) = if self.from_right {
                        (
                            1.0 - (x1 - self.rect.min.x) / len,
                            1.0 - (x0 - self.rect.min.x) / len,
                        )
                    } else {
                        ((x0 - self.rect.min.x) / len, (x1 - self.rect.min.x) / len)
                    };
                    self.outline.sample_horizontal_source_range(u0, u1)
                } else {
                    let (v0, v1) = if self.from_right {
                        ((x0 - self.rect.min.x) / len, (x1 - self.rect.min.x) / len)
                    } else {
                        (
                            1.0 - (x1 - self.rect.min.x) / len,
                            1.0 - (x0 - self.rect.min.x) / len,
                        )
                    };
                    self.outline.sample_rotated_range(v0, v1, self.from_right)
                };
                if let Some((rel_t, rel_b)) = span {
                    let oy0 = self.rect.min.y + rel_t * thick;
                    let oy1 = self.rect.min.y + rel_b * thick;
                    let ov = (inter.max.y.min(oy1) - inter.min.y.max(oy0)).max(0.0);
                    area += ov * dx;
                }
            }
        }
        area
    }
}
