mod discovery;
mod progress;
#[cfg(test)]
mod tests;
mod ui;
mod wire;

use fchat_storage::sync_pins::SyncUpdate;
use fchat_storage::{LogStore, SettingsStore};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io,
    net::{SocketAddr, TcpStream},
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
pub(crate) use ui::tab;
use uuid::Uuid;
use wire::{Channel, Hello, Summary};

type Key = [u8; 32];
type Shared = Arc<Mutex<State>>;
const TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Serialize, Deserialize)]
struct Device {
    id: Uuid,
    name: String,
}
impl Device {
    fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.len() <= 128
            && !self.name.chars().any(char::is_control)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Peer {
    name: String,
    key: Key,
}
#[derive(Serialize, Deserialize)]
struct Config {
    id: Uuid,
    enabled: bool,
    peers: BTreeMap<Uuid, Peer>,
}

struct Seen {
    device: Device,
    addr: SocketAddr,
    seen: Instant,
    boot: Uuid,
}

struct Prompt {
    input: String,
    peer: Device,
    code: String,
    reply: mpsc::Sender<Option<String>>,
    started: Instant,
}

struct State {
    file: PathBuf,
    config: Config,
    device: Device,
    logs: LogStore,
    settings: SettingsStore,
    nearby: BTreeMap<Uuid, Seen>,
    prompt: Option<Prompt>,
    status: BTreeMap<Uuid, String>,
    busy: Option<Uuid>,
    progress: progress::Progress,
    retry: BTreeMap<Uuid, Instant>,
    changed: bool,
    pending_pins: Vec<SyncUpdate>,
    error: Option<String>,
    last_prompt: Option<Instant>,
}

impl State {
    fn load(root: PathBuf, logs: LogStore) -> io::Result<Self> {
        let settings = SettingsStore::new(&root);
        let file = root.join(".sync-devices.json");
        let config: Config = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Config {
                id: Uuid::new_v4(),
                enabled: true,
                peers: BTreeMap::new(),
            },
            Err(e) => return Err(e),
        };
        let device = Device {
            id: config.id,
            name: gethostname::gethostname().to_string_lossy().into_owned(),
        };
        let state = Self {
            file,
            config,
            device,
            logs,
            settings,
            nearby: BTreeMap::new(),
            prompt: None,
            status: BTreeMap::new(),
            busy: None,
            progress: Default::default(),
            retry: BTreeMap::new(),
            changed: false,
            pending_pins: Vec::new(),
            error: None,
            last_prompt: None,
        };
        if !state.file.exists() {
            state.save()?
        }
        Ok(state)
    }

    fn save(&self) -> io::Result<()> {
        let dir = self.file.parent().unwrap();
        std::fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut temp, &self.config)?;
        temp.as_file().sync_all()?;
        temp.persist(&self.file).map_err(|e| e.error)?;
        Ok(())
    }

    fn checkpoint(&self, id: Uuid) -> PathBuf {
        self.file.with_file_name(format!(".sync-{id}.json"))
    }

    fn trust(&mut self, id: Uuid, peer: Option<Peer>) -> io::Result<()> {
        let old = self.config.peers.remove(&id);
        if let Some(peer) = peer {
            self.config.peers.insert(id, peer);
        }
        if let Err(e) = self.save() {
            self.config.peers.remove(&id);
            if let Some(peer) = old {
                self.config.peers.insert(id, peer);
            }
            return Err(e);
        }
        if let Err(e) = std::fs::remove_file(self.checkpoint(id)) {
            if e.kind() != io::ErrorKind::NotFound {
                self.error = Some(format!("Could not remove sync history: {e}"));
            }
        }
        self.status.remove(&id);
        self.retry.remove(&id);
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct SyncFrame {
    pub logs_changed: bool,
    pub pins_updated: Vec<SyncUpdate>,
    pub activity: Option<String>,
}

pub(crate) struct Sync(Option<Shared>);
impl Sync {
    pub fn start(ctx: &egui::Context, root: PathBuf, logs: LogStore) -> Self {
        match State::load(root, logs) {
            Ok(state) => {
                let shared = Arc::new(Mutex::new(state));
                let weak = Arc::downgrade(&shared);
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("sync-service"), weak.clone()));
                let ctx = ctx.clone();
                thread::spawn(move || discovery::run(weak, ctx));
                Self(Some(shared))
            }
            Err(e) => {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("sync-error"), e.to_string()));
                Self(None)
            }
        }
    }

    pub fn frame(
        &self,
        ctx: &egui::Context,
        palette: &crate::theme::ThemePalette,
        logs: &LogStore,
    ) -> SyncFrame {
        let Some(shared) = &self.0 else {
            return SyncFrame::default();
        };
        let mut state = shared.lock().unwrap();
        if logs.root_dir() != state.logs.root_dir() {
            state.logs = logs.clone();
            state.retry.clear();
        }
        if let Some(prompt) = &mut state.prompt {
            ui::prompt(ctx, palette, prompt);
        }
        SyncFrame {
            logs_changed: std::mem::take(&mut state.changed),
            pins_updated: std::mem::take(&mut state.pending_pins),
            activity: state.busy.and_then(|_| state.progress.activity()),
        }
    }
}

