//! DNS-SD discovery complements broadcasts on networks that filter them.
//! Service records are hints only. Pairing and authentication still use TCP.
use super::*;
use mdns_sd::{IfKind, Receiver, ServiceDaemon, ServiceEvent, ServiceInfo};

const SERVICE: &str = "_feather-sync._tcp.local.";

pub(super) struct Bonjour {
    daemon: ServiceDaemon,
    fullname: String,
    events: Receiver<ServiceEvent>,
    resolved: BTreeMap<String, (Beacon, Vec<Ipv4Addr>)>,
}

impl Bonjour {
    pub fn start(device: &Device, boot: Uuid) -> mdns_sd::Result<Self> {
        let id = device.id.to_string();
        let instance = format!("feather-{id}");
        let launch = boot.to_string();
        let props = [
            ("id", id.as_str()),
            ("name", device.name.as_str()),
            ("boot", launch.as_str()),
        ];
        let info = ServiceInfo::new(
            SERVICE,
            &instance,
            &format!("{instance}.local."),
            "",
            PORT,
            &props[..],
        )?
        .enable_addr_auto();
        let fullname = info.get_fullname().to_owned();
        let daemon = ServiceDaemon::new()?;
        let setup = (|| {
            daemon.disable_interface(IfKind::IPv6)?;
            daemon.register(info)?;
            daemon.browse(SERVICE)
        })();
        match setup {
            Ok(events) => Ok(Self {
                daemon,
                fullname,
                events,
                resolved: BTreeMap::new(),
            }),
            Err(e) => {
                let _ = daemon.shutdown();
                Err(e)
            }
        }
    }

    pub fn update(&mut self, state: &mut State, nets: &[Ifv4Addr]) {
        for event in self.events.try_iter().take(64) {
            match event {
                ServiceEvent::ServiceResolved(info)
                    if info.port == PORT && info.fullname != self.fullname =>
                {
                    let prop = |name| info.get_property_val_str(name).unwrap_or_default();
                    let (Ok(id), Ok(boot)) = (prop("id").parse(), prop("boot").parse()) else {
                        continue;
                    };
                    let device = Device {
                        id,
                        name: prop("name").into(),
                    };
                    if !device.valid()
                        || (self.resolved.len() >= 128
                            && !self.resolved.contains_key(&info.fullname))
                    {
                        continue;
                    }
                    let mut addresses: Vec<_> = info.get_addresses_v4().into_iter().collect();
                    addresses.sort();
                    self.resolved.insert(
                        info.fullname,
                        (
                            Beacon {
                                feather_sync_v1: device,
                                boot,
                            },
                            addresses,
                        ),
                    );
                }
                ServiceEvent::ServiceRemoved(_, name) => {
                    self.resolved.remove(&name);
                }
                _ => (),
            }
        }
        for (beacon, addresses) in self.resolved.values() {
            if let Some(ip) = addresses.iter().find(|ip| local(IpAddr::V4(**ip), nets)) {
                remember(state, SocketAddr::from((*ip, PORT)), beacon);
            }
        }
    }
}

impl Drop for Bonjour {
    fn drop(&mut self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Run on two hosts with the same FEATHER_DISCOVERY_TEST value. The
    // advertiser never opens a TCP listener or accesses any chat data.
    #[test]
    #[ignore = "requires two LAN hosts"]
    fn lan_discovery() {
        let token = std::env::var("FEATHER_DISCOVERY_TEST").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut state = State::load(dir.path().into(), LogStore::new(dir.path())).unwrap();
        let advertise = std::env::var_os("FEATHER_ADVERTISE_TEST").is_some();
        state.device.name = if advertise {
            token.clone()
        } else {
            "Test browser".into()
        };
        let mut browser = Bonjour::start(&state.device, Uuid::new_v4()).unwrap();
        let nets: Vec<_> = if_addrs::get_if_addrs()
            .unwrap()
            .into_iter()
            .filter_map(|i| match i.addr {
                IfAddr::V4(n)
                    if !n.is_loopback() && !n.netmask.is_unspecified() && n.broadcast.is_some() =>
                {
                    Some(n)
                }
                _ => None,
            })
            .collect();
        for _ in 0..150 {
            thread::sleep(Duration::from_millis(200));
            browser.update(&mut state, &nets);
            if !advertise && state.nearby.values().any(|p| p.device.name == token) {
                return;
            }
        }
        assert!(advertise, "LAN advertisement not found");
    }
}
