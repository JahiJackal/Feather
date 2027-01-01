//! A DM resolves each participant independently. Only body heights and the built-in reference ID are
//! shared. Profile links, local view choices and model colours stay here.
use super::*;
use crate::visualiser::{model, saved_chars::CharacterViewKind, RemoteImageState};
use egui::cache::{ComputerMut, FrameCache};
use std::sync::{Arc, Mutex};

fn pass_id() -> egui::Id {
    egui::Id::new("dm_visualiser_pass")
}

pub(crate) fn mark_visible(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(pass_id(), pass));
}

pub(crate) fn visible(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(pass_id()) == Some(pass))
}

type ImageSlot = Arc<Mutex<RemoteImageState>>;
#[derive(Default)]
struct Loader;

impl ComputerMut<&str, ImageSlot> for Loader {
    fn compute(&mut self, _: &str) -> ImageSlot {
        Arc::new(Mutex::new(RemoteImageState::None))
    }
}

/// Use the same bitmap/SVG decoder and outline extraction as the full
/// Visualiser. A frame cache releases the textures when the stage is hidden.
pub(super) fn profile_artwork(ctx: &egui::Context, url: &str) -> Option<(Artwork, f32)> {
    let slot = ctx.memory_mut(|m| m.caches.cache::<FrameCache<ImageSlot, Loader>>().get(url));
    let mut state = slot.lock().ok()?;
    state.poll(ctx, url);
    state.ready()
}

pub(crate) struct Participant<'a> {
    pub character: &'a SavedVisualiserCharacter,
    pub view: CharacterViewKind,
    pub scale: f64,
}

impl Participant<'_> {
    fn figure(&self, i: usize, pictures: bool, settings: &GeneralSettings) -> Figure {
        let ch = self.character;
        let mut view = self.view;
        if pictures
            && view == CharacterViewKind::Penis
            && ch.penis_image_url.is_none()
            && ch.penis_side_image_url.is_some()
        {
            view = CharacterViewKind::PenisSide;
        }
        let (_, data) =
            resolve_character_view(ch, view).expect("DM setup supplies starting dimensions");
        let cm = crate::visualiser::measurements::scaled_length(data.height_cm, self.scale);
        let width = data.width_cm.map(|w| w * cm / data.height_cm);
        let model_tones = match data.shape {
            TargetShape::Foot => Some(model::foot_tones_from_skin(
                ch.skin_tone.unwrap_or(settings.visualiser_skin_tone),
                ch.nail_color,
            )),
            TargetShape::Phallic => Some(model::character_tones(settings, ch.skin_tone)),
            _ => None,
        };
        Figure {
            id: if i == 0 {
                ItemRef::Target
            } else {
                ItemRef::Input(0)
            },
            title: ch.name.clone(),
            cm,
            width,
            kg: 0.,
            shape: data.shape,
            side: data.horizontal_source,
            foot_pose: data.foot_pose,
            url: data.image_url.filter(|_| pictures),
            character: true,
            model_tones,
        }
    }
}

impl Comparison {
    pub(crate) fn for_dm(
        people: [Participant<'_>; 2],
        reference: Option<u8>,
        pictures: bool,
        dark: bool,
        settings: &GeneralSettings,
    ) -> Self {
        let mut figures: Vec<_> = people
            .into_iter()
            .enumerate()
            .map(|(i, p)| p.figure(i, pictures, settings))
            .collect();
        if let Some(spec) = reference.and_then(|id| REF_OBJECTS.iter().find(|r| r.id == id)) {
            figures.push(Figure::reference(spec));
        }
        let mut options = StageUiOptions::default();
        options.sync_default_background(dark);
        options.show_cards = false;
        Self {
            figures,
            options,
            profile_images: true,
            volumes: vec![],
            mode: VisualizeMode::Length,
            layout: StageLayoutMode::Vertical,
            zoom: 1.,
            pan: egui::Vec2::ZERO,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualiser::view_kind::CharacterViewKind::*;
    #[test]
    fn dm_views_resolve_independently_and_keep_proportions() {
        let settings = GeneralSettings::default();
        let a = SavedVisualiserCharacter {
            name: "Alice".into(),
            height_cm: Some(170.),
            height_image_url: Some("https://iili.io/a.png".into()),
            foot_length_cm: Some(27.),
            ..Default::default()
        };
        let b = SavedVisualiserCharacter {
            name: "Bob".into(),
            height_cm: Some(180.),
            height_image_url: Some("https://iili.io/b.png".into()),
            penis_length_cm: Some(20.),
            penis_diameter_cm: Some(5.),
            penis_image_url: Some("https://iili.io/p.png".into()),
            ..Default::default()
        };
        let scene = |views: [CharacterViewKind; 2], pics| {
            Comparison::for_dm(
                [
                    Participant {
                        character: &a,
                        view: views[0],
                        scale: 2.,
                    },
                    Participant {
                        character: &b,
                        view: views[1],
                        scale: 0.5,
                    },
                ],
                None,
                pics,
                true,
                &settings,
            )
        };
        let original = scene([Person, Person], true);
        assert_eq!(original.figures[0].url, a.height_image_url);
        assert_eq!(original.figures[1].url, b.height_image_url);
        let switched = scene([Foot, Penis], true);
        assert_eq!(switched.figures[0].shape, TargetShape::Foot);
        assert_eq!(switched.figures[0].cm, 54.);
        assert_eq!(switched.figures[1].url, b.penis_image_url);
        assert_eq!(switched.figures[1].cm, 10.);
        assert_eq!(switched.figures[1].width, Some(2.5));
        let models = scene([Foot, Penis], false);
        assert!(models
            .figures
            .iter()
            .all(|f| f.url.is_none() && f.model_tones.is_some()));
        assert_eq!(scene([Person, Foot], true).figures[0].cm, 340.);
    }

    #[test]
    fn dm_uses_one_builtin_at_its_original_size_and_ignores_unknown_ids() {
        let ch = SavedVisualiserCharacter {
            height_cm: Some(170.),
            ..Default::default()
        };
        let scene = |reference| {
            Comparison::for_dm(
                [0.5, 2.].map(|scale| Participant {
                    character: &ch,
                    view: Person,
                    scale,
                }),
                reference,
                false,
                true,
                &Default::default(),
            )
        };
        for spec in REF_OBJECTS.iter() {
            let comparison = scene(Some(spec.id));
            assert_eq!(comparison.figures.len(), 3);
            let object = &comparison.figures[2];
            assert_eq!(object.id, ItemRef::Builtin(spec.kind));
            assert_eq!(object.cm, spec.height_cm);
            assert!(object.url.is_none());
        }
        assert_eq!(scene(None).figures.len(), 2);
        assert_eq!(scene(Some(255)).figures.len(), 2);
    }

    #[test]
    fn profile_artwork_uses_the_matching_visualiser_texture() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            for url in ["https://iili.io/a.png", "https://iili.io/b.svg"] {
                let slot =
                    ctx.memory_mut(|m| m.caches.cache::<FrameCache<ImageSlot, Loader>>().get(url));
                let texture =
                    ctx.load_texture(url, egui::ColorImage::example(), Default::default());
                *slot.lock().unwrap() = RemoteImageState::Ready {
                    texture,
                    aspect: 0.4,
                    vector: None,
                };
            }
            for url in ["https://iili.io/a.png", "https://iili.io/b.svg"] {
                let Some((Artwork::Texture(t, _), _)) = profile_artwork(ctx, url) else {
                    panic!()
                };
                assert_eq!(t.name(), url);
            }
        });
    }
}
