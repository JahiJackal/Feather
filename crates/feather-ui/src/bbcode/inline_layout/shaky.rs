use egui::{Context, Galley};
use std::{sync::Arc, time::Duration};

/// Track effect sections for compact layouts that don't build selection spans.
#[derive(Default)]
pub(crate) struct ShakySections(Vec<usize>);

impl ShakySections {
    pub(crate) fn mark(&mut self, job: &egui::text::LayoutJob) {
        self.0.push(job.sections.len());
    }

    pub(crate) fn layout(self, ctx: &Context, job: egui::text::LayoutJob) -> Arc<Galley> {
        let mut galley = ctx.fonts(|f| f.layout_job(job));
        self.animate_galley(ctx, &mut galley);
        galley
    }

    pub(crate) fn animate_galley(self, ctx: &Context, galley: &mut Arc<Galley>) {
        if !self.0.is_empty() {
            animate(ctx, galley, |index| self.0.binary_search(&index).is_ok());
        }
    }
}

/// Move only the painted glyphs. Keep cached layout, hit testing and baselines fixed.
pub(super) fn animate(ctx: &Context, galley: &mut Arc<Galley>, shaky: impl Fn(usize) -> bool) {
    let time = ctx.input(|i| i.time);
    let wave = (time * 12.0).rem_euclid(std::f64::consts::TAU) as f32;
    let tremor = (time * 37.0).rem_euclid(std::f64::consts::TAU) as f32;
    let galley = Arc::make_mut(galley);
    let mut index = 0;
    for row in &mut galley.rows {
        // epaint emits one quad per nonempty glyph, excluding decorations.
        let visuals = &mut row.visuals;
        let quads = visuals.mesh.vertices[visuals.glyph_vertex_range.clone()].chunks_exact_mut(4);
        let glyphs = row.glyphs.iter().filter(|g| !g.uv_rect.is_nothing());
        for (glyph, quad) in glyphs.zip(quads) {
            if !shaky(glyph.section_index as usize) {
                continue;
            }
            let phase = index as f32;
            index += 1;
            let amplitude = (glyph.font_height * 0.1).clamp(1.0, 3.0);
            let offset = egui::vec2(
                0.4 * (tremor + phase * 2.4).sin(),
                (wave + phase * 0.8).sin() + 0.3 * (tremor + phase * 3.1).cos(),
            ) * amplitude;
            for vertex in quad {
                vertex.pos += offset;
            }
        }
        visuals.mesh_bounds = visuals.mesh_bounds.expand(4.0);
    }
    galley.mesh_bounds = galley.mesh_bounds.expand(4.0);
    ctx.request_repaint_after(Duration::from_millis(33));
}
