//! System tray icon with a context menu listing connected characters and a Quit action.

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// Actions requested by the tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// Focus/switch to the tab with this stable ID.
    FocusTab(usize),
    /// Quit Feather.
    Quit,
}

/// Create the tray icon with an empty menu. Returns `None` if the tray is unavailable.
pub fn build_tray(icon_rgba: Vec<u8>, width: u32, height: u32) -> Option<TrayIcon> {
    let icon = match Icon::from_rgba(icon_rgba, width, height) {
        Ok(icon) => icon,
        Err(e) => {
            tracing::warn!("Failed to build tray icon: {e}");
            return None;
        }
    };
    match TrayIconBuilder::new()
        .with_menu(Box::new(build_menu(&[])))
        .with_tooltip("Feather")
        .with_icon(icon)
        .build()
    {
        Ok(tray) => Some(tray),
        Err(e) => {
            tracing::warn!("Failed to create system tray icon: {e}");
            None
        }
    }
}

/// Replace the tray menu with one listing `names` (connected characters) plus Quit.
pub fn update_menu(tray: &TrayIcon, names: &[(usize, String)]) {
    tray.set_menu(Some(Box::new(build_menu(names))));
}

/// Drain pending tray menu events.
pub fn poll_events() -> Vec<TrayEvent> {
    let mut out = Vec::new();
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        let id = event.id.0;
        if id == "quit" {
            out.push(TrayEvent::Quit);
        } else if let Some(tab_id) = id.strip_prefix("char:") {
            if let Ok(tab_id) = tab_id.parse::<usize>() {
                out.push(TrayEvent::FocusTab(tab_id));
            }
        }
    }
    out
}

fn build_menu(names: &[(usize, String)]) -> Menu {
    let menu = Menu::new();
    if names.is_empty() {
        let _ = menu.append(&MenuItem::new("No characters connected", false, None));
    } else {
        for (tab_id, name) in names {
            let item = MenuItem::with_id(format!("char:{tab_id}"), name.clone(), true, None);
            let _ = menu.append(&item);
        }
    }
    let separator = PredefinedMenuItem::separator();
    let _ = menu.append(&separator);
    let quit = MenuItem::with_id("quit", "Quit Feather", true, None);
    let _ = menu.append(&quit);
    menu
}
