#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod ads;
mod app;
mod audio;
mod backup_modal;
mod bbcode;
mod bbcode_editor;
mod syncing;
use bbcode::render as bbcode_render;
mod bbcode_select;
mod cache;
mod char_select;
mod chat;
mod chat_overlays;
#[cfg(any(debug_assertions, feature = "dev-tools"))]
mod dev_tools;
mod eicon_maker;
mod emoji;
mod fonts;
mod friend_modal;
mod guestbook_tab;
mod hover_card;
mod icons;
mod instance;
mod log_viewer;
mod login_view;
mod media;
mod media_ui;
mod modals;
#[cfg(all(windows, feature = "portable"))]
mod portable;
mod profile;
mod search_modal;
mod settings;
mod settings_modal;
mod sidebar_list;
mod spellcheck;
mod status_icon;
mod status_modal;
mod svg_silhouettes;
mod theme;
mod timezone;
mod tray;
mod unit_convert;
mod updater;
mod uploader;
mod user_list;
mod visualiser;
mod visualize_modal;
mod visualize_presets;
mod window_chrome;
#[cfg(all(windows, not(feature = "portable")))]
mod windows_setup;

use app::FeatherApp;

pub(crate) fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

#[cfg(windows)]
fn show_windows_error(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let msg_w: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: both pointers are NUL-terminated UTF-16 buffers valid for the duration of the call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            msg_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(windows)]
fn record_windows_crash(title: &str, message: &str) {
    let dir = fchat_storage::default_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("crash.log"), message);
    show_windows_error(title, message);
}

fn main() -> eframe::Result {
    #[cfg(windows)]
    {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            prev(info);
            let msg = format!("Feather encountered a fatal error:\n\n{info}");
            record_windows_crash("Feather — Crash", &msg);
        }));
    }

    #[cfg(all(windows, not(feature = "portable")))]
    let setup = match windows_setup::startup() {
        Ok(windows_setup::Launch::Exit) => return Ok(()),
        Ok(windows_setup::Launch::Run(setup)) => setup,
        Err(err) => {
            show_windows_error("Feather setup", &err.to_string());
            return Ok(());
        }
    };
    #[cfg(all(windows, feature = "portable"))]
    if let Err(err) = portable::init() {
        show_windows_error(
            "Feather Portable",
            &format!("Choose a writable folder for Feather and its data.\n\n{err}"),
        );
        return Ok(());
    }

    // Install rustls ring crypto provider for TLS (reqwest + tokio-tungstenite)
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,wgpu=warn,naga=warn")),
        )
        .init();

    let instance::Launch::Start(listener) = instance::claim() else {
        return Ok(());
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("feather")
        .with_title("Feather — Lightweight F-Chat Client")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([760.0, 520.0])
        .with_drag_and_drop(true);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    let startup_integrated_titlebar = crate::window_chrome::active(
        &fchat_storage::SettingsStore::new(fchat_storage::default_data_dir()).load_general(),
    );
    // The Windows setup window has no Feather title bar, so keep its native frame.
    #[cfg(all(windows, not(feature = "portable")))]
    let startup_integrated_titlebar = startup_integrated_titlebar && setup.is_none();
    #[cfg(any(target_os = "linux", windows))]
    if startup_integrated_titlebar {
        viewport = viewport.with_decorations(false);
    }
    #[cfg(target_os = "macos")]
    if startup_integrated_titlebar {
        viewport = viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_titlebar_buttons_shown(true);
    }

    // winit 0.30 only implements file drag-and-drop on X11/XWayland (not native Wayland).
    // Prefer XWayland when DISPLAY is available so dragging images into conversations works seamlessly.
    #[cfg(target_os = "linux")]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> =
        if crate::window_chrome::selects_x11() {
            Some(Box::new(|builder| {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            }))
        } else {
            None
        };
    #[cfg(windows)]
    let (event_loop_builder, bind_input) = app::windows_alt_codes::hooks();
    #[cfg(not(any(target_os = "linux", windows)))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = None;

    let options = eframe::NativeOptions {
        viewport,
        event_loop_builder,
        ..Default::default()
    };

    let res = eframe::run_native(
        "Feather",
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            bind_input(cc);
            if let Some(listener) = listener {
                listener.listen(cc.egui_ctx.clone());
            }
            #[cfg(all(windows, not(feature = "portable")))]
            if let Some(setup) = setup {
                return Ok(setup.begin(&cc.egui_ctx));
            }
            Ok(Box::new(FeatherApp::new(&cc.egui_ctx)))
        }),
    );
    #[cfg(all(windows, feature = "portable"))]
    portable::cleanup();
    #[cfg(windows)]
    if let Err(ref err) = res {
        let msg = format!("Feather could not start:\n\n{err}");
        record_windows_crash("Feather — Startup Error", &msg);
    }
    res
}
