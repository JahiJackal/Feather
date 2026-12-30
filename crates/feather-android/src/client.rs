//! One account at a time. UI state is local, protocol and conversation state live in ChatSession.
use crate::{
    chat::{Chat, NAVY, PANEL},
    chooser::{Action, Chooser},
    live::Live,
    media::Media,
    rich::{bold, SKY, TEXT},
};
use egui::{Context, RichText, Ui};
use fchat_protocol::{ApiClient, ApiError};
use std::{path::PathBuf, sync::mpsc, time::Duration};
use tokio::runtime::{Builder, Runtime};

use crate::input::{Field, Prompt};

pub fn button(ui: &mut Ui, text: impl Into<String>) -> bool {
    ui.add_sized(
        [ui.available_width(), 48.0],
        egui::Button::new(RichText::new(text).size(16.0).color(TEXT))
            .fill(PANEL)
            .corner_radius(12)
            .truncate(),
    )
    .clicked()
}

pub fn page(ctx: &Context, draw: impl FnOnce(&mut Ui)) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(NAVY))
        .show(ctx, |ui| {
            let mut area = ui
                .available_rect_before_wrap()
                .shrink2(egui::vec2(14.0, 10.0));
            let center = area.center();
            let half = (area.width() * 0.5).min(350.0);
            area.min.x = center.x - half;
            area.max.x = center.x + half;
            let mut content = ui.new_child(egui::UiBuilder::new().max_rect(area));
            content.shrink_clip_rect(area);
            content.spacing_mut().item_spacing.y = 7.0;
            draw(&mut content);
        });
}

struct Account {
    api: ApiClient,
    name: String,
    password: String,
    chooser: Chooser,
    remember: Option<bool>,
}

type Reply = Result<Account, &'static str>;

enum Stage {
    Login,
    Offline,
    Waiting(mpsc::Receiver<Reply>),
    Error(&'static str),
    Choose(Box<Account>),
    Online {
        account: Box<Account>,
        sessions: Vec<Live>,
        active: usize,
        choosing: bool,
    },
}

pub struct Client {
    demo: Chat,
    root: Option<PathBuf>,
    sync: crate::syncing::Panel,
    bg: crate::live::Background,
    stage: Stage,
    runtime: Option<Runtime>,
}

impl Client {
    #[cfg(test)]
    pub fn new(root: Option<PathBuf>) -> Self {
        Self::with_background(root, crate::live::Background::default())
    }

    pub fn with_background(root: Option<PathBuf>, bg: crate::live::Background) -> Self {
        Self {
            demo: Chat::default(),
            sync: crate::syncing::Panel::new(root.clone()),
            bg,
            root,
            stage: Stage::Login,
            runtime: None,
        }
    }

    pub fn connection_info(&self) -> Option<(String, &'static str)> {
        let Stage::Online {
            sessions, active, ..
        } = &self.stage
        else {
            return None;
        };
        let (name, status) = sessions.get(*active)?.connection_info();
        let label = if sessions.len() > 1 {
            format!("{name} (+{})", sessions.len() - 1)
        } else {
            name
        };
        Some((label, status))
    }

    pub fn open_conversation(&mut self, key: &str) {
        if let Stage::Online {
            sessions,
            active,
            choosing,
            ..
        } = &mut self.stage
        {
            if sessions
                .get_mut(*active)
                .is_some_and(|live| live.open_conversation(key))
            {
                *choosing = false;
                self.sync.close();
                return;
            }
            for (idx, live) in sessions.iter_mut().enumerate() {
                if idx != *active && live.open_conversation(key) {
                    *active = idx;
                    *choosing = false;
                    self.sync.close();
                    return;
                }
            }
        }
    }

    fn login(&mut self, name: String, password: String, remember: bool) {
        let Some(root) = self.root.clone() else {
            self.stage = Stage::Error("Android app storage is unavailable.");
            return;
        };
        let Ok(runtime) = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
        else {
            self.stage = Stage::Error("Could not start networking.");
            return;
        };
        let (tx, rx) = mpsc::channel();
        runtime.spawn(async move {
            let api = ApiClient::new();
            let reply = match api.get_ticket(&name, &password, None).await {
                Ok(ticket) if !ticket.characters.is_empty() => {
                    let chooser = Chooser::new(
                        fchat_storage::SettingsStore::new(root),
                        ticket.characters.into_keys().collect(),
                        ticket.default_character,
                        Media::new(tokio::runtime::Handle::current(), api.clone()),
                    );
                    Ok(Account {
                        api,
                        name,
                        password,
                        chooser,
                        remember: Some(remember),
                    })
                }
                Ok(_) => Err("There are no characters on this account."),
                Err(ApiError::Server(_)) => {
                    Err("F-List declined sign-in. Check your account and password.")
                }
                Err(_) => Err("Could not reach F-List or read its reply. Check your connection."),
            };
            let _ = tx.send(reply);
        });
        self.runtime = Some(runtime);
        self.stage = Stage::Waiting(rx);
    }

