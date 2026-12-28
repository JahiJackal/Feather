use super::ProfileView;
use crate::bbcode_render::{render_bbcode, BBCodeAction, BBCodeRenderCtx};
use crate::modals::ModalAction;
use fchat_bbcode::BBCodeParser;
use fchat_protocol::Gender;
use std::collections::HashMap;

impl ProfileView<'_> {
    pub(super) fn overview(&mut self, ui: &mut egui::Ui, main_w: f32) {
        let overview_width = crate::profile::overview_width(ui, main_w);
        ui.set_width(overview_width);
        let prof = self.prof;
        let session = &mut self.session;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let revealed_spoilers = &mut *self.revealed_spoilers;
        let actions = &mut *self.actions;
        let parser = BBCodeParser::standard();
        let nodes = parser.parse(&prof.description);
        let empty_chars = HashMap::new();
        let chars_guard = session.as_deref().map(|s| s.characters_read());
        let chars_ref = chars_guard.as_deref().unwrap_or(&empty_chars);
        let mut rctx = BBCodeRenderCtx {
            palette,
            colorblind: general.colorblind_mode,
            show_gender_markers: general.show_gender_markers,
            animated_eicons: general.animated_eicons,
            base_font_size: general.font_size,
            characters: chars_ref,
            images,
            revealed_spoilers,
            scope_id: &format!("prof:{}", prof.id),
            hover_preview_links: true,
            allow_visualiser_embeds: false,
            inlines: Some(&prof.inlines),
            underline_users: true,
            pinned_eicons: &general.pinned_eicons,
            eicon_categories: &general.eicon_categories,
            char_pinned_eicons: session
                .as_deref()
                .map(|s| s.char_settings.favorite_eicons.as_slice())
                .unwrap_or(&[]),
        };
        if let Some(act) = render_bbcode(ui, &nodes, &mut rctx) {
            match act {
                BBCodeAction::VisualizeMeasurement {
                    label,
                    cm,
                    image_url,
                } => {
                    let prof_gender = session
                        .as_deref()
                        .and_then(|s| s.with_character(&prof.name, |c| c.effective_gender()))
                        .unwrap_or(Gender::None);
                    let preferred_shape =
                        crate::visualize_modal::infer_profile_shape(None, prof_gender, cm);
                    actions.push(ModalAction::VisualizeMeasurement {
                        label,
                        cm,
                        width_cm: None,
                        owner: Some(prof.name.clone()),
                        subject: Some(prof.name.clone()),
                        preferred_shape,
                        image_url,
                    })
                }
                other => actions.push(other.into()),
            }
        }

        drop(chars_guard);
        ui.add_space(10.0);
        let jump = self.matching(ui);
        if jump {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        self.kinks(ui, overview_width);
    }
}
