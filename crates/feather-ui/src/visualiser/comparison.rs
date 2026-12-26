//! Resolve only the visible comparison. No settings or network handles travel in a snapshot.
use super::{
    artwork::Artwork,
    model::{FootPose, Model},
    references::{ref_object_svg, target_shape_svg, TargetShape, REF_OBJECTS},
    saved_chars::{get_or_load_saved_char_image, resolve_character_view, saved_character_volume},
    stage::{
        format_short_imperial, format_short_metric, format_short_weight, paint_comparison_stage,
        StageItem, StageLayoutMode, VisualizeMode,
    },
    ui_options::StageUiOptions,
    volume::VolumeStageEntry,
    volume_display_subject,
    volume_stage::paint_volume_stage,
    ItemRef, VisualizeState,
};
use crate::{
    media::{ImageCache, MediaStatus},
    svg_silhouettes::get_or_rasterize_silhouette,
};
use egui::{Color32, Rect};
use fchat_storage::{GeneralSettings, SavedVisualiserCharacter};

pub(super) struct Figure {
    pub id: ItemRef,
    pub title: String,
    pub cm: f64,
    pub width: Option<f64>,
    pub kg: f64,
    pub shape: TargetShape,
    pub side: bool,
    pub foot_pose: FootPose,
    pub url: Option<String>,
    pub character: bool,
    pub model_tones: Option<super::model::Tones>,
    pub nail_color: Option<[u8; 3]>,
}
pub(crate) struct Comparison {
    pub(super) figures: Vec<Figure>,
    pub(super) volumes: Vec<VolumeStageEntry>,
    pub(super) mode: VisualizeMode,
    layout: StageLayoutMode,
    options: StageUiOptions,
}

impl Comparison {
    pub fn for_dialog(vis: &VisualizeState, general: &GeneralSettings) -> Self {
        Self::resolve(vis, Some(general))
    }

    pub fn for_inline(vis: &VisualizeState) -> Self {
        Self::resolve(vis, None)
    }

    fn resolve(vis: &VisualizeState, general: Option<&GeneralSettings>) -> Self {
        let saved = general
            .map(|g| g.saved_visualiser_characters.as_slice())
            .unwrap_or_default();
        let model_tones = |ch: Option<&SavedVisualiserCharacter>| {
            general.map(|g| super::model::character_tones(g, ch.and_then(|c| c.skin_tone)))
        };
        let mut c = Self {
            figures: vec![],
            volumes: vec![],
            mode: vis.mode,
            layout: if vis.supports_horizontal_layouts() {
                vis.penis_layout
            } else {
                StageLayoutMode::Vertical
            },
            options: vis.ui_options,
        };
        let selected = saved
            .iter()
            .filter(|ch| vis.selected_saved_chars.contains(&ch.name));
        if vis.mode == VisualizeMode::Volume {
            c.volumes.push(VolumeStageEntry {
                title: volume_display_subject(vis).unwrap_or_else(|| "Cumshot".into()),
                tier_label: vis.target_volume_tier.clone(),
                amount: vis.target_volume,
                is_target: true,
                character: false,
                avatar: None,
            });
            c.volumes.extend(vis.volume_inputs.iter().cloned());
            c.volumes.extend(selected.filter_map(|ch| {
                let (amount, tier_label) = saved_character_volume(ch)?;
                Some(VolumeStageEntry {
                    title: ch.name.clone(),
                    tier_label,
                    amount,
                    is_target: false,
                    character: true,
                    avatar: None,
                })
            }));
            return c;
        }
        c.figures.push(Figure {
            id: ItemRef::Target,
            model_tones: model_tones(vis.target_character_data.as_ref()),
            nail_color: vis.target_character_data.as_ref().and_then(|c| c.nail_color),
            title: vis.subject.clone().unwrap_or_else(|| vis.label.clone()),
            cm: vis.target_cm,
            width: vis.target_width_cm,
            kg: vis.target_kg,
            shape: vis.target_shape,
            side: vis.target_view.is_horizontal_source(),
            foot_pose: vis.target_view.foot_pose(),
            url: vis
                .remote_image_url
                .clone()
                .filter(|_| vis.use_remote_image),
            character: false,
        });
        for (idx, i) in vis.custom_inputs.iter().enumerate() {
            c.figures.push(Figure {
                id: ItemRef::Input(idx),
                model_tones: model_tones(i.character_data.as_ref()),
                nail_color: i.character_data.as_ref().and_then(|c| c.nail_color),
                title: i.label.clone(),
                cm: i.height_cm,
                width: i.width_cm,
                kg: i.weight_kg,
                shape: i.shape,
                side: i.view_kind.is_horizontal_source(),
                foot_pose: i.view_kind.foot_pose(),
                url: i.image_url.clone().filter(|_| !i.force_model),
                character: i.character,
            });
        }
        for ch in selected {
            let requested = vis
                .saved_char_views
                .get(&ch.name)
                .copied()
                .unwrap_or(vis.target_view);
            if let Some((_, r)) = resolve_character_view(ch, requested) {
                c.figures.push(Figure {
                    id: ItemRef::SavedChar(ch.name.clone()),
                    model_tones: model_tones(Some(ch)),
                    nail_color: ch.nail_color,
                    title: ch.name.clone(),
                    cm: r.height_cm,
                    width: r.width_cm,
                    kg: r.weight_kg,
                    shape: r.shape,
                    side: r.horizontal_source,
                    foot_pose: r.foot_pose,
                    url: r.image_url.filter(|_| {
                        r.shape != TargetShape::Phallic || !vis.saved_char_models.contains(&ch.name)
                    }),
                    character: true,
                });
            }
        }
        for spec in REF_OBJECTS
            .iter()
            .filter(|s| vis.selected_refs.contains(&s.kind))
        {
            c.figures.push(Figure {
                id: ItemRef::Builtin(spec.kind),
                model_tones: None,
                nail_color: None,
                title: spec.name.into(),
                cm: spec.height_cm,
                width: None,
                kg: spec.weight_kg,
                shape: TargetShape::Cylinder,
                side: false,
                foot_pose: FootPose::Sole,
                url: None,
                character: false,
            });
        }
        c
    }

