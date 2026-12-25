//! Shared slightly-translucent floating measurement cards for all Visualiser stage modes.
//!
//! Each card shows an optional character avatar on the left, bold character/item name on top,
//! and a compact measurement readout below, with automatic non-overlapping placement.

use super::outline::OutlineProfile;
use crate::fonts::bold_font_family;
use egui::{Color32, Pos2, Rect, Stroke, TextureId, Vec2};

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

const CARD_PAD_X: f32 = 8.0;
const CARD_PAD_Y: f32 = 6.0;
const AVATAR_SIZE: f32 = 30.0;
const AVATAR_ONLY_SIZE: f32 = 36.0;
const AVATAR_GAP: f32 = 8.0;
/// Maximum allowed distance (px) a card may drift from its preferred anchor position.
pub const MAX_CARD_DIST_PX: f32 = 90.0;

/// Measured layout of a floating measurement card before painting.
pub struct MeasuredCard {
    pub size: Vec2,
    title_galley: Option<std::sync::Arc<egui::Galley>>,
    sub_galley: Option<std::sync::Arc<egui::Galley>>,
    title_col: Color32,
    sub_col: Color32,
    avatar: Option<TextureId>,
    avatar_only: bool,
    is_target: bool,
}

/// Strip redundant possessive measurement suffixes (`"<Character>'s Height"` -> `"<Character>"`)
/// so measurement cards show just the character's clean name.
fn card_display_title(title: &str) -> &str {
    if let Some((owner, _)) = title.split_once("'s ") {
        let trimmed = owner.trim();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    title
}

/// Measure a translucent measurement card (or a compact profile-pic-only badge when
/// `avatar_only` is `true` and a character avatar is available).
pub fn measure_stage_card(
    painter: &egui::Painter,
    title: &str,
    subtitle: &str,
    avatar: Option<TextureId>,
    is_target: bool,
    avatar_only: bool,
) -> MeasuredCard {
    let ink_col = Color32::from_rgb(18, 20, 26);
    let sub_ink = Color32::from_rgb(76, 84, 98);
    let target_accent = Color32::from_rgb(38, 118, 232);
    let title_col = if is_target { target_accent } else { ink_col };

    if avatar_only && avatar.is_some() {
        return MeasuredCard {
            size: Vec2::splat(AVATAR_ONLY_SIZE + 6.0),
            title_galley: None,
            sub_galley: None,
            title_col,
            sub_col: sub_ink,
            avatar,
            avatar_only: true,
            is_target,
        };
    }

    let title_galley = painter.layout_no_wrap(
        card_display_title(title).to_string(),
        egui::FontId::new(11.5, bold_font_family()),
        title_col,
    );
    let clean_sub = subtitle
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("  •  ");
    let sub_galley = if clean_sub.is_empty() {
        None
    } else {
        Some(painter.layout_no_wrap(
            clean_sub,
            egui::FontId::proportional(10.0),
            sub_ink,
        ))
    };

    let text_w = title_galley
        .size()
        .x
        .max(sub_galley.as_ref().map(|g| g.size().x).unwrap_or(0.0));
    let text_h = title_galley.size().y
        + sub_galley
            .as_ref()
            .map(|g| 2.0 + g.size().y)
            .unwrap_or(0.0);

    let av_w = if avatar.is_some() {
        AVATAR_SIZE + AVATAR_GAP
    } else {
        0.0
    };
    let inner_h = if avatar.is_some() {
        text_h.max(AVATAR_SIZE)
    } else {
        text_h
    };
    let size = Vec2::new(
        (CARD_PAD_X * 2.0 + av_w + text_w).ceil(),
        (CARD_PAD_Y * 2.0 + inner_h).ceil(),
    );

    MeasuredCard {
        size,
        title_galley: Some(title_galley),
        sub_galley,
        title_col,
        sub_col: sub_ink,
        avatar,
        avatar_only: false,
        is_target,
    }
}

/// Resolve a non-overlapping `Rect` for a card near `preferred_min`, clamped inside `bounds`,
/// keeping the card within `MAX_CARD_DIST_PX` of its anchor whenever possible.
///
/// Returns `(rect, clean_nearby)`, where `clean_nearby` is `true` iff the placed card has
/// zero overlap with other cards, zero opaque overlap with figures, and sits within
/// `MAX_CARD_DIST_PX` of `preferred_min`.
pub fn place_card_avoiding_overlaps(
    preferred_min: Pos2,
    size: Vec2,
    bounds: Rect,
    anchor_rect: Rect,
    placed: &[Rect],
    obstacles: &[StageObstacle],
) -> (Rect, bool) {
    let clamp_pos = |p: Pos2| -> Pos2 {
        let max_x = (bounds.max.x - size.x).max(bounds.min.x);
        let max_y = (bounds.max.y - size.y).max(bounds.min.y);
        Pos2::new(p.x.clamp(bounds.min.x, max_x), p.y.clamp(bounds.min.y, max_y))
    };

    let overlap_area = |a: Rect, b: Rect| -> f32 {
        let inter = a.intersect(b);
        if inter.is_positive() {
            inter.width() * inter.height()
        } else {
            0.0
        }
    };

    let pref_clamped = clamp_pos(preferred_min);
    let pref_rect = Rect::from_min_size(pref_clamped, size);

    let mut candidates: Vec<Pos2> = Vec::with_capacity(40);
    candidates.push(pref_clamped);

    // Unoccupied transparent alpha pockets inside the figure's own bounding box
    for (fx, fy) in [
        (0.0_f32, 0.0_f32),
        (1.0, 0.0),
        (0.5, 0.0),
        (0.0, 0.25),
        (1.0, 0.25),
        (0.0, 0.5),
        (1.0, 0.5),
    ] {
        let px = anchor_rect.min.x + fx * (anchor_rect.width() - size.x).max(0.0);
        let py = anchor_rect.min.y + fy * (anchor_rect.height() - size.y).max(0.0);
        candidates.push(clamp_pos(Pos2::new(px, py)));
    }

    // Horizontal & above-top shifts clearing any obstacle that has opaque overlap with preferred
    for obs in obstacles {
        if obs.opaque_overlap_area(pref_rect.expand(2.0)) > 0.0 {
            candidates.push(clamp_pos(Pos2::new(
                obs.rect.min.x - size.x - 6.0,
                pref_clamped.y,
            )));
            candidates.push(clamp_pos(Pos2::new(
                obs.rect.max.x + 6.0,
                pref_clamped.y,
            )));
            candidates.push(clamp_pos(Pos2::new(
                pref_clamped.x,
                obs.rect.min.y - size.y - 6.0,
            )));
        }
    }

    let step_y = size.y + 5.0;
    for k in 1..=3 {
        let dy = (k as f32) * step_y;
        candidates.push(clamp_pos(Pos2::new(pref_clamped.x, pref_clamped.y - dy)));
        candidates.push(clamp_pos(Pos2::new(
            pref_clamped.x - size.x * 0.45,
            pref_clamped.y - dy,
        )));
        candidates.push(clamp_pos(Pos2::new(
            pref_clamped.x + size.x * 0.45,
            pref_clamped.y - dy,
        )));
        candidates.push(clamp_pos(Pos2::new(pref_clamped.x, pref_clamped.y + dy)));
    }

    let mut best_rect = pref_rect;
    let mut best_score = f32::INFINITY;
    let mut best_clean_nearby = false;
    for cand_pos in candidates {
        let rect = Rect::from_min_size(cand_pos, size);
        let card_pen: f32 = placed
            .iter()
            .map(|&r| overlap_area(rect.expand(2.0), r))
            .sum();
        let obs_pen: f32 = obstacles
            .iter()
            .map(|obs| obs.opaque_overlap_area(rect.expand(2.0)))
            .sum();
        let dist = (cand_pos.x - pref_clamped.x).hypot(cand_pos.y - pref_clamped.y);
        let over_dist = (dist - MAX_CARD_DIST_PX).max(0.0);
        // Strongly penalize exceeding MAX_CARD_DIST_PX so cards never wander far from their object.
        let score = card_pen * 10_000.0 + over_dist * 5_000.0 + obs_pen * 300.0 + dist;
        let clean_nearby = card_pen == 0.0 && obs_pen == 0.0 && dist <= MAX_CARD_DIST_PX;
        if score < best_score {
            best_score = score;
            best_rect = rect;
            best_clean_nearby = clean_nearby;
            if clean_nearby && dist < 0.5 {
                return (rect, true);
            }
        }
    }

    (best_rect, best_clean_nearby)
}

/// Paint a slightly translucent measurement card (or compact profile-pic-only badge) at `rect`.
pub fn paint_stage_card(painter: &egui::Painter, rect: Rect, card: MeasuredCard) {
    let target_accent = Color32::from_rgb(38, 118, 232);
    let border = if card.is_target {
        Color32::from_rgba_unmultiplied(target_accent.r(), target_accent.g(), target_accent.b(), 185)
    } else {
        Color32::from_rgba_unmultiplied(176, 184, 198, 200)
    };

    if card.avatar_only {
        if let Some(av_tex) = card.avatar {
            let av_rect = Rect::from_center_size(rect.center(), Vec2::splat(AVATAR_ONLY_SIZE));
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.rect_filled(
                av_rect.translate(Vec2::new(0.0, 2.0)),
                6.0,
                Color32::from_black_alpha(26),
            );
            painter.image(av_tex, av_rect, uv, Color32::WHITE);
            painter.rect_stroke(
                av_rect,
                6.0,
                Stroke::new(if card.is_target { 2.0_f32 } else { 1.2_f32 }, border),
                egui::StrokeKind::Outside,
            );
        }
        return;
    }

    let fill = Color32::from_rgba_unmultiplied(255, 255, 255, 212);
    // Subtle soft shadow
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 2.0)),
        8.0,
        Color32::from_black_alpha(18),
    );
    painter.rect(
        rect,
        8.0,
        fill,
        Stroke::new(if card.is_target { 1.3_f32 } else { 1.0_f32 }, border),
        egui::StrokeKind::Inside,
    );

    let mut content_x = rect.min.x + CARD_PAD_X;
    if let Some(av_tex) = card.avatar {
        let av_y = rect.center().y - AVATAR_SIZE * 0.5;
        let av_rect = Rect::from_min_size(Pos2::new(content_x, av_y), Vec2::splat(AVATAR_SIZE));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(av_tex, av_rect, uv, Color32::WHITE);
        painter.rect_stroke(
            av_rect,
            4.0,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(160, 170, 185, 160)),
            egui::StrokeKind::Inside,
        );
        content_x += AVATAR_SIZE + AVATAR_GAP;
    }

    if let Some(title_g) = card.title_galley {
        let title_h = title_g.size().y;
        let text_h = title_h
            + card
                .sub_galley
                .as_ref()
                .map(|g| 2.0 + g.size().y)
                .unwrap_or(0.0);
        let mut ty = rect.center().y - text_h * 0.5;
        painter.galley(Pos2::new(content_x, ty), title_g, card.title_col);
        ty += title_h + 2.0;
        if let Some(sub_g) = card.sub_galley {
            painter.galley(Pos2::new(content_x, ty), sub_g, card.sub_col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualiser::outline::OUTLINE_BINS;

    #[test]
    fn card_tucks_into_unoccupied_alpha_pocket_inside_image() {
        // Image occupies [100..300, 100..400], but opaque pixels are only in the right half
        // (u in 0.6..1.0), leaving a wide unoccupied alpha pocket on the left side (x in 100..220).
        let outline = OutlineProfile {
            min_u: [0.6; OUTLINE_BINS],
            max_u: [1.0; OUTLINE_BINS],
            min_v: [0.0; OUTLINE_BINS],
            max_v: [1.0; OUTLINE_BINS],
        };
        let fig_rect = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 400.0));
        let obs = StageObstacle {
            rect: fig_rect,
            outline,
            horizontal_source: false,
            from_right: false,
            vertical_stage: true,
        };
        // Stage top is tight at y = 96 so card can't sit above the image; it should tuck into
        // the empty alpha pocket inside fig_rect with 0 opaque overlap!
        let bounds = Rect::from_min_max(Pos2::new(96.0, 96.0), Pos2::new(310.0, 400.0));
        let card_sz = Vec2::new(90.0, 36.0);
        let (placed, clean_nearby) = place_card_avoiding_overlaps(
            Pos2::new(155.0, 56.0),
            card_sz,
            bounds,
            fig_rect,
            &[],
            &[obs],
        );
        assert!(clean_nearby);
        assert_eq!(
            obs.opaque_overlap_area(placed),
            0.0,
            "expected card to sit cleanly inside transparent alpha pocket, got rect={placed:?}"
        );
        assert!(placed.max.x <= 220.0, "expected card in left alpha pocket, got {placed:?}");
    }

    #[test]
    fn card_display_title_strips_possessive_property_suffix() {
        assert_eq!(card_display_title("Alex's Height"), "Alex");
        assert_eq!(card_display_title("Alex's Penis"), "Alex");
        assert_eq!(card_display_title("Alex's Cumshot"), "Alex");
        assert_eq!(card_display_title("You"), "You");
        assert_eq!(card_display_title("2L Soda Bottle"), "2L Soda Bottle");
    }

    #[test]
    fn opaque_top_anchor_ignores_transparent_headroom_and_centers_on_peak() {
        // Top 25% of image is fully transparent; opaque peak starts at y = 25% around u in [0.7, 0.9].
        let mut min_u = [1.0_f32; OUTLINE_BINS];
        let mut max_u = [0.0_f32; OUTLINE_BINS];
        for b in (OUTLINE_BINS / 4)..OUTLINE_BINS {
            min_u[b] = 0.7;
            max_u[b] = 0.9;
        }
        let obs = StageObstacle {
            rect: Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 500.0)),
            outline: OutlineProfile {
                min_u,
                max_u,
                min_v: [0.0; OUTLINE_BINS],
                max_v: [1.0; OUTLINE_BINS],
            },
            horizontal_source: false,
            from_right: false,
            vertical_stage: true,
        };
        let top = obs.opaque_top_anchor();
        // x should be at 100 + 0.8 * 200 = 260, y should be at 100 + 0.25 * 400 = 200
        assert!((top.x - 260.0).abs() < 2.0, "got x={}", top.x);
        assert!((top.y - 200.0).abs() < 4.0, "got y={}", top.y);
    }

    #[test]
    fn opaque_tip_anchor_finds_farthest_opaque_point_from_root_on_both_sides() {
        // Horizontal source: opaque only up to u = 0.75 (25% transparent past the tip), vertically in v in [0.2, 0.4]
        let mut min_v = [1.0_f32; OUTLINE_BINS];
        let mut max_v = [0.0_f32; OUTLINE_BINS];
        for b in 0..((OUTLINE_BINS * 3) / 4) {
            min_v[b] = 0.2;
            max_v[b] = 0.4;
        }
        let profile = OutlineProfile {
            min_u: [0.0; OUTLINE_BINS],
            max_u: [1.0; OUTLINE_BINS],
            min_v,
            max_v,
        };
        let rect = Rect::from_min_max(Pos2::new(100.0, 200.0), Pos2::new(500.0, 300.0));

        // Left-rooted: farthest opaque tip is at x = 100 + 0.75 * 400 = 400, y = 200 + 0.3 * 100 = 230
        let left_obs = StageObstacle {
            rect,
            outline: profile,
            horizontal_source: true,
            from_right: false,
            vertical_stage: false,
        };
        let lt = left_obs.opaque_tip_anchor();
        assert!((lt.x - 400.0).abs() < 4.0, "left tip x={}", lt.x);
        assert!((lt.y - 230.0).abs() < 2.0, "left tip y={}", lt.y);

        // Right-rooted (mirrored): farthest opaque tip is at x = 500 - 0.75 * 400 = 200, y = 230
        let right_obs = StageObstacle {
            from_right: true,
            ..left_obs
        };
        let rt = right_obs.opaque_tip_anchor();
        assert!((rt.x - 200.0).abs() < 4.0, "right tip x={}", rt.x);
        assert!((rt.y - 230.0).abs() < 2.0, "right tip y={}", rt.y);
    }
}