    pub fn reset(&mut self) {
        self.stage = Stage::Login;
        self.sync.close();
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }

    pub fn finish(&mut self, prompt: Prompt, result: &str) {
        match prompt {
            Prompt::Demo(_) => self.demo.finish(result),
            Prompt::Login => {
                if result == "C" {
                    self.stage = Stage::Offline;
                    return;
                }
                if result == "Y" {
                    self.sync.open();
                    return;
                }
                if let Some((name, password)) = result
                    .strip_prefix(['R', 'S'])
                    .and_then(|s| s.split_once('\n'))
                {
                    if !name.trim().is_empty() && !password.is_empty() {
                        self.reset();
                        self.login(name.trim().into(), password.into(), result.starts_with('R'));
                    }
                }
            }
            Prompt::PairCode(_) => self.sync.finish(result),
            Prompt::Characters(_) => {
                if let Some(query) = result.strip_prefix('S') {
                    match &mut self.stage {
                        Stage::Choose(account) => account.chooser.filter(query),
                        Stage::Online {
                            account,
                            choosing: true,
                            ..
                        } => account.chooser.filter(query),
                        _ => {}
                    }
                }
            }
            other => {
                if let Stage::Online {
                    sessions,
                    active,
                    choosing: false,
                    ..
                } = &mut self.stage
                {
                    if let Some(live) = sessions.get_mut(*active) {
                        live.finish(other, result);
                    }
                }
            }
        }
    }

    // Called once after a successful ticket response, never on submission.
    pub fn accepted_login(&mut self) -> Option<(&str, &str, bool)> {
        let Stage::Choose(account) = &mut self.stage else {
            return None;
        };
        let remember = account.remember.take()?;
        Some((&account.name, &account.password, remember))
    }

