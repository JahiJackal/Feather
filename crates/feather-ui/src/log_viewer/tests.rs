use super::show_log_viewer_modal;
use crate::media::ImageCache;
use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{ColorImage, Context, ImageData, Pos2, RawInput, Rect, TextureId, Vec2};
use fchat_storage::{GeneralSettings, LogMessageType, LogRecord, LogStore};
use std::collections::{HashMap, HashSet};

fn seed_sample_store(store: &LogStore) {
    let base_ts = 1_766_800_000_i64;
    let records = [
        (
            base_ts - 86_400 * 2,
            LogMessageType::Message,
            "Vespera Nightshade",
            "Hey! Are you around for the tavern scene tonight?",
        ),
        (
            base_ts - 86_400 * 2 + 120,
            LogMessageType::Message,
            "Aurelia Vance",
            "Definitely! Let me wrap up this [b]character sheet[/b] tweak and I'll be right there.",
        ),
        (
            base_ts - 86_400,
            LogMessageType::Action,
            "Vespera Nightshade",
            "slides a warm mug of spiced cider across the counter with a grin.",
        ),
        (
            base_ts - 86_400 + 240,
            LogMessageType::Message,
            "Aurelia Vance",
            "Perfect timing — the rain outside just started pouring.",
        ),
        (
            base_ts - 300,
            LogMessageType::Message,
            "Vespera Nightshade",
            "Just finished updating the log viewer layout — newest messages should appear right at the bottom now!",
        ),
        (
            base_ts - 60,
            LogMessageType::Message,
            "Aurelia Vance",
            "Looks crisp! Scrolling upward takes you back through older days smoothly.",
        ),
    ];

    for (ts, msg_type, sender, text) in records {
        let _ = store.append(
            "Aurelia Vance",
            "vespera nightshade",
            "Vespera Nightshade",
            &LogRecord {
                time: chrono::DateTime::from_timestamp(ts, 0).unwrap(),
                msg_type,
                sender: sender.into(),
                text: text.into(),
            },
        );
    }

    for (key, name, sender, text) in [
        ("kestrel", "Kestrel", "Kestrel", "Catch you tomorrow!"),
        (
            "#frontpage",
            "Frontpage",
            "Moderator",
            "Welcome to Frontpage!",
        ),
        (
            "#adh-tavern",
            "Moonlit Tavern",
            "Vespera Nightshade",
            "Fireplace is crackling softly.",
        ),
        ("_", "Console", "", "Connected to F-Chat."),
    ] {
        let _ = store.append(
            "Aurelia Vance",
            key,
            name,
            &LogRecord {
                time: chrono::DateTime::from_timestamp(base_ts, 0).unwrap(),
                msg_type: if key == "_" {
                    LogMessageType::Event
                } else {
                    LogMessageType::Message
                },
                sender: sender.into(),
                text: text.into(),
            },
        );
    }

    for i in 1..=18 {
        let key = format!("partner_{i:02}");
        let name = format!("Partner {i:02}");
        let _ = store.append(
            "Aurelia Vance",
            &key,
            &name,
            &LogRecord {
                time: chrono::DateTime::from_timestamp(base_ts - i * 60, 0).unwrap(),
                msg_type: LogMessageType::Message,
                sender: name.clone(),
                text: format!("Sample log message {i}."),
            },
        );
    }

    let _ = store.append(
        "Cinder Vale",
        "kestrel",
        "Kestrel",
        &LogRecord {
            time: chrono::DateTime::from_timestamp(base_ts, 0).unwrap(),
            msg_type: LogMessageType::Message,
            sender: "Kestrel".into(),
            text: "Alt character log entry.".into(),
        },
    );
}