fn configure(s: &TcpStream) -> io::Result<()> {
    // Winsock inherits the listener's nonblocking mode on accept. Session
    // workers use read_exact/write_all and need blocking I/O with deadlines.
    s.set_nonblocking(false)?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(TIMEOUT))?;
    s.set_write_timeout(Some(Duration::from_secs(30)))
}

fn connect(shared: &Shared, ctx: &egui::Context, id: Uuid, full: bool) {
    let mut state = shared.lock().unwrap();
    let Some(peer) = state.nearby.get(&id) else {
        return;
    };
    let addr = peer.addr;
    let device = peer.device.clone();
    let hello = Hello {
        from: state.device.clone(),
        to: id,
        pair: !state.config.peers.contains_key(&id),
    };
    if state.busy.is_some() || !state.config.enabled {
        return;
    }
    state.busy = Some(id);
    state.progress = Default::default();
    let shared = shared.clone();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let result = (|| {
            let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| {
                io::Error::new(
                    e.kind(),
                    format!("Could not reach {addr} ({e}). Try Sync from the other computer."),
                )
            })?;
            configure(&s)?;
            hello.send(&mut s)?;
            session(&shared, &ctx, s, hello, device, true, full)
        })();
        finish(&shared, &ctx, id, result);
    });
}

fn accept(shared: &Shared, ctx: &egui::Context, mut s: TcpStream) -> io::Result<()> {
    configure(&s)?;
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    let hello = Hello::read(&mut s)?;
    s.set_read_timeout(Some(TIMEOUT))?;
    let device = hello.from.clone();
    let id = device.id;
    {
        let mut state = shared.lock().unwrap();
        if hello.to != state.device.id
            || id == hello.to
            || !device.valid()
            || !state.config.enabled
            || state.busy.is_some()
            || hello.pair == state.config.peers.contains_key(&id)
        {
            return Ok(());
        }
        if hello.pair {
            if state
                .last_prompt
                .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
            {
                return Ok(());
            }
            state.last_prompt = Some(Instant::now());
        }
        state.busy = Some(id);
        state.progress = Default::default();
    }
    let result = session(shared, ctx, s, hello, device, false, false);
    finish(shared, ctx, id, result);
    Ok(())
}

