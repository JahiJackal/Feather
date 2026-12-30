mod bonjour;
use super::*;
use if_addrs::{IfAddr, Ifv4Addr};
use std::{
    net::{IpAddr, Ipv4Addr, TcpListener, UdpSocket},
    sync::Weak,
};

const PORT: u16 = 49381;
#[derive(Serialize, Deserialize)]
struct Beacon {
    feather_sync_v1: Device,
    boot: Uuid,
}

fn local(ip: IpAddr, nets: &[Ifv4Addr]) -> bool {
    let IpAddr::V4(ip) = ip else { return false };
    nets.iter()
        .any(|n| ip & n.netmask == n.ip & n.netmask && ip != n.ip)
}

pub(super) fn run(service: Weak<Mutex<State>>, ctx: egui::Context) {
    let boot = Uuid::new_v4();
    while let Some(shared) = service.upgrade() {
        if shared.lock().unwrap().config.enabled {
            drop(shared);
            if let Err(e) = listen(&service, &ctx, boot) {
                if let Some(s) = service.upgrade() {
                    s.lock().unwrap().error =
                        Some(format!("Cannot start LAN sync on port {PORT} · {e}"));
                    ctx.request_repaint();
                }
            }
        }
        thread::sleep(Duration::from_secs(2));
    }
}

fn listen(service: &Weak<Mutex<State>>, ctx: &egui::Context, boot: Uuid) -> io::Result<()> {
    let udp = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT))?;
    udp.set_broadcast(true)?;
    udp.set_nonblocking(true)?;
    let tcp = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT))?;
    tcp.set_nonblocking(true)?;
    let mut buffer = [0; 512];
    let mut nets = vec![];
    let mut next = Instant::now();
    let slots = Arc::new(());
    let mut bonjour = None;
    while let Some(shared) = service.upgrade() {
        {
            let mut state = shared.lock().unwrap();
            if !state.config.enabled {
                return Ok(());
            }
            if Instant::now() >= next {
                let device = state.device.clone();
                let packet = serde_json::to_vec(&Beacon {
                    feather_sync_v1: state.device.clone(),
                    boot,
                })?;
                drop(state);
                if bonjour.is_none() {
                    bonjour = bonjour::Bonjour::start(&device, boot).ok();
                }
                nets = if_addrs::get_if_addrs()?
                    .into_iter()
                    .filter_map(|i| match i.addr {
                        IfAddr::V4(n)
                            if !n.is_loopback()
                                && !n.netmask.is_unspecified()
                                && n.broadcast.is_some() =>
                        {
                            Some(n)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let mut sent = false;
                for net in &nets {
                    sent |= udp.send_to(&packet, (net.broadcast.unwrap(), PORT)).is_ok();
                }
                state = shared.lock().unwrap();
                state.error = (!sent).then(|| "No local network available for discovery".into());
                next = Instant::now() + Duration::from_secs(4);
                state
                    .nearby
                    .retain(|_, p| p.seen.elapsed() < Duration::from_secs(15));
                if let Some(browser) = &mut bonjour {
                    browser.update(&mut state, &nets);
                }
                let State {
                    nearby,
                    config,
                    status,
                    retry,
                    ..
                } = &mut *state;
                status.retain(|id, _| nearby.contains_key(id) || config.peers.contains_key(id));
                retry.retain(|id, _| nearby.contains_key(id) && config.peers.contains_key(id));
            }
            for _ in 0..32 {
                let Ok((n, addr)) = udp.recv_from(&mut buffer) else {
                    break;
                };
                observe(&mut state, addr, &nets, &buffer[..n]);
            }
            // Stagger attempts so the other end can dial if inbound TCP is blocked.
            if state.busy.is_none() {
                let candidate = next_device(&state);
                if let Some(id) = candidate {
                    drop(state);
                    connect(&shared, ctx, id, false);
                }
            }
        }
        if let Ok((s, addr)) = tcp.accept() {
            if local(addr.ip(), &nets) && Arc::strong_count(&slots) <= 4 {
                let guard = slots.clone();
                let ctx = ctx.clone();
                thread::spawn(move || {
                    let _guard = guard;
                    let _ = accept(&shared, &ctx, s);
                });
            }
        }
        thread::sleep(Duration::from_millis(150));
    }
    Ok(())
}

fn observe(state: &mut State, addr: SocketAddr, nets: &[Ifv4Addr], packet: &[u8]) {
    if !local(addr.ip(), nets) || addr.port() != PORT {
        return;
    }
    let Ok(beacon) = serde_json::from_slice::<Beacon>(packet) else {
        return;
    };
    remember(state, addr, &beacon);
}

fn remember(state: &mut State, addr: SocketAddr, beacon: &Beacon) {
    let device = beacon.feather_sync_v1.clone();
    let id = device.id;
    if id == state.device.id
        || !device.valid()
        || (state.nearby.len() >= 128 && !state.nearby.contains_key(&id))
    {
        return;
    }
    let old = state.nearby.insert(
        id,
        Seen {
            device,
            addr,
            seen: Instant::now(),
            boot: beacon.boot,
        },
    );
    if old.is_none_or(|p| p.boot != beacon.boot) {
        if id < state.device.id {
            state
                .retry
                .insert(id, Instant::now() + Duration::from_secs(10));
        } else {
            state.retry.remove(&id);
        }
    }
}

fn next_device(state: &State) -> Option<Uuid> {
    state.config.peers.keys().copied().find(|id| {
        state.nearby.contains_key(id) && state.retry.get(id).is_none_or(|t| *t <= Instant::now())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_paired_devices_auto_sync_and_restart_clears_delay() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = State::load(dir.path().into(), LogStore::new(dir.path())).unwrap();
        s.device.id = Uuid::nil();
        let nets = [Ifv4Addr {
            ip: Ipv4Addr::new(192, 168, 1, 1),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            prefixlen: 24,
            broadcast: Some(Ipv4Addr::new(192, 168, 1, 255)),
        }];
        let id = Uuid::new_v4();
        let packet = || {
            serde_json::to_vec(&Beacon {
                feather_sync_v1: Device {
                    id,
                    name: "Mac".into(),
                },
                boot: Uuid::new_v4(),
            })
            .unwrap()
        };
        let first = packet();
        let addr = SocketAddr::from(([192, 168, 1, 2], PORT));
        observe(
            &mut s,
            SocketAddr::from(([192, 168, 2, 2], PORT)),
            &nets,
            &first,
        );
        assert!(s.nearby.is_empty());
        observe(&mut s, addr, &nets, &first);
        assert!(s.nearby.contains_key(&id));
        assert_eq!(next_device(&s), None);
        s.trust(
            id,
            Some(Peer {
                name: "Mac".into(),
                key: [1; 32],
            }),
        )
        .unwrap();
        assert_eq!(next_device(&s), Some(id));
        s.retry.insert(id, Instant::now() + TIMEOUT);
        observe(&mut s, addr, &nets, &first);
        assert_eq!(next_device(&s), None);
        observe(&mut s, addr, &nets, &packet());
        assert_eq!(next_device(&s), Some(id));
        s.device.id = Uuid::max();
        observe(&mut s, addr, &nets, &packet());
        assert_eq!(next_device(&s), None);
        s.retry.insert(id, Instant::now());
        assert_eq!(next_device(&s), Some(id));
    }
}