fn rasterize_egui_frame(
    ctx: &Context,
    full_output: &egui::FullOutput,
    textures: &mut HashMap<TextureId, ColorImage>,
    width: u32,
    height: u32,
    bg: [u8; 4],
) -> image::RgbaImage {
    for (id, delta) in &full_output.textures_delta.set {
        let img = match &delta.image {
            ImageData::Color(c) => (**c).clone(),
            ImageData::Font(f) => ColorImage {
                size: f.size,
                pixels: f.srgba_pixels(None).collect(),
            },
        };
        if let Some(pos) = delta.pos {
            if let Some(existing) = textures.get_mut(id) {
                let [ox, oy] = pos;
                let [ew, eh] = existing.size;
                let [dw, dh] = img.size;
                for y in 0..dh {
                    for x in 0..dw {
                        let tx = ox + x;
                        let ty = oy + y;
                        if tx < ew && ty < eh {
                            existing.pixels[ty * ew + tx] = img.pixels[y * dw + x];
                        }
                    }
                }
            }
        } else {
            textures.insert(*id, img);
        }
    }

    let primitives = ctx.tessellate(full_output.shapes.clone(), 1.0);
    let mut canvas = image::RgbaImage::from_pixel(width, height, image::Rgba(bg));

    for prim in primitives {
        let egui::epaint::Primitive::Mesh(mesh) = prim.primitive else {
            continue;
        };
        let tex = textures.get(&mesh.texture_id);
        let clip = prim.clip_rect;
        let min_cx = (clip.min.x.floor() as i32).clamp(0, width as i32);
        let min_cy = (clip.min.y.floor() as i32).clamp(0, height as i32);
        let max_cx = (clip.max.x.ceil() as i32).clamp(0, width as i32);
        let max_cy = (clip.max.y.ceil() as i32).clamp(0, height as i32);

        for tri in mesh.indices.chunks_exact(3) {
            let v0 = mesh.vertices[tri[0] as usize];
            let v1 = mesh.vertices[tri[1] as usize];
            let v2 = mesh.vertices[tri[2] as usize];

            let bx0 = v0.pos.x.min(v1.pos.x).min(v2.pos.x).floor() as i32;
            let by0 = v0.pos.y.min(v1.pos.y).min(v2.pos.y).floor() as i32;
            let bx1 = v0.pos.x.max(v1.pos.x).max(v2.pos.x).ceil() as i32;
            let by1 = v0.pos.y.max(v1.pos.y).max(v2.pos.y).ceil() as i32;

            let x0 = bx0.max(min_cx);
            let y0 = by0.max(min_cy);
            let x1 = bx1.min(max_cx);
            let y1 = by1.min(max_cy);
            if x0 >= x1 || y0 >= y1 {
                continue;
            }

            let denom = (v1.pos.y - v2.pos.y) * (v0.pos.x - v2.pos.x)
                + (v2.pos.x - v1.pos.x) * (v0.pos.y - v2.pos.y);
            if denom.abs() < 1e-6 {
                continue;
            }
            let inv_denom = 1.0 / denom;

            for py in y0..y1 {
                let fy = py as f32 + 0.5;
                for px in x0..x1 {
                    let fx = px as f32 + 0.5;
                    let w0 = ((v1.pos.y - v2.pos.y) * (fx - v2.pos.x)
                        + (v2.pos.x - v1.pos.x) * (fy - v2.pos.y))
                        * inv_denom;
                    let w1 = ((v2.pos.y - v0.pos.y) * (fx - v2.pos.x)
                        + (v0.pos.x - v2.pos.x) * (fy - v2.pos.y))
                        * inv_denom;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }

                    let r = (v0.color.r() as f32 * w0
                        + v1.color.r() as f32 * w1
                        + v2.color.r() as f32 * w2)
                        .clamp(0.0, 255.0);
                    let g = (v0.color.g() as f32 * w0
                        + v1.color.g() as f32 * w1
                        + v2.color.g() as f32 * w2)
                        .clamp(0.0, 255.0);
                    let b = (v0.color.b() as f32 * w0
                        + v1.color.b() as f32 * w1
                        + v2.color.b() as f32 * w2)
                        .clamp(0.0, 255.0);
                    let a = (v0.color.a() as f32 * w0
                        + v1.color.a() as f32 * w1
                        + v2.color.a() as f32 * w2)
                        .clamp(0.0, 255.0);

                    let (tr, tg, tb, ta) = if let Some(t) = tex {
                        let u = (v0.uv.x * w0 + v1.uv.x * w1 + v2.uv.x * w2).clamp(0.0, 1.0);
                        let v = (v0.uv.y * w0 + v1.uv.y * w1 + v2.uv.y * w2).clamp(0.0, 1.0);
                        let tx = ((u * (t.size[0] as f32 - 1.0)).round() as usize)
                            .min(t.size[0].saturating_sub(1));
                        let ty = ((v * (t.size[1] as f32 - 1.0)).round() as usize)
                            .min(t.size[1].saturating_sub(1));
                        let c = t.pixels[ty * t.size[0] + tx];
                        (
                            c.r() as f32 / 255.0,
                            c.g() as f32 / 255.0,
                            c.b() as f32 / 255.0,
                            c.a() as f32 / 255.0,
                        )
                    } else {
                        (1.0, 1.0, 1.0, 1.0)
                    };

                    let sr = r * tr;
                    let sg = g * tg;
                    let sb = b * tb;
                    let sa = (a * ta) / 255.0;
                    if sa <= 0.001 {
                        continue;
                    }

                    let dst = canvas.get_pixel_mut(px as u32, py as u32);
                    let inv = 1.0 - sa;
                    dst[0] = (sr + dst[0] as f32 * inv).clamp(0.0, 255.0) as u8;
                    dst[1] = (sg + dst[1] as f32 * inv).clamp(0.0, 255.0) as u8;
                    dst[2] = (sb + dst[2] as f32 * inv).clamp(0.0, 255.0) as u8;
                    dst[3] = 255;
                }
            }
        }
    }

    canvas
}

