//! Window controls and the left-hand window menu for Feather's integrated title bar.

use crate::app::tools_menu::{render_tools_menu_items, tools_item_width, ToolChoice};
use crate::fonts::bold_font_family;
use crate::icons::{paint_icon, IconKind};
use crate::theme::ThemePalette;
#[cfg(not(target_os = "macos"))]
use egui::viewport::ResizeDirection;
use egui::{Color32, PointerButton, Response, Sense, Vec2, ViewportCommand};

pub(super) enum TitleBarAction {
    Settings,
    ManageData,
    Logs,
    Tool(ToolChoice),
}

/// Let empty title-bar space move the window; double-clicking it toggles maximize.
pub(super) fn handle_titlebar_drag(ui: &mut egui::Ui, ctx: &egui::Context) {
    let drag = ui.interact(
        ui.max_rect(),
        ui.id().with("titlebar_drag"),
        Sense::click_and_drag(),
    );
    if drag.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
}

/// Render the dropdown beside the Feather name. The selected action is handled by the tab bar.
pub(super) fn render_titlebar_menu(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
) -> Option<TitleBarAction> {
    render_titlebar_menu_inner(ui, palette).0
}

fn render_titlebar_menu_inner(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
) -> (Option<TitleBarAction>, Response) {
    let popup_id = ui.make_persistent_id("feather_titlebar_menu");
    let open = ui.memory(|m| m.is_popup_open(popup_id));
    let trigger = menu_trigger_button(ui, palette, open)
        .on_hover_text("Window menu: settings, data, tools and logs");
    if trigger.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    let item_w = tools_item_width(ui, palette).max(300.0);
    let mut chosen = None;
    egui::popup_below_widget(
        ui,
        popup_id,
        &trigger,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_width(item_w);
            ui.spacing_mut().item_spacing.y = 4.0;
            if menu_row(
                ui,
                palette,
                item_w,
                IconKind::Settings,
                "Settings",
                "Preferences, themes and appearance",
            )
            .clicked()
            {
                chosen = Some(TitleBarAction::Settings);
            }
            if menu_row(
                ui,
                palette,
                item_w,
                IconKind::ImportBox,
                "Manage Data",
                "Import, export, backups and syncing",
            )
            .clicked()
            {
                chosen = Some(TitleBarAction::ManageData);
            }

            if let Some(choice) = render_tools_menu_items(ui, palette, item_w) {
                chosen = Some(TitleBarAction::Tool(choice));
            }

            if menu_row(
                ui,
                palette,
                item_w,
                IconKind::ScrollLogs,
                "Logs",
                "Browse conversation and server logs",
            )
            .clicked()
            {
                chosen = Some(TitleBarAction::Logs);
            }
        },
    );
    if chosen.is_some() {
        ui.memory_mut(|m| m.close_popup());
    }
    (chosen, trigger)
}

fn menu_trigger_button(ui: &mut egui::Ui, palette: &ThemePalette, open: bool) -> Response {
    let compact = crate::theme::is_compact(ui.ctx());
    let size = if compact { 20.0 } else { 24.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_responsive(response.id, response.hovered() || open);
    if hover > 0.02 {
        ui.painter().rect_filled(
            rect,
            if compact { 4.5 } else { 7.0 },
            with_alpha(palette.button_hover_bg(), hover),
        );
    }
    let col = if open {
        palette.accent_hover
    } else {
        blend_color(palette.text_muted, palette.accent_hover, hover)
    };
    paint_icon(
        ui.painter(),
        rect.center(),
        if compact { 11.0 } else { 13.0 },
        if open {
            IconKind::ChevronUp
        } else {
            IconKind::ChevronDown
        },
        col,
    );
    response
}

fn menu_row(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    width: f32,
    icon: IconKind,
    title: &str,
    subtitle: &str,
) -> Response {
    let w = width.max(ui.available_width());
    let h = 44.0_f32;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 6.0, palette.button_hover_bg());
    }
    let icon_col = if response.hovered() {
        palette.accent_hover
    } else {
        palette.text_muted
    };
    let icon_box = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        Vec2::splat(26.0),
    );
    ui.painter().rect_filled(
        icon_box,
        6.0,
        if response.hovered() {
            palette.panel_bg
        } else {
            palette.sidebar_bg
        },
    );
    paint_icon(ui.painter(), icon_box.center(), 15.0, icon, icon_col);

    let text_x = icon_box.right() + 10.0;
    let title_col = palette.text_primary;
    let title_galley = ui.painter().layout_no_wrap(
        title.to_string(),
        egui::FontId::new(13.0, bold_font_family()),
        title_col,
    );
    let sub_galley = ui.painter().layout_no_wrap(
        subtitle.to_string(),
        egui::FontId::proportional(11.5),
        palette.text_muted,
    );
    let title_h = title_galley.size().y;
    let total_text_h = title_h + 2.0 + sub_galley.size().y;
    let top_y = rect.center().y - total_text_h * 0.5;
    ui.painter()
        .galley(egui::pos2(text_x, top_y), title_galley, title_col);
    ui.painter().galley(
        egui::pos2(text_x, top_y + title_h + 2.0),
        sub_galley,
        palette.text_muted,
    );
    response
}

