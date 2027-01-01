//! One account at a time. UI state is local, protocol and conversation state live in ChatSession.
use crate::{
    chat::{Chat, NAVY, PANEL},
    chooser::{Action, Chooser, MAX_CHARACTERS},
    live::Live,
    media::Media,
    rich::{bold, SKY, TEXT},
};
use egui::{Context, RichText, Ui};
use fchat_protocol::{ApiClient, ApiError};
use std::{path::PathBuf, sync::mpsc, time::Duration};
use tokio::runtime::{Builder, Runtime};

mod input;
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
    shared: crate::live::SharedSessions,
}

impl Account {
    fn start(
        &mut self,
        root: &std::path::Path,
        character: String,
        rt: &Runtime,
        ctx: &Context,
        bg: &crate::live::Background,
    ) -> Live {
        let mut live =
            self.shared
                .create(root, self.name.clone(), self.password.clone(), character);
        live.media = Media::new(rt.handle().clone(), self.api.clone());
        live.connect(rt, self.api.clone(), ctx.clone(), bg.clone());
        live
    }
}

// A slot belongs to the session until removal, including during reconnects.
fn select_or_start(
    sessions: &mut Vec<Live>,
    character: String,
    start: impl FnOnce(String) -> Option<Live>,
) -> Option<usize> {
    if let Some(index) = sessions
        .iter()
        .position(|live| live.own_character().eq_ignore_ascii_case(&character))
    {
        return Some(index);
    }
    if sessions.len() >= MAX_CHARACTERS {
        return None;
    }
    sessions.push(start(character)?);
    Some(sessions.len() - 1)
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
        let label = crate::live::service_name(&name, sessions.len());
        Some((label, status))
    }

    pub fn open_conversation(&mut self, target: &str) {
        let Some((owner, key)) = target.split_once('\n') else {
            return;
        };
        let Stage::Online {
            sessions,
            active,
            choosing,
            ..
        } = &mut self.stage
        else {
            return;
        };
        // An old notification must never fall back to a different character's PM.
        if let Some(idx) = sessions
            .iter()
            .position(|live| live.own_character() == owner)
        {
            if sessions[idx].open_conversation(key) {
                *active = idx;
                *choosing = false;
                self.sync.close();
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
                        shared: Default::default(),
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

    // Called once after a successful ticket response, never on submission.
    pub fn accepted_login(&mut self) -> Option<(&str, &str, bool)> {
        let Stage::Choose(account) = &mut self.stage else {
            return None;
        };
        let remember = account.remember.take()?;
        Some((&account.name, &account.password, remember))
    }

    pub fn show(&mut self, ctx: &Context) -> Option<Field> {
        let field = self.draw(ctx);
        if let Stage::Online {
            sessions,
            active,
            choosing,
            ..
        } = &self.stage
        {
            for (index, live) in sessions.iter().enumerate() {
                let front = index == *active;
                live.set_foreground(
                    front.then_some(sessions.len()),
                    front && !*choosing && !self.sync.is_open(),
                );
            }
        }
        field
    }

    fn draw(&mut self, ctx: &Context) -> Option<Field> {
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
                    let connected: Vec<_> = sessions.iter().map(Live::own_presence).collect();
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
                        if let Some(index) = select_or_start(sessions, character, |name| {
                            Some(account.start(
                                self.root.as_ref()?,
                                name,
                                self.runtime.as_ref()?,
                                ctx,
                                &self.bg,
                            ))
                        }) {
                            *active = index;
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
                            *active =
                                (*active as isize + delta).rem_euclid(total as isize) as usize;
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
            if let Stage::Choose(mut account) = std::mem::replace(&mut self.stage, Stage::Offline) {
                if let (Some(root), Some(rt)) = (&self.root, &self.runtime) {
                    let live = account.start(root, character, rt, ctx, &self.bg);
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
mod tests;