#[test]
fn log_viewer_layout_and_optional_preview_render() {
    let dir = std::env::temp_dir().join(format!("feather_lv_ui_test_{}", uuid::Uuid::new_v4()));
    let store = LogStore::new(&dir);
    seed_sample_store(&store);

    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let mut general = GeneralSettings::default();
    general.show_avatars = false;
    let palette = ThemePalette::for_settings(&general);
    palette.apply_to_egui(&ctx, general.font_size);

    let mut modals = ModalStates::default();
    modals
        .character
        .log_viewer
        .open_for("Aurelia Vance".into(), "vespera nightshade".into());
    modals.character.log_viewer.conv_filter = "Partner".into();
    modals.character.log_viewer.search = "tavern".into();

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.join("cache"),
    );
    let mut revealed_spoilers = HashSet::new();
    let mut actions: Vec<ModalAction> = Vec::new();
    let mut textures: HashMap<TextureId, ColorImage> = HashMap::new();

    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1080.0, 720.0));
    let mut last_output = None;

    for frame_idx in 0..4 {
        let mut events = Vec::new();
        if frame_idx >= 2 {
            // Simulate hovering over the "Filter conversations..." input bar to verify
            // hover highlight and inline clear button render without clipping.
            events.push(egui::Event::PointerMoved(Pos2::new(160.0, 206.0)));
        }
        let input = RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            show_log_viewer_modal(
                ctx,
                &mut modals,
                None,
                &store,
                &general,
                &palette,
                &mut images,
                &mut revealed_spoilers,
                &mut actions,
            );
        });
        for (id, delta) in &out.textures_delta.set {
            let img = match &delta.image {
                ImageData::Color(c) => (**c).clone(),
                ImageData::Font(f) => ColorImage {
                    size: f.size,
                    pixels: f.srgba_pixels(None).collect(),
                },
            };
            if delta.pos.is_none() {
                textures.insert(*id, img);
            }
        }
        last_output = Some(out);
    }

    assert!(!modals.character.log_viewer.scroll_to_bottom);
    assert!(modals.character.log_viewer.at_bottom);

    if let Ok(path) = std::env::var("FEATHER_LOG_VIEWER_PREVIEW_PNG") {
        let out = last_output.unwrap();
        let img = rasterize_egui_frame(&ctx, &out, &mut textures, 1080, 720, [14, 16, 24, 255]);
        img.save(&path).expect("save log viewer preview png");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn loading_all_keeps_prepared_rows_near_the_viewport_and_anchors_the_reader() {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let general = GeneralSettings {
        show_avatars: false,
        ..Default::default()
    };
    let palette = ThemePalette::for_settings(&general);
    let mut state = super::LogViewerState::default();
    state.open_for("Alice".into(), "bob".into());
    state.records = (0..2000)
        .map(|i| LogRecord {
            time: chrono::DateTime::from_timestamp(1_766_800_000 + i, 0).unwrap(),
            msg_type: LogMessageType::Message,
            sender: "Bob".into(),
            text: format!("[b]Message {i}[/b]"),
        })
        .collect();
    state.reset_feed_view();

    let mut scroll = egui::Id::NULL;
    let mut frame = |state: &mut super::LogViewerState, scroll_up: f32| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 500.0))),
                events: vec![egui::Event::PointerMoved(Pos2::new(400.0, 300.0))],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ctx.input_mut(|i| i.smooth_scroll_delta.y = scroll_up);
                    let salt = ui.make_persistent_id((
                        "log_viewer_feed_scroll",
                        &state.character,
                        &state.conv_key,
                        state.day,
                    ));
                    scroll = ui.make_persistent_id(egui::Id::new(salt));
                    super::feed::show_feed_pane(
                        ui,
                        state,
                        None,
                        &general,
                        &palette,
                        &mut images,
                        &mut HashSet::new(),
                        &mut Vec::new(),
                    );
                });
            },
        );
        assert!((1..60).contains(&state.layout.cached_rows()));
        scroll
    };
    for _ in 0..4 {
        frame(&mut state, 0.0);
    }
    assert!(state.at_bottom && !state.scroll_to_bottom);
    let id = frame(&mut state, 500.0);
    for _ in 0..3 {
        frame(&mut state, 0.0);
    }
    assert!(!state.at_bottom);
    let before = egui::scroll_area::State::load(&ctx, id).unwrap().offset.y;
    state.load_all(2000);
    for _ in 0..3 {
        frame(&mut state, 0.0);
    }
    let after = egui::scroll_area::State::load(&ctx, id).unwrap().offset.y;
    assert!(after > before + 80_000.0, "{before} -> {after}");
    assert!(!state.at_bottom);
}