/// Render minimize, maximize/restore and close at the right end of the title bar.
#[cfg(not(target_os = "macos"))]
pub(super) fn render_window_controls(ui: &mut egui::Ui, palette: &ThemePalette) {
    let ctx = ui.ctx().clone();
    let compact = crate::theme::is_compact(&ctx);
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let height = ui.available_height().max(18.0);
    let width = if compact { 28.0 } else { 36.0 };

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let close = window_control_button(ui, palette, width, height, IconKind::Close, true)
            .on_hover_text("Close");
        if close.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        let maximize = window_control_button(
            ui,
            palette,
            width,
            height,
            if maximized {
                IconKind::Restore
            } else {
                IconKind::Maximize
            },
            false,
        )
        .on_hover_text(if maximized { "Restore" } else { "Maximize" });
        if maximize.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }

        let minimize = window_control_button(ui, palette, width, height, IconKind::Minimize, false)
            .on_hover_text("Minimize");
        if minimize.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    });
}

#[cfg(not(target_os = "macos"))]
fn window_control_button(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    width: f32,
    height: f32,
    icon: IconKind,
    close: bool,
) -> Response {
    let compact = crate::theme::is_compact(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_responsive(response.id, response.hovered());
    if hover > 0.02 {
        let fill = if close {
            palette.danger
        } else {
            palette.button_hover_bg()
        };
        ui.painter().rect_filled(rect, 0.0, with_alpha(fill, hover));
    }
    let rest = palette.text_muted;
    let active = if close {
        Color32::WHITE
    } else {
        palette.text_primary
    };
    paint_icon(
        ui.painter(),
        rect.center(),
        if compact { 11.0 } else { 13.0 },
        icon,
        blend_color(rest, active, hover),
    );
    response
}

/// Add borderless resize handles around the window when the system frame is hidden.
#[cfg(not(target_os = "macos"))]
pub(super) fn handle_resize_edges(ctx: &egui::Context, compact: bool) {
    let (maximized, fullscreen) = ctx.input(|i| {
        let viewport = i.viewport();
        (
            viewport.maximized.unwrap_or(false),
            viewport.fullscreen.unwrap_or(false),
        )
    });
    if maximized || fullscreen {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ctx.screen_rect();
    if pos.x < rect.left() || pos.x > rect.right() || pos.y < rect.top() || pos.y > rect.bottom() {
        return;
    }

    let margin = if compact { 2.0 } else { 4.0 };
    let left = pos.x <= rect.left() + margin;
    let right = pos.x >= rect.right() - margin;
    let top = pos.y <= rect.top() + margin;
    let bottom = pos.y >= rect.bottom() - margin;
    let direction = match (left, right, top, bottom) {
        (true, _, true, _) => Some(ResizeDirection::NorthWest),
        (_, true, true, _) => Some(ResizeDirection::NorthEast),
        (true, _, _, true) => Some(ResizeDirection::SouthWest),
        (_, true, _, true) => Some(ResizeDirection::SouthEast),
        (_, _, true, _) => Some(ResizeDirection::North),
        (_, _, _, true) => Some(ResizeDirection::South),
        (true, _, _, _) => Some(ResizeDirection::West),
        (_, true, _, _) => Some(ResizeDirection::East),
        _ => None,
    };
    let Some(direction) = direction else {
        return;
    };

    ctx.set_cursor_icon(match direction {
        ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
        ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => egui::CursorIcon::ResizeNwSe,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => egui::CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary)) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

fn blend_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn with_alpha(color: Color32, t: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        ((t.clamp(0.0, 1.0)) * color.a() as f32).round() as u8,
    )
}

#[cfg(test)]
mod tests;