    pub fn prepare(
        &self,
        ctx: &egui::Context,
        images: &mut ImageCache,
        modal: Option<&VisualizeState>,
        own: Option<&str>,
    ) -> Stage {
        let profile = modal
            .and_then(|v| v.profile_compare.as_ref())
            .map(|pc| pc.character_name.as_str());
        let mut volumes = self.volumes.clone();
        for entry in &mut volumes {
            let explicit = if entry.is_target {
                profile
            } else {
                entry.character.then_some(entry.title.as_str())
            };
            entry.avatar = resolve_character_avatar(ctx, images, &entry.title, explicit, own);
        }
        let mut items = Vec::with_capacity(self.figures.len());
        let mut ids = Vec::with_capacity(self.figures.len());
        for f in &self.figures {
            let remote = f.url.as_deref().and_then(|url| match modal {
                None => match images.get_or_load_media(ctx, url) {
                    MediaStatus::Ready { texture, size, .. } => {
                        Some((texture, size[0].max(1) as f32 / size[1].max(1) as f32))
                    }
                    _ => None,
                },
                Some(vis) => match f.id {
                    ItemRef::Target => vis.remote_image_state.ready(),
                    ItemRef::Input(i) => vis.custom_inputs.get(i)?.remote_state.ready(),
                    ItemRef::SavedChar(_) => get_or_load_saved_char_image(ctx, url),
                    ItemRef::Builtin(_) => None,
                },
            });
            let effective_foot_pose =
                if self.layout == StageLayoutMode::Vertical || self.mode == VisualizeMode::Weight {
                    f.foot_pose
                } else if f.foot_pose == FootPose::SideDown {
                    FootPose::SideUp
                } else {
                    f.foot_pose
                };
            let model = f.model_tones.and_then(|tone| {
                if f.shape == TargetShape::Phallic && f.url.is_none() {
                    Some(Model::new(ctx, f.cm, f.width, f.side, tone))
                } else if f.shape == TargetShape::Foot && f.url.is_none() {
                    Some(Model::new_foot(ctx, effective_foot_pose, tone, f.nail_color))
                } else {
                    None
                }
            });
            let stage_height_cm = match &model {
                Some(m) => f.cm * m.height_scale() as f64,
                None => f.cm,
            };
            let horizontal_source = match &model {
                Some(m) => m.horizontal_source(),
                None => f.side,
            };
            let (artwork, aspect) = if let Some(model) = model {
                let aspect = model.aspect();
                (Artwork::Model(model), aspect)
            } else if let Some((texture, aspect)) = remote {
                (
                    Artwork::Texture(texture),
                    if f.side {
                        1.0 / aspect.max(0.05)
                    } else {
                        aspect
                    }
                    .clamp(0.05, 8.0),
                )
            } else {
                let def = match f.id {
                    ItemRef::Builtin(k) => ref_object_svg(k),
                    _ => target_shape_svg(f.shape, f.side),
                };
                let natural = if f.side {
                    (def.vb_h / def.vb_w.max(1.0)).clamp(0.05, 8.0)
                } else {
                    def.aspect()
                };
                let aspect = f
                    .width
                    .map(|w| (w / f.cm.max(0.5)).clamp(0.08, 4.0) as f32)
                    .unwrap_or(natural);
                (
                    Artwork::Silhouette(get_or_rasterize_silhouette(ctx, def)),
                    aspect,
                )
            };
            let subtitle = match f.width {
                Some(w) => format!(
                    "{} × {} dia\n{} × {} dia",
                    format_short_metric(f.cm),
                    format_short_metric(w),
                    format_short_imperial(f.cm),
                    format_short_imperial(w)
                ),
                None => format!(
                    "{}\n{}",
                    format_short_metric(f.cm),
                    format_short_imperial(f.cm)
                ),
            };
            let is_target = f.id == ItemRef::Target;
            let explicit = if is_target {
                profile
            } else {
                f.character.then_some(f.title.as_str())
            };
            let avatar = if self.options.show_cards {
                resolve_character_avatar(ctx, images, &f.title, explicit, own)
            } else {
                None
            };
            let top_cap = if self.mode == VisualizeMode::Weight && f.kg > 0.0 {
                Some(format_short_weight(f.kg))
            } else if self.mode == VisualizeMode::Weight || matches!(f.id, ItemRef::Builtin(_)) {
                None
            } else {
                Some(f.title.clone())
            };
            items.push(StageItem {
                title: f.title.clone(),
                subtitle,
                top_cap,
                height_cm: stage_height_cm,
                artwork,
                aspect,
                is_target,
                horizontal_source,
                avatar,
            });
            ids.push(f.id.clone());
        }
        Stage {
            items,
            ids,
            volumes,
            mode: self.mode,
            layout: self.layout,
            options: self.options,
        }
    }
}

