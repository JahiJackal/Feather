//! Platform checks for Feather's own window controls.
//!
//! The integrated title bar is available on Windows, macOS, and Linux sessions
//! that use X11 or XWayland. Native Wayland compositors may require server-side
//! decorations, so that path keeps the system title bar. macOS keeps its native
//! traffic lights and extends the app content beneath a transparent title bar.

use fchat_storage::GeneralSettings;

#[cfg(target_os = "macos")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Startup prefers X11/XWayland when `DISPLAY` is available unless explicitly
/// overridden. This mirrors the event-loop choice in `main`.
#[cfg(target_os = "linux")]
pub(crate) fn selects_x11() -> bool {
    x11_requested(
        std::env::var_os("FCHAT_FORCE_WAYLAND").is_some(),
        std::env::var_os("DISPLAY").is_some(),
    )
}

#[cfg(target_os = "linux")]
fn x11_requested(force_wayland: bool, has_display: bool) -> bool {
    !force_wayland && has_display
}

/// Whether this running session supports drawing its own window controls.
pub(crate) fn supported() -> bool {
    #[cfg(target_os = "linux")]
    {
        selects_x11()
    }
    #[cfg(windows)]
    {
        true
    }
    #[cfg(target_os = "macos")]
    {
        true
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        false
    }
}

/// Whether the window should use Feather's title bar instead of native decorations.
pub(crate) fn active(general: &GeneralSettings) -> bool {
    supported() && general.integrated_titlebar
}

/// Apply the title-bar style for the current platform.
///
/// Windows and Linux hide their native frame and draw Feather's controls.
/// macOS keeps the real traffic lights and extends the content under a
/// transparent title bar.
pub(crate) fn apply(
    ctx: &egui::Context,
    frame: Option<&eframe::Frame>,
    integrated: bool,
) {
    #[cfg(target_os = "macos")]
    {
        let Some(frame) = frame else {
            tracing::warn!("Window handle unavailable while applying the macOS title bar");
            return;
        };
        let Ok(handle) = frame.window_handle() else {
            tracing::warn!("Window handle unavailable while applying the macOS title bar");
            return;
        };
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            tracing::warn!("Unexpected window handle while applying the macOS title bar");
            return;
        };
        set_macos_titlebar(handle.ns_view, integrated);
        ctx.request_repaint();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = frame;
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!integrated));
    }
}

#[cfg(target_os = "macos")]
fn set_macos_titlebar(ns_view: std::ptr::NonNull<std::ffi::c_void>, integrated: bool) {
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSWindow, NSWindowStyleMask, NSWindowTitleVisibility};

    // SAFETY: eframe supplies the live NSView for its window on the main thread.
    let view = unsafe { &*ns_view.as_ptr().cast::<AnyObject>() };
    // SAFETY: `window` is the NSWindow that owns the live view.
    let window: *mut NSWindow = unsafe { objc2::msg_send![view, window] };
    if window.is_null() {
        return;
    }
    // SAFETY: the pointer came from the live NSView and is valid for this call.
    let window = unsafe { &*window };
    let mut style = window.styleMask();
    if integrated {
        style |= NSWindowStyleMask::FullSizeContentView;
    } else {
        style &= !NSWindowStyleMask::FullSizeContentView;
    }
    window.setStyleMask(style);
    window.setTitlebarAppearsTransparent(integrated);
    window.setTitleVisibility(if integrated {
        NSWindowTitleVisibility::NSWindowTitleHidden
    } else {
        NSWindowTitleVisibility::NSWindowTitleVisible
    });
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn x11_request_needs_a_display_and_no_wayland_override() {
        assert!(x11_requested(false, true));
        assert!(!x11_requested(true, true));
        assert!(!x11_requested(false, false));
        assert!(!x11_requested(true, false));
    }
}