    pub fn show(&mut self, ctx: &Context) -> Option<Field> {
        if let Stage::Waiting(rx) = &self.stage {
            match rx.try_recv() {
                Ok(Ok(account)) => self.stage = Stage::Choose(Box::new(account)),
                Ok(Err(msg)) => self.stage = Stage::Error(msg),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stage = Stage::Error("Sign-in stopped unexpectedly.")
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100))
                }
            }
        }
        let (sync_frame, prompted, pair_field) = self.sync.poll(ctx);
        if sync_frame.logs_changed {
            ctx.request_repaint();
        }
        match &mut self.stage {
            Stage::Online {
                account, sessions, ..
            } => {
                for live in sessions.iter_mut() {
                    for update in &sync_frame.pins_updated {
                        live.apply_update(update);
                    }
                    live.activity = sync_frame.activity.clone();
                }
                if !sync_frame.pins_updated.is_empty() {
                    account.chooser.reload_pins();
                }
            }
            Stage::Choose(account) if !sync_frame.pins_updated.is_empty() => {
                account.chooser.reload_pins();
            }
            _ => {}
        }
        if prompted {
            return pair_field;
        }
        if self.sync.is_open() {
            self.sync.show(ctx);
            return None;
        }
        let mut cancel = false;
        let mut pick = None;
        let mut prompt = None;
        match &mut self.stage {
            Stage::Offline => return self.demo.show(ctx),
            Stage::Online {
                account,
                sessions,
                active,
                choosing,
            } => {
                if *choosing {
                    let connected: Vec<String> =
                        sessions.iter().map(Live::own_character).collect();
                    let mut back = false;
                    let mut open_sync = false;
                    let mut next_char = None;
                    page(ctx, |ui| {
                        match account
                            .chooser
                            .show_with_connected(ui, &account.name, &connected)
                        {
                            Action::Cancel => back = true,
                            Action::Sync => open_sync = true,
                            Action::Filter(field) => prompt = Some(field),
                            Action::Connect(name) => next_char = Some(name),
                        }
                    });
                    if open_sync {
                        self.sync.open();
                        ctx.request_repaint();
                        return None;
                    }
                    if back {
                        *choosing = false;
                        ctx.request_repaint();
                        return None;
                    }
                    if let Some(character) = next_char {
                        if let Some(existing) = sessions
                            .iter()
                            .position(|s| s.own_character().eq_ignore_ascii_case(&character))
                        {
                            *active = existing;
                            *choosing = false;
                            ctx.request_repaint();
                            return None;
                        }
                        if let (Some(root), Some(rt)) = (&self.root, &self.runtime) {
                            let mut live = Live::new(
                                root,
                                account.name.clone(),
                                account.password.clone(),
                                character,
                            );
                            live.media = Media::new(rt.handle().clone(), account.api.clone());
                            live.connect(rt, account.api.clone(), ctx.clone(), self.bg.clone());
                            sessions.push(live);
                            *active = sessions.len() - 1;
                            *choosing = false;
                            ctx.request_repaint();
                            return None;
                        }
                    }
                } else {
                    let total = sessions.len();
                    if let Some(live) = sessions.get_mut(*active) {
                        live.character_index = *active;
                        live.character_count = total;
                        prompt = live.show(ctx);
                        cancel = live.logout;
                        let delta = std::mem::take(&mut live.switch_character);
                        let add_char = std::mem::take(&mut live.add_character_requested);
                        let disconnect_one = std::mem::take(&mut live.disconnect_character);
                        if std::mem::take(&mut live.sync_requested) {
                            self.sync.open();
                            ctx.request_repaint();
                            return None;
                        }
                        if add_char {
                            *choosing = true;
                            ctx.request_repaint();
                            return None;
                        }
                        if disconnect_one {
                            if total <= 1 {
                                cancel = true;
                            } else {
                                sessions.remove(*active);
                                *active = (*active).min(sessions.len() - 1);
                                ctx.request_repaint();
                                return None;
                            }
                        } else if delta != 0 && total > 1 {
                            *active = (*active as isize + delta).rem_euclid(total as isize) as usize;
                            ctx.request_repaint();
                            return None;
                        }
                    }
                }
            }
            Stage::Choose(account) => {
                page(ctx, |ui| match account.chooser.show(ui, &account.name) {
                    Action::Cancel => cancel = true,
                    Action::Sync => {
                        self.sync.open();
                        ctx.request_repaint();
                    }
                    Action::Filter(field) => prompt = Some(field),
                    Action::Connect(name) => pick = Some(name),
                })
            }
            state => page(ctx, |ui| {
                ui.add_space((ui.available_height() * 0.25).min(180.0));
                ui.label(RichText::new("Feather").font(bold(27.0)).color(SKY));
                match state {
                    Stage::Login => prompt = Some(Field::login()),
                    Stage::Waiting(_) => {
                        ui.spinner();
                        ui.label(RichText::new("Signing in to F-List…").color(TEXT));
                        cancel = button(ui, "Cancel");
                    }
                    Stage::Error(msg) => {
                        ui.colored_label(TEXT, *msg);
                        cancel = button(ui, "Try again");
                    }
                    _ => {}
                }
            }),
        }
        if cancel {
            self.reset();
            ctx.request_repaint();
            return None;
        }
        if let Some(character) = pick {
            if let Stage::Choose(account) = std::mem::replace(&mut self.stage, Stage::Offline) {
                if let (Some(root), Some(rt)) = (&self.root, &self.runtime) {
                    let mut live = Live::new(
                        root,
                        account.name.clone(),
                        account.password.clone(),
                        character,
                    );
                    live.media = Media::new(rt.handle().clone(), account.api.clone());
                    live.connect(rt, account.api.clone(), ctx.clone(), self.bg.clone());
                    self.stage = Stage::Online {
                        account,
                        sessions: vec![live],
                        active: 0,
                        choosing: false,
                    };
                    ctx.request_repaint();
                }
            }
        }
        prompt
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_login_and_offline_input_do_not_start_a_connection() {
        let mut client = Client::new(None);
        assert!(matches!(client.stage, Stage::Login));
        client.finish(Prompt::Login, "C");
        assert!(client.accepted_login().is_none());
        let demo = Prompt::Demo("draft".into());
        assert_eq!(demo.fields(), ("message", "Write a message…", "draft"));
        client.finish(demo, "Slocal");
        assert!(client.runtime.is_none());
        assert!(matches!(client.stage, Stage::Offline));
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            client.show(ctx);
        });
    }
}

#[cfg(test)]
mod login_tests {
    use super::*;

