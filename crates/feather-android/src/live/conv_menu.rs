use super::{Live, NavEntry};
use crate::{
    chat::{MUTED, NAVY, PANEL},
    rich::{bold, AMBER, CORAL, SKY, TEXT},
};
use egui::{vec2, Color32, Frame, RichText, Sense, Ui};
use fchat_core::{ChatSession, ConnectionStatus};
use fchat_protocol::ClientCommand;

#[derive(Clone)]
pub(super) struct ConvMenu {
    pub key: String,
    pub name: String,
    pub target_id: String,
    pub is_private: bool,
}

pub(super) fn is_pinned(chat: &ChatSession, is_private: bool, target_id: &str) -> bool {
    if is_private {
        chat.char_settings
            .pinned_private
            .iter()
            .any(|p| p.eq_ignore_ascii_case(target_id))
    } else {
        chat.char_settings
            .pinned_channels
            .iter()
            .any(|p| p.eq_ignore_ascii_case(target_id))
    }
}

pub(super) fn toggle_pin(chat: &mut ChatSession, is_private: bool, target_id: &str) -> bool {
    let list = if is_private {
        &mut chat.char_settings.pinned_private
    } else {
        &mut chat.char_settings.pinned_channels
    };
    let pinned = if list.iter().any(|p| p.eq_ignore_ascii_case(target_id)) {
        list.retain(|p| !p.eq_ignore_ascii_case(target_id));
        false
    } else {
        list.push(target_id.to_owned());
        true
    };
    if is_private {
        chat.apply_private_order();
    } else {
        chat.apply_channel_order();
    }
    chat.save_char_settings();
    pinned
}

impl Live {
    pub(super) fn show_conv_menu(&mut self, ctx: &egui::Context, chat: &mut ChatSession) {
        let Some(menu) = self.conv_menu.clone() else {
            return;
        };
        let pinned = is_pinned(chat, menu.is_private, &menu.target_id);
        let bookmarked = menu.is_private
            && chat
                .with_character(&menu.name, |c| c.is_bookmarked)
                .unwrap_or(false);
        let ignored = menu.is_private && chat.is_ignored(&menu.name);

        let screen = ctx.screen_rect();
        let mut dismiss = false;
        let mut do_pin = false;
        let mut do_close = false;
        let mut do_profile = false;
        let mut do_bookmark = false;
        let mut do_ignore = false;

        egui::Area::new(egui::Id::new("conv-menu-backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(screen, 0, Color32::from_black_alpha(150));
                if bg_resp.clicked() {
                    dismiss = true;
                }
            });

        egui::Area::new(egui::Id::new("conv-menu-sheet"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -14.0))
            .show(ctx, |ui| {
                let width = (screen.width() - 28.0).clamp(240.0, 420.0);
                Frame::new()
                    .fill(NAVY)
                    .stroke(egui::Stroke::new(1.0_f32, PANEL))
                    .corner_radius(16)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.label(RichText::new(&menu.name).font(bold(18.0)).color(TEXT));
                        ui.label(
                            RichText::new(if menu.is_private {
                                "Private conversation"
                            } else {
                                "Channel"
                            })
                            .size(13.0)
                            .color(MUTED),
                        );
                        ui.add_space(2.0);
                        let item = |ui: &mut Ui, label: &str, color: Color32| {
                            ui.add_sized(
                                [width, 46.0],
                                egui::Button::new(RichText::new(label).font(bold(15.0)).color(color))
                                    .fill(PANEL)
                                    .corner_radius(12),
                            )
                            .clicked()
                        };
                        if item(ui, if pinned { "Unpin" } else { "Pin" }, SKY) {
                            do_pin = true;
                        }
                        if menu.is_private {
                            if item(ui, "Profile", TEXT) {
                                do_profile = true;
                            }
                            if item(
                                ui,
                                if bookmarked { "Unbookmark" } else { "Bookmark" },
                                if bookmarked { AMBER } else { TEXT },
                            ) {
                                do_bookmark = true;
                            }
                            if item(
                                ui,
                                if ignored { "Unignore" } else { "Ignore" },
                                CORAL,
                            ) {
                                do_ignore = true;
                            }
                        }
                        if item(
                            ui,
                            if menu.is_private { "Close" } else { "Leave" },
                            CORAL,
                        ) {
                            do_close = true;
                        }
                        if item(ui, "Cancel", MUTED) {
                            dismiss = true;
                        }
                    });
            });

        if do_pin {
            let now_pinned = toggle_pin(chat, menu.is_private, &menu.target_id);
            self.notice = if now_pinned {
                format!("Pinned {}.", menu.name)
            } else {
                format!("Unpinned {}.", menu.name)
            };
            dismiss = true;
        }
        if do_profile {
            self.conv_menu = None;
            self.open_profile(chat, &menu.name, ctx);
            return;
        }
        if do_bookmark {
            self.profile
                .toggle_bookmark(&menu.name, !bookmarked, ctx.clone());
            self.notice = if bookmarked {
                format!("Removing bookmark for {}…", menu.name)
            } else {
                format!("Bookmarking {}…", menu.name)
            };
            dismiss = true;
        }
        if do_ignore {
            let low = menu.name.to_lowercase();
            if chat.status == ConnectionStatus::Connected {
                let cmd = if ignored {
                    ClientCommand::IgnDelete {
                        character: menu.name.clone(),
                    }
                } else {
                    ClientCommand::IgnAdd {
                        character: menu.name.clone(),
                    }
                };
                chat.send_protocol(cmd);
            }
            if ignored {
                chat.ignore_list.retain(|n| n != &low);
                chat.with_character_mut(&menu.name, |c| c.is_ignored = false);
                self.notice = format!("Unignored {}.", menu.name);
            } else {
                if !chat.ignore_list.contains(&low) {
                    chat.ignore_list.push(low);
                }
                chat.with_character_mut(&menu.name, |c| c.is_ignored = true);
                self.notice = format!("Ignored {}.", menu.name);
            }
            dismiss = true;
        }
        if do_close {
            chat.close_conversation(&menu.key);
            self.nav_stack
                .retain(|e| !matches!(e, NavEntry::Feed(k) if k == &menu.key));
            dismiss = true;
        }
        if dismiss {
            self.conv_menu = None;
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "conv_menu_tests.rs"]
mod tests;
