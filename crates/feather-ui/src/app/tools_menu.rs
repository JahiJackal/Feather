//! Top-bar Tools dropdown menu.

use crate::fonts::bold_font_family;
use crate::icons::{icon_text_dropdown_button, paint_icon, IconKind};
use crate::theme::ThemePalette;
use egui::{Sense, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToolChoice {
    Visualiser,
    EiconMaker,
    BbcodeEditor,
    ProfileMetadata,
}

const TOOL_ITEMS: &[(ToolChoice, IconKind, &str, &str)] = &[
    (
        ToolChoice::Visualiser,
        IconKind::Ruler,
        "Visualiser",
        "Compare heights, sizes & volumes",
    ),
    (
        ToolChoice::EiconMaker,
        IconKind::Grid,
        "Eicon Studio",
        "Create 100×100 GIF & PNG eicon grids",
    ),
    (
        ToolChoice::BbcodeEditor,
        IconKind::CodeBrackets,
        "BBCode Editor",
        "Write & preview profile and guestbook BBCode",
    ),
    (
        ToolChoice::ProfileMetadata,
        IconKind::UserCircle,
        "Profile Metadata",
        "Create BBCode for your portrait, colors & sizes",
    ),
];

pub(super) fn render_tools_dropdown(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
) -> Option<ToolChoice> {
    let tools_popup_id = ui.make_persistent_id("top_bar_tools_dropdown");
    let tools_open = ui.memory(|m| m.is_popup_open(tools_popup_id));
    let tools_resp = icon_text_dropdown_button(
        ui,
        IconKind::Wrench,
        "Tools",
        tools_open,
        palette.text_muted,
        palette.button_hover_bg(),
        palette.text_primary,
    )
    .on_hover_text("Open tools for characters, images and BBCode");
    if tools_resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(tools_popup_id));
    }

    let item_w = tools_item_width(ui, palette);
    let popup_w = item_w + 18.0;
    let mut anchor = tools_resp.rect;
    anchor.min.x = (anchor.right() - popup_w).max(6.0);
    anchor.max.x = anchor.min.x + popup_w;

    let mut chosen = None;
    egui::popup_below_widget(
        ui,
        tools_popup_id,
        &tools_resp.with_new_rect(anchor),
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.set_width(item_w);
            ui.spacing_mut().item_spacing.y = 4.0;
            if let Some(choice) = render_tools_menu_items(ui, palette, item_w) {
                chosen = Some(choice);
            }
        },
    );
    chosen
}

pub(super) fn tools_item_width(ui: &mut egui::Ui, palette: &ThemePalette) -> f32 {
    let max_text_w = TOOL_ITEMS
        .iter()
        .flat_map(|(_, _, title, sub)| {
            [
                ui.painter()
                    .layout_no_wrap(
                        (*title).to_string(),
                        egui::FontId::new(13.0, bold_font_family()),
                        palette.text_primary,
                    )
                    .size()
                    .x,
                ui.painter()
                    .layout_no_wrap(
                        (*sub).to_string(),
                        egui::FontId::proportional(11.5),
                        palette.text_muted,
                    )
                    .size()
                    .x,
            ]
        })
        .fold(0.0_f32, f32::max);

    // Icon column (46px) + text width + right padding (16px) + popup frame margins (18px).
    (46.0 + max_text_w + 16.0).ceil().max(264.0)
}

pub(super) fn render_tools_menu_items(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    item_w: f32,
) -> Option<ToolChoice> {
    let mut chosen = None;
    for &(choice, icon, title, subtitle) in TOOL_ITEMS {
        if tools_menu_item(ui, palette, item_w, icon, title, subtitle) {
            chosen = Some(choice);
        }
    }
    chosen
}

fn tools_menu_item(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    width: f32,
    icon: IconKind,
    title: &str,
    subtitle: &str,
) -> bool {
    let w = width.max(ui.available_width());
    let h = 44.0_f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, 6.0, palette.button_hover_bg());
    }
    let icon_col = if resp.hovered() {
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
        if resp.hovered() {
            palette.panel_bg
        } else {
            palette.sidebar_bg
        },
    );
    paint_icon(ui.painter(), icon_box.center(), 15.0, icon, icon_col);

    let text_x = icon_box.right() + 10.0;
    let title_galley = ui.painter().layout_no_wrap(
        title.to_string(),
        egui::FontId::new(13.0, bold_font_family()),
        palette.text_primary,
    );
    let sub_galley = ui.painter().layout_no_wrap(
        subtitle.to_string(),
        egui::FontId::proportional(11.5),
        palette.text_muted,
    );
    let title_h = title_galley.size().y;
    let total_text_h = title_h + 2.0 + sub_galley.size().y;
    let top_y = rect.center().y - total_text_h * 0.5;
    ui.painter().galley(
        egui::pos2(text_x, top_y),
        title_galley,
        palette.text_primary,
    );
    ui.painter().galley(
        egui::pos2(text_x, top_y + title_h + 2.0),
        sub_galley,
        palette.text_muted,
    );
    resp.clicked()
}