    #[test]
    fn credentials_are_offered_to_android_once_after_acceptance() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".sync-devices.json"),
            r#"{"id":"00000000-0000-4000-8000-000000000002","enabled":false,"peers":{}}"#,
        )
        .unwrap();
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let mut client = Client::new(Some(dir.path().into()));
        let _ = ctx.run(Default::default(), |ctx| {
            assert!(matches!(
                client.show(ctx),
                Some(Field {
                    prompt: Prompt::Login,
                    ..
                })
            ))
        });
        for remember in [true, false] {
            let (tx, rx) = mpsc::channel();
            client.stage = Stage::Waiting(rx);
            assert!(client.accepted_login().is_none());
            tx.send(Ok(Account {
                api: ApiClient::new(),
                name: "demo".into(),
                password: "fixture".into(),
                chooser: Chooser::new(
                    fchat_storage::SettingsStore::new(dir.path()),
                    vec!["Test".into()],
                    None,
                    Media::default(),
                ),
                remember: Some(remember),
            }))
            .unwrap();
            let _ = ctx.run(Default::default(), |ctx| {
                client.show(ctx);
            });
            assert_eq!(client.accepted_login(), Some(("demo", "fixture", remember)));
            assert!(client.accepted_login().is_none());
        }
        let (tx, rx) = mpsc::channel();
        client.stage = Stage::Waiting(rx);
        tx.send(Err("Declined")).unwrap();
        let _ = ctx.run(Default::default(), |ctx| {
            client.show(ctx);
        });
        assert!(client.accepted_login().is_none());
    }

    #[test]
    fn client_reports_online_connection_and_opens_notified_conversation() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".sync-devices.json"),
            r#"{"id":"00000000-0000-4000-8000-000000000004","enabled":false,"peers":{}}"#,
        )
        .unwrap();
        let mut client = Client::new(Some(dir.path().into()));
        assert!(client.connection_info().is_none());
        let mut alice = Live::new(dir.path(), "acct".into(), String::new(), "Alice".into());
        alice.finish(Prompt::Private, "SBob");
        let mut nova = Live::new(dir.path(), "acct".into(), String::new(), "Nova".into());
        nova.finish(Prompt::Private, "SCarol");
        let account = Box::new(Account {
            api: ApiClient::new(),
            name: "acct".into(),
            password: String::new(),
            chooser: Chooser::new(
                fchat_storage::SettingsStore::new(dir.path()),
                vec!["Alice".into(), "Nova".into()],
                None,
                Media::default(),
            ),
            remember: None,
        });
        client.stage = Stage::Online {
            account,
            sessions: vec![alice, nova],
            active: 0,
            choosing: false,
        };
        client.sync.open();
        assert_eq!(
            client.connection_info(),
            Some(("Alice (+1)".into(), "Disconnected"))
        );
        // Opening a conversation belonging to another open character switches to that character.
        client.open_conversation("carol");
        assert!(!client.sync.is_open());
        assert_eq!(
            client.connection_info(),
            Some(("Nova (+1)".into(), "Disconnected"))
        );

        // Return from Carol's feed to Chats via the top-left Back arrow, then slide top bar to Alice.
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 780.0));
        let run = |client: &mut Client, events: Vec<egui::Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(rect),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    client.show(ctx);
                },
            )
        };
        run(&mut client, vec![]);
        let back_pos = egui::pos2(rect.left() + 36.0, 36.0);
        for pressed in [true, false] {
            run(
                &mut client,
                vec![
                    egui::Event::PointerMoved(back_pos),
                    egui::Event::PointerButton {
                        pos: back_pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        run(&mut client, vec![]);
        let start = egui::pos2(240.0, 36.0);
        let end = egui::pos2(140.0, 36.0);
        run(
            &mut client,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        run(
            &mut client,
            vec![
                egui::Event::PointerMoved(end),
                egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        assert_eq!(
            client.connection_info(),
            Some(("Alice (+1)".into(), "Disconnected"))
        );

        // Alice was on Bob's feed; tap Back to Chats, then tap the far-right Console button.
        run(&mut client, vec![]);
        for pos in [
            egui::pos2(rect.left() + 36.0, 36.0),
            egui::pos2(rect.right() - 36.0, 36.0),
        ] {
            for pressed in [true, false] {
                run(
                    &mut client,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            run(&mut client, vec![]);
        }
        let out = run(&mut client, vec![]);
        assert!(out.shapes.iter().any(|s| matches!(
            &s.shape,
            egui::Shape::Text(t) if t.galley.text() == "Console"
        )));
    }

    #[test]
    fn sync_opens_before_sign_in_and_returns_to_login_on_back() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".sync-devices.json"),
            r#"{"id":"00000000-0000-4000-8000-000000000003","enabled":false,"peers":{}}"#,
        )
        .unwrap();
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 780.0));
        let mut client = Client::new(Some(dir.path().into()));
        client.finish(Prompt::Login, "Y");
        assert!(client.sync.is_open());

        let mut field = None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                field = client.show(ctx);
            },
        );
        assert!(field.is_none());
        let back_pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Back" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("missing Back button on Sync screen");

        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(rect),
                    events: vec![
                        egui::Event::PointerMoved(back_pos),
                        egui::Event::PointerButton {
                            pos: back_pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    client.show(ctx);
                },
            );
        }
        assert!(!client.sync.is_open());
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                assert!(matches!(
                    client.show(ctx),
                    Some(Field {
                        prompt: Prompt::Login,
                        ..
                    })
                ));
            },
        );
    }
}
