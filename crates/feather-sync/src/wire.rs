//! Each connection uses a new Noise session. SPAKE2 establishes the first
//! shared key without putting the code or a password verifier on the LAN.
use super::progress::Update;
use super::*;

mod checkpoint;
use checkpoint::Plan;
use std::path::Path;

use fchat_storage::sync_logs::{inventory, Conversation, MAX_BYTES};
use fchat_storage::sync_pins::{PinsSnapshot, MAX_PINS_BYTES};
use fchat_storage::SettingsStore;
use sha2::{Digest, Sha256};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::io::{Read, Write};

pub(super) struct Summary {
    pub sent: usize,
    pub received: usize,
    pub full: bool,
    pub checked: usize,
    pub pins_updated: bool,
    pub draft_conflicts: usize,
    pub campaigns_unsupported: bool,
}

#[derive(Serialize, Deserialize)]
struct Offer {
    item: Conversation,
    size: usize,
    index: usize,
    total: usize,
}

fn send(stream: &mut TcpStream, data: &[u8]) -> io::Result<()> {
    stream.write_all(
        &u16::try_from(data.len())
            .map_err(io::Error::other)?
            .to_be_bytes(),
    )?;
    stream.write_all(data)
}
fn recv(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut size = [0; 2];
    stream.read_exact(&mut size)?;
    let mut bytes = vec![0; u16::from_be_bytes(size) as usize];
    stream.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[derive(Serialize, Deserialize)]
pub(super) struct Hello {
    pub from: Device,
    pub to: Uuid,
    pub pair: bool,
}
impl Hello {
    pub fn send(&self, s: &mut TcpStream) -> io::Result<()> {
        send(s, &serde_json::to_vec(self)?)
    }
    pub fn read(s: &mut TcpStream) -> io::Result<Self> {
        Ok(serde_json::from_slice(&recv(s)?)?)
    }
    pub fn pairing_key(&self, s: &mut TcpStream, client: bool, code: &str) -> io::Result<Key> {
        let pass = Password::new(code.as_bytes());
        let a = Identity::new(self.from.id.as_bytes());
        let b = Identity::new(self.to.as_bytes());
        let start = if client {
            Spake2::<Ed25519Group>::start_a
        } else {
            Spake2::<Ed25519Group>::start_b
        };
        let (state, msg) = start(&pass, &a, &b);
        send(s, &msg)?;
        let key = state
            .finish(&recv(s)?)
            .map_err(|_| io::Error::other("Pairing failed"))?;
        key.try_into()
            .map_err(|_| io::Error::other("Invalid pairing key"))
    }
}

pub(super) struct Channel {
    stream: TcpStream,
    device: Uuid,
    noise: snow::TransportState,
    buffer: Vec<u8>,
}

impl Channel {
    pub fn open(mut stream: TcpStream, hello: &Hello, client: bool, key: &Key) -> io::Result<Self> {
        let context = serde_json::to_vec(hello)?;
        let builder = snow::Builder::new(
            "Noise_NNpsk0_25519_ChaChaPoly_SHA256"
                .parse()
                .map_err(io::Error::other)?,
        )
        .prologue(&context)
        .map_err(io::Error::other)?
        .psk(0, key)
        .map_err(io::Error::other)?;
        let mut state = if client {
            builder.build_initiator()
        } else {
            builder.build_responder()
        }
        .map_err(io::Error::other)?;
        let mut buffer = vec![0; 65535];
        for writing in [client, !client] {
            if writing {
                let n = state
                    .write_message(&[], &mut buffer)
                    .map_err(io::Error::other)?;
                send(&mut stream, &buffer[..n])?;
            } else {
                state
                    .read_message(&recv(&mut stream)?, &mut buffer)
                    .map_err(|_| io::Error::other("Check the code or pair again"))?;
            }
        }
        stream.set_read_timeout(Some(TIMEOUT))?;
        let mut channel = Self {
            stream,
            device: if client { hello.from.id } else { hello.to },
            noise: state.into_transport_mode().map_err(io::Error::other)?,
            buffer,
        };
        channel.write(b"feather-incremental-4")?;
        if channel.read()? != b"feather-incremental-4" {
            return Err(io::Error::other("Update Feather on both computers"));
        }
        Ok(channel)
    }

    fn write(&mut self, data: &[u8]) -> io::Result<()> {
        let n = self
            .noise
            .write_message(data, &mut self.buffer)
            .map_err(io::Error::other)?;
        send(&mut self.stream, &self.buffer[..n])
    }
    fn read(&mut self) -> io::Result<&[u8]> {
        let n = self
            .noise
            .read_message(&recv(&mut self.stream)?, &mut self.buffer)
            .map_err(io::Error::other)?;
        Ok(&self.buffer[..n])
    }
    fn put(&mut self, data: &impl Serialize) -> io::Result<()> {
        self.write(&serde_json::to_vec(data)?)
    }
    fn get<T: serde::de::DeserializeOwned>(&mut self) -> io::Result<T> {
        Ok(serde_json::from_slice(self.read()?)?)
    }
    fn put_blob(&mut self, data: &[u8]) -> io::Result<()> {
        self.put(&data.len())?;
        for chunk in data.chunks(60000) {
            self.write(chunk)?;
        }
        Ok(())
    }
    fn get_blob(&mut self, max_bytes: usize) -> io::Result<Vec<u8>> {
        let mut remaining: usize = self.get()?;
        if remaining > max_bytes {
            return Err(io::Error::other("Invalid transfer size"));
        }
        let mut data = Vec::with_capacity(remaining);
        while remaining > 0 {
            let chunk = self.read()?;
            if chunk.is_empty() || chunk.len() > remaining {
                return Err(io::Error::other("Interrupted transfer"));
            }
            data.extend_from_slice(chunk);
            remaining -= chunk.len();
        }
        Ok(data)
    }

    fn sync_pins(
        &mut self,
        client: bool,
        settings: &SettingsStore,
        plan: &mut Plan,
        publish: impl FnOnce(SyncUpdate),
    ) -> io::Result<(bool, usize, bool)> {
        let enabled = settings.try_load_general()?.save_drafts;
        self.put(&enabled)?;
        let peer_enabled: bool = self.get()?;
        let drafts = enabled && peer_enabled;
        let mut baseline = plan.pins_base.take().unwrap_or_default();
        if !drafts {
            baseline.skip_drafts();
        }
        let hash = baseline.hash()?;
        self.put(&hash)?;
        if self.get::<[u8; 32]>()? != hash {
            baseline = Default::default();
        }
        let local = PinsSnapshot::read_for_sync(settings, drafts)?;
        let mut outbound = local.clone();
        baseline.attribute_usage(&mut outbound, &self.device.to_string());
        let encoded = serde_json::to_vec(&outbound).map_err(io::Error::other)?;
        if encoded.len() > MAX_PINS_BYTES {
            return Err(io::Error::other("Synced pin data exceeds limit"));
        }
        let mut remote_bytes = Vec::new();
        for sending in [client, !client] {
            if sending {
                self.put_blob(&encoded)?;
            } else {
                remote_bytes = self.get_blob(MAX_PINS_BYTES)?;
            }
        }
        let remote: PinsSnapshot = serde_json::from_slice(&remote_bytes)?;
        if !drafts && remote.characters.values().any(|c| !c.drafts.is_empty()) {
            return Err(io::Error::other("Unexpected drafts in settings sync"));
        }
        let merged = baseline.merge(&outbound, &remote, client);
        if serde_json::to_vec(&merged.desired)?.len() > MAX_PINS_BYTES {
            return Err(io::Error::other("Merged settings exceed sync limit"));
        }
        let changed = merged.desired.apply(settings, &local)?;
        if changed {
            // Disk writes survive a peer disconnect or checkpoint failure.
            publish(SyncUpdate {
                before: local,
                after: merged.desired,
            });
        }
        plan.pins = Some(merged.baseline);
        Ok((changed, merged.conflicts, merged.campaigns_unsupported))
    }

    // Send only an appended suffix if the receiver's history is a prefix.
    // Divergent histories require a full comparison, including older gaps.
    fn push(
        &mut self,
        logs: &LogStore,
        report: &impl Fn(Update) -> io::Result<()>,
        skipped: &mut bool,
        plan: &mut Plan,
    ) -> io::Result<usize> {
        let mut added = 0usize;
        let items = std::mem::take(&mut plan.items);
        let total = items.len();
        for (i, mut item) in items.into_iter().enumerate() {
            let index = i + 1;
            report(Update::Conversation {
                index,
                total: Some(total),
            })?;
            let Ok((stamp, data)) = item.prepare(logs) else {
                *skipped = true;
                continue;
            };
            let id = item.id();
            plan.checked.insert(id.clone());
            plan.files.insert(id, stamp);
            self.put(&Some(Offer {
                item,
                size: data.len(),
                index,
                total,
            }))?;
            let Some((size, hash)) = self.get::<Option<(usize, Key)>>()? else {
                *skipped = true;
                continue;
            };
            let prefix = data.get(..size).is_some_and(|p| fingerprint(p) == hash);
            let bytes = if prefix { &data[size..] } else { &data };
            self.put(&(prefix, bytes.len()))?;
            if bytes.is_empty() {
                continue;
            }
            let mut done = 0;
            for chunk in bytes.chunks(60000) {
                report(Update::Bytes {
                    done,
                    total: bytes.len(),
                })?;
                self.write(chunk)?;
                done += chunk.len();
            }
            report(Update::Bytes {
                done,
                total: bytes.len(),
            })?;
            report(Update::Merge)?;
            if let Some(n) = self.get::<Option<usize>>()? {
                added = added.saturating_add(n)
            } else {
                *skipped = true
            }
        }
        self.put(&None::<Offer>)?;
        Ok(added)
    }

    fn pull(
        &mut self,
        logs: &LogStore,
        report: &impl Fn(Update) -> io::Result<()>,
        skipped: &mut bool,
        plan: &mut Plan,
    ) -> io::Result<usize> {
        let mut added = 0;
        while let Some(Offer {
            item,
            size,
            index,
            total,
        }) = self.get::<Option<Offer>>()?
        {
            report(Update::Conversation {
                index,
                total: Some(total),
            })?;
            plan.checked.insert(item.id());
            let Ok(mut data) = item.read(logs) else {
                *skipped = true;
                self.put(&None::<(usize, Key)>)?;
                continue;
            };
            // When we have the longer file, only compare the shared prefix.
            let common = data.len().min(size);
            self.put(&Some((common, fingerprint(&data[..common]))))?;
            let (prefix, mut remaining): (bool, usize) = self.get()?;
            if !prefix {
                data.clear()
            }
            if size > MAX_BYTES || remaining != size.saturating_sub(data.len()) {
                return Err(io::Error::other("Invalid transfer size"));
            }
            if remaining == 0 {
                continue;
            }
            let total = remaining;
            while remaining > 0 {
                report(Update::Bytes {
                    done: total - remaining,
                    total,
                })?;
                let chunk = self.read()?;
                if chunk.is_empty() || chunk.len() > remaining {
                    return Err(io::Error::other("Interrupted transfer"));
                }
                data.extend_from_slice(chunk);
                remaining -= chunk.len();
            }
            report(Update::Bytes { done: total, total })?;
            report(Update::Merge)?;
            let result = item.apply(logs, &data).ok();
            if result.is_some_and(|n| n > 0) {
                if let Some(stamp) = item.matching_stamp(logs, &data)? {
                    plan.files.insert(item.id(), stamp);
                }
            }
            *skipped |= result.is_none();
            added += result.unwrap_or_default();
            self.put(&result)?;
        }
        Ok(added)
    }

    pub fn exchange(
        &mut self,
        client: bool,
        logs: &LogStore,
        settings: &SettingsStore,
        path: &Path,
        force: bool,
        publish: impl FnOnce(SyncUpdate),
        report: impl Fn(Update) -> io::Result<()>,
    ) -> io::Result<Summary> {
        report(Update::Scan)?;
        let mut plan = Plan::prepare(self, client, logs, path, force)?;

        let full = plan.full;
        let mut skipped = false;
        let mut sent = 0;
        let mut received = 0;
        for second in [false, true] {
            let sending = client != second;
            report(Update::Pass {
                sending,
                second,
                full,
            })?;
            if sending {
                sent = self.push(logs, &report, &mut skipped, &mut plan)?;
            } else {
                received = self.pull(logs, &report, &mut skipped, &mut plan)?;
            }
        }
        self.put(&skipped)?;
        if self.get::<bool>()? || skipped {
            return Err(io::Error::other(
                "Partial sync. Check for damaged, busy or oversized logs (256 MiB limit).",
            ));
        }
        report(Update::Pins)?;
        let (pins_updated, draft_conflicts, campaigns_unsupported) =
            self.sync_pins(client, settings, &mut plan, publish)?;
        report(Update::Confirm)?;
        // Do not advance the baseline if the peer failed to apply its changes.
        self.put(&())?;
        self.get::<()>()?;
        let checked = plan.checked.len();
        plan.commit(path, logs)?;
        Ok(Summary {
            sent,
            received,
            full,
            checked,
            pins_updated,
            draft_conflicts,
            campaigns_unsupported,
        })
    }
}
fn fingerprint(data: &[u8]) -> Key {
    Sha256::digest(data).into()
}
