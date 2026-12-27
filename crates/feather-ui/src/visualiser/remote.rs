use super::artwork::Artwork;
use crate::{svg_silhouettes::Vector, visualize_presets::DownloadedRemotePreset};
use egui::TextureHandle;
use std::sync::{mpsc::Receiver, Arc};

pub enum RemoteImageState {
    None,
    Loading(Receiver<Result<DownloadedRemotePreset, String>>),
    Ready {
        texture: TextureHandle,
        aspect: f32,
        vector: Option<Arc<Vector>>,
    },
    Error(String),
}

impl RemoteImageState {
    pub(super) fn ready(&self) -> Option<(Artwork, f32)> {
        match self {
            Self::Ready {
                texture,
                aspect,
                vector,
            } => Some((Artwork::Texture(texture.clone(), vector.clone()), *aspect)),
            _ => None,
        }
    }
    pub(crate) fn poll(&mut self, ctx: &egui::Context, url: &str) {
        use egui::TextureOptions;
        if matches!(self, Self::None) {
            *self = Self::Loading(crate::visualize_presets::spawn_remote_preset_fetch(
                url.to_owned(),
                ctx.clone(),
            ));
        }
        let Self::Loading(rx) = self else { return };
        *self = match rx.try_recv() {
            Ok(Ok(dl)) => {
                let aspect = dl.image.size[0].max(1) as f32 / dl.image.size[1].max(1) as f32;
                let outline =
                    crate::visualiser::outline::OutlineProfile::from_color_image(&dl.image);
                let texture = ctx.load_texture(
                    format!("vis_remote_{url}"),
                    dl.image,
                    TextureOptions::LINEAR,
                );
                crate::visualiser::outline::record_outline_profile(ctx, texture.id(), outline);
                RemoteImageState::Ready {
                    texture,
                    aspect,
                    vector: dl.vector,
                }
            }
            Ok(Err(err)) => RemoteImageState::Error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                RemoteImageState::Error("Image download cancelled.".into())
            }
        };
    }
}