fn session(
    shared: &Shared,
    ctx: &egui::Context,
    mut stream: TcpStream,
    hello: Hello,
    device: Device,
    client: bool,
    full: bool,
) -> io::Result<Summary> {
    let id = device.id;
    let key = if hello.pair {
        use io::{Read, Write};
        use rand::Rng;
        if client {
            let mut ready = [0];
            stream.read_exact(&mut ready)?;
            if ready != [1] {
                return Err(io::Error::other("Pairing unavailable"));
            }
        } else {
            stream.write_all(&[1])?;
        }
        let (tx, rx) = mpsc::channel();
        let code = if client {
            String::new()
        } else {
            format!("{:06}", rand::rngs::OsRng.gen_range(0..1_000_000))
        };
        shared.lock().unwrap().prompt = Some(Prompt {
            input: String::new(),
            peer: device.clone(),
            code: code.clone(),
            reply: tx,
            started: Instant::now(),
        });
        ctx.request_repaint();
        let input = wait_for_code(&stream, rx, client)?
            .ok_or_else(|| io::Error::other("Pairing cancelled or expired"))?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        shared.lock().unwrap().prompt = None;
        hello.pairing_key(&mut stream, client, if client { &input } else { &code })?
    } else {
        shared
            .lock()
            .unwrap()
            .config
            .peers
            .get(&id)
            .ok_or_else(|| io::Error::other("Unknown device"))?
            .key
    };
    let mut channel = Channel::open(stream, &hello, client, &key)?;
    let (logs, settings, path) = {
        let mut state = shared.lock().unwrap();
        if !state.config.enabled {
            return Err(io::Error::other("Sync disabled"));
        }
        if hello.pair {
            state.trust(
                id,
                Some(Peer {
                    name: device.name,
                    key,
                }),
            )?
        }
        (
            state.logs.clone(),
            state.settings.clone(),
            state.checkpoint(id),
        )
    };
    ctx.request_repaint();
    channel.exchange(
        client,
        &logs,
        &settings,
        &path,
        full || hello.pair,
        |update| {
            shared.lock().unwrap().pending_pins.push(update);
            ctx.request_repaint();
        },
        |event| {
            let mut state = shared.lock().unwrap();
            if !state.config.enabled
                || state.logs.root_dir() != logs.root_dir()
                || !state.config.peers.get(&id).is_some_and(|p| p.key == key)
            {
                return Err(io::Error::other("Sync stopped"));
            }
            state.progress.apply(event);
            drop(state);
            if matches!(
                event,
                progress::Update::Scan | progress::Update::Pass { .. }
            ) {
                ctx.request_repaint();
            }
            Ok(())
        },
    )
}

fn finish(shared: &Shared, ctx: &egui::Context, id: Uuid, result: io::Result<Summary>) {
    let mut state = shared.lock().unwrap();
    state.busy = None;
    state.prompt = None;
    state.changed |= result.as_ref().map_or(true, |r| r.received > 0);
    let delay = if result.is_ok() {
        if state.device.id < id {
            300
        } else {
            310
        }
    } else {
        30
    };
    state
        .retry
        .insert(id, Instant::now() + Duration::from_secs(delay));
    let message = match result {
        Ok(Summary {
            sent,
            received,
            full,
            checked,
            pins_updated,
            draft_conflicts,
        }) => {
            let mode = if full { "Full check" } else { "Incremental" };
            let pins_note = if pins_updated { " · data updated" } else { "" };
            let conflict_note = if draft_conflicts == 0 {
                String::new()
            } else {
                let noun = if draft_conflicts == 1 { "draft" } else { "drafts" };
                format!(" · {draft_conflicts} conflicting {noun} kept separately. Clear one copy to use the other.")
            };
            format!(
                "Synced {} · {mode} · {checked} checked · {sent} sent, {received} received{pins_note}{conflict_note}",
                chrono::Local::now().format("%H:%M")
            )
        }
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
            "Sync interrupted · The other computer closed the connection. Check its sync status and retry.".into()
        }
        Err(e) => format!("Sync failed · {e}"),
    };
    state.status.insert(id, message);
    drop(state);
    ctx.request_repaint();
}

fn wait_for_code(
    s: &TcpStream,
    rx: mpsc::Receiver<Option<String>>,
    client: bool,
) -> io::Result<Option<String>> {
    let start = Instant::now();
    s.set_read_timeout(Some(Duration::from_millis(200)))?;
    while start.elapsed() < TIMEOUT {
        if let Ok(reply) = rx.try_recv() {
            return Ok(reply);
        }
        match s.peek(&mut [0]) {
            Ok(0) => return Ok(None),
            Ok(_) if !client => return Ok(Some(String::new())),
            Ok(_) => return Err(io::Error::other("Unexpected pairing data")),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                ()
            }
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