pub(crate) struct Stage {
    items: Vec<StageItem>,
    pub ids: Vec<ItemRef>,
    volumes: Vec<VolumeStageEntry>,
    mode: VisualizeMode,
    layout: StageLayoutMode,
    options: StageUiOptions,
}
impl Stage {
    pub fn paint(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        selected: Option<&ItemRef>,
        matte: Option<Color32>,
    ) -> Vec<Rect> {
        if self.mode == VisualizeMode::Volume {
            return paint_volume_stage(painter, rect, &self.volumes, None, &self.options, matte);
        }
        let selected = selected.and_then(|sel| self.ids.iter().position(|id| id == sel));
        paint_comparison_stage(
            painter,
            rect,
            self.items[0].height_cm,
            &self.items,
            self.mode,
            self.layout,
            selected,
            &self.options,
            matte,
        )
    }
}
fn resolve_character_avatar(
    ctx: &egui::Context,
    images: &mut crate::media::ImageCache,
    label: &str,
    explicit_char: Option<&str>,
    own_character: Option<&str>,
) -> Option<egui::TextureId> {
    let char_name = if label.eq_ignore_ascii_case("you") {
        own_character
    } else if let Some(name) = explicit_char.filter(|s| !s.trim().is_empty()) {
        Some(name)
    } else if let Some((owner, _)) = label.split_once("'s ") {
        let trimmed = owner.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    } else {
        None
    };
    char_name
        .and_then(|name| images.get_or_load_avatar(ctx, name))
        .map(|(tex, _)| tex.id())
}
