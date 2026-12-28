use crate::media::ImageCache;
use egui::{Align2, ScrollArea, Sense, TextStyle, Ui};
use fchat_core::ChatSession;
use std::collections::HashMap;

pub(super) fn matches<'a>(query: &str, session: &'a ChatSession, in_chat: bool) -> Vec<&'a str> {
    let query = query.trim().to_lowercase();
    let channel = in_chat
        .then(|| session.active_conversation())
        .and_then(|conv| conv.channel_id.as_ref())
        .and_then(|id| session.channels.get(&id.to_lowercase()));
    let members = channel
        .into_iter()
        .flat_map(|c| c.members.values().map(|m| &m.name));
    // Keep display spelling from the first source, independent of presence or sidebar filters.
    let mut unique = HashMap::new();
    let mut add = |priority: u8, name: &'a String| {
        let name = name.trim();
        if name.is_empty() || name.contains(['[', ']', '\n', '\r']) {
            return;
        }
        let key = name.to_lowercase();
        if key.starts_with(&query) {
            let rank = if key == query { 0 } else { priority };
            unique.entry(key).or_insert((rank, name));
        }
    };
    add(1, &session.own_character);
    for name in &session.account_characters {
        add(2, name);
    }
    for name in &session.friend_list {
        add(3, name);
    }
    for name in &session.bookmark_list {
        add(4, name);
    }
    for name in members {
        add(5, name);
    }
    let mut entries: Vec<_> = unique
        .into_iter()
        .map(|(key, (rank, name))| (rank, key, name))
        .collect();
    entries.sort_unstable();
    entries.into_iter().map(|(_, _, name)| name).collect()
}

pub(super) fn rows<'a>(
    ui: &mut Ui,
    names: &[&'a str],
    query: &str,
    tab: bool,
    images: &mut ImageCache,
) -> Option<&'a str> {
    const HEIGHT: f32 = 34.;
    ui.set_width(268.);
    let mut clicked = None;
    let id = ui.id().with("name_query");
    let hash = egui::Id::new(query);
    let reset = ui.data_mut(|data| {
        let changed = data.get_temp::<egui::Id>(id) != Some(hash);
        data.insert_temp(id, hash);
        changed
    });
    let mut scroll =
        ScrollArea::vertical().max_height(5. * HEIGHT + 4. * ui.spacing().item_spacing.y);
    if reset {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    scroll.show_rows(ui, HEIGHT, names.len(), |ui, rows| {
        let mut highlighted = false;
        for i in rows {
            let name = names[i];
            let (rect, button) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let selected = !highlighted && rect.center().y >= ui.clip_rect().top();
            highlighted |= selected;
            let visuals = ui.style().interact_selectable(&button, selected);
            ui.painter().rect_filled(rect, 4., visuals.weak_bg_fill);
            if let Some((tex, _)) = images.get_or_load_avatar(ui.ctx(), name) {
                let size = egui::Vec2::splat(30.);
                egui::Image::new((tex.id(), size))
                    .corner_radius(3.)
                    .paint_at(
                        ui,
                        egui::Rect::from_min_size(rect.min + egui::vec2(2., 2.), size),
                    );
            }
            let fg = visuals.text_color();
            let label = rect.shrink2(egui::vec2(4., 0.));
            let mut clip = label;
            if selected {
                clip.max.x -= 30.;
                ui.painter().text(
                    label.right_center(),
                    Align2::RIGHT_CENTER,
                    "Tab",
                    TextStyle::Small.resolve(ui.style()),
                    fg,
                );
            }
            ui.painter().with_clip_rect(clip).text(
                label.left_center() + egui::vec2(34., 0.),
                Align2::LEFT_CENTER,
                name,
                TextStyle::Body.resolve(ui.style()),
                fg,
            );
            if (selected && tab) || button.on_hover_text(name).clicked() {
                clicked = Some(name);
            }
        }
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_core::Conversation;
    use fchat_protocol::{Channel, ChannelMember, ChannelMode};

    #[test]
    fn uses_account_lists_and_only_the_current_chat_channel() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let mut session = super::super::test_session(&dir);
        session.account_characters = vec!["Alice".into(), "Alicia".into()];
        session.friend_list = vec!["Ali Friend".into(), "Offline".into()];
        session.bookmark_list = vec!["ali friend".into(), "Ali Bookmark".into()];
        for (id, name) in [("Room", "Ali"), ("Elsewhere", "Ali Other")] {
            let mut channel = Channel::new(id, id);
            for member in [name, "ALICE", "Ali Member"] {
                channel.members.insert(
                    member.into(),
                    ChannelMember {
                        name: member.into(),
                        rank: Default::default(),
                    },
                );
            }
            session.channels.insert(id.to_lowercase(), channel);
            session
                .channel_convs
                .push(Conversation::channel(id, id, ChannelMode::Both));
        }
        session.selected_key = session.channel_convs[0].key.clone();
        assert_eq!(
            matches("aLi", &session, true),
            [
                "Ali",
                "Alice",
                "Alicia",
                "Ali Friend",
                "Ali Bookmark",
                "Ali Member"
            ]
        );
        assert_eq!(
            matches("", &session, false),
            ["Alice", "Alicia", "Ali Friend", "Offline", "Ali Bookmark"]
        );
        session.selected_key = session.channel_convs[1].key.clone();
        assert_eq!(matches("ali o", &session, true), ["Ali Other"]);
        session
            .channels
            .get_mut("elsewhere")
            .unwrap()
            .members
            .remove("Ali Other");
        assert!(matches("ali o", &session, true).is_empty());
        session.selected_key = session.ensure_private_conversation("Partner");
        assert!(matches("Ali M", &session, true).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
