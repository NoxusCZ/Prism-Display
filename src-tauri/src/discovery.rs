use crate::{
    error::ResultOf,
    protocol::{ConnectionType, DeviceInfo},
};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
const SERVICE: &str = "_prismdisplay._udp.local.";
pub const PORT: u16 = 48972;
pub type Peers = Arc<Mutex<HashMap<String, DeviceInfo>>>;
fn routes() -> Vec<(Ipv4Addr, Ipv4Addr, bool)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| {
            if i.is_loopback() {
                return None;
            }
            let name = i.name.to_lowercase();
            let bridge = ["usb", "thunderbolt", "rndis", "bridge"]
                .iter()
                .any(|k| name.contains(k));
            match i.addr {
                if_addrs::IfAddr::V4(a) => Some((a.ip, a.netmask, bridge || a.ip.is_link_local())),
                _ => None,
            }
        })
        .collect()
}
pub fn addresses() -> Vec<Ipv4Addr> {
    let mut list: Vec<_> = routes()
        .into_iter()
        .map(|(ip, _, _)| ip)
        .filter(|ip| !ip.is_unspecified())
        .collect();
    // UDP connect chooses a local route without transmitting a packet.
    let preferred = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .ok()
        .and_then(|s| {
            s.connect((Ipv4Addr::new(192, 0, 2, 1), PORT)).ok()?;
            Some(s.local_addr().ok()?.ip())
        });
    list.sort_by_key(|ip| {
        (
            Some(std::net::IpAddr::V4(*ip)) != preferred,
            !ip.is_private(),
            ip.is_link_local(),
            *ip,
        )
    });
    list.dedup();
    list
}
pub fn local() -> DeviceInfo {
    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .or_else(|_| {
            std::process::Command::new("hostname")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        })
        .unwrap_or_else(|_| "PrismDisplay".into());
    let ip = addresses()
        .into_iter()
        .next()
        .unwrap_or(Ipv4Addr::LOCALHOST);
    let mut bytes = [0u8; 8];
    use ring::rand::SecureRandom;
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .expect("system entropy");
    DeviceInfo {
        id: format!("pd-{:016x}", u64::from_ne_bytes(bytes)),
        name,
        os: if cfg!(windows) { "Windows" } else { "macOS" }.into(),
        ip: ip.to_string(),
        port: PORT,
        connection_type: ConnectionType::Lan,
        latency_ms: None,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Beacon {
    id: String,
    name: String,
    os: String,
}
const PREFIX: &[u8] = b"PrismDisplay/1 ";
#[test]
fn lan_discovery_checks_source_and_deduplicates() {
    let s = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let peers = Peers::default();
    let mut me = local();
    me.port = 0;
    let mut lan = Lan::new(&s, &me, peers.clone());
    lan.networks = vec![(
        "192.168.10.5".parse().unwrap(),
        "255.255.255.0".parse().unwrap(),
        false,
    )];
    let src = "192.168.10.8:48972".parse().unwrap();
    lan.observe(src, &lan.packet.clone());
    let mut other = me.clone();
    other.id = "pd-0123456789abcdef".into();
    let packet = Lan::new(&s, &other, Peers::default()).packet;
    lan.observe("192.168.11.8:48972".parse().unwrap(), &packet);
    lan.observe(src, b"PrismDisplay/1 bad payload");
    assert!(peers.lock().unwrap().is_empty());
    lan.observe(src, &packet);
    lan.observe(src, &packet);
    let map = peers.lock().unwrap();
    assert_eq!(map.len(), 1);
    assert_eq!(map.values().next().unwrap().ip, "192.168.10.8");
}
pub struct Lan {
    pub listener: Option<TcpListener>,
    peers: Peers,
    seen: HashMap<String, Instant>,
    networks: Vec<(Ipv4Addr, Ipv4Addr, bool)>,
    next: Instant,
    packet: Vec<u8>,
    id: String,
}
impl Lan {
    pub fn new(socket: &UdpSocket, me: &DeviceInfo, peers: Peers) -> Self {
        let listener = TcpListener::bind((
            if cfg!(test) {
                Ipv4Addr::LOCALHOST
            } else {
                Ipv4Addr::UNSPECIFIED
            },
            me.port,
        ))
        .and_then(|s| {
            s.set_nonblocking(true)?;
            Ok(s)
        })
        .ok();
        let _ = socket.set_broadcast(true);
        let mut packet = PREFIX.to_vec();
        serde_json::to_writer(
            &mut packet,
            &Beacon {
                id: me.id.clone(),
                name: me.name.clone(),
                os: me.os.clone(),
            },
        )
        .unwrap();
        Self {
            listener,
            peers,
            seen: HashMap::new(),
            networks: routes(),
            next: Instant::now(),
            packet,
            id: me.id.clone(),
        }
    }
    pub fn nearby(&self, addr: SocketAddr) -> bool {
        let SocketAddr::V4(peer) = addr else {
            return false;
        };
        self.networks.iter().any(|(local, mask, _)| {
            mask.octets() != [0; 4]
                && local != peer.ip()
                && (u32::from(*local) ^ u32::from(*peer.ip())) & u32::from(*mask) == 0
        })
    }
    pub fn tick(&mut self, s: &UdpSocket) {
        if cfg!(test) || Instant::now() < self.next {
            return;
        }
        self.next = Instant::now() + Duration::from_secs(2);
        self.networks = routes();
        for &(ip, mask, _) in &self.networks {
            if (ip.is_private() || ip.is_link_local())
                && (8..=30).contains(&u32::from(mask).count_ones())
            {
                let broadcast = Ipv4Addr::from(u32::from(ip) | !u32::from(mask));
                let _ = s.send_to(&self.packet, (broadcast, PORT));
            }
        }
        let mut peers = self.peers.lock().unwrap();
        self.seen.retain(|key, t| {
            if t.elapsed() > Duration::from_secs(8) {
                peers.remove(key);
                false
            } else {
                true
            }
        });
    }
    pub fn observe(&mut self, addr: SocketAddr, data: &[u8]) {
        let Some(payload) = data.strip_prefix(PREFIX) else {
            return;
        };
        if addr.port() != PORT || !self.nearby(addr) || payload.len() > 600 {
            return;
        }
        let Ok(b) = serde_json::from_slice::<Beacon>(payload) else {
            return;
        };
        if b.id == self.id
            || !b.id.starts_with("pd-")
            || b.id.len() != 19
            || b.name.is_empty()
            || b.name.len() > 255
            || !matches!(b.os.as_str(), "macOS" | "Windows")
        {
            return;
        }
        let key = format!("lan:{}", b.id);
        if self.seen.len() >= 128 && !self.seen.contains_key(&key) {
            return;
        }
        self.seen.insert(key.clone(), Instant::now());
        self.peers.lock().unwrap().insert(
            key,
            DeviceInfo {
                id: b.id,
                name: b.name,
                os: b.os,
                ip: addr.ip().to_string(),
                port: PORT,
                connection_type: ConnectionType::Lan,
                latency_ms: None,
            },
        );
    }
}
pub fn browse(me: DeviceInfo, peers: Peers) -> ResultOf<ServiceDaemon> {
    let daemon = ServiceDaemon::new()?;
    let props = [
        ("id", me.id.as_str()),
        ("name", me.name.as_str()),
        ("os", me.os.as_str()),
    ];
    let info = ServiceInfo::new(
        SERVICE,
        &me.id,
        &format!("{}.local.", me.id),
        "",
        me.port,
        &props[..],
    )?
    .enable_addr_auto();
    daemon.register(info)?;
    let rx = daemon.browse(SERVICE)?;
    std::thread::spawn(move || {
        while let Ok(evt) = rx.recv() {
            match evt {
                ServiceEvent::ServiceResolved(info) => {
                    let prop =
                        |k: &str| info.get_property_val_str(k).unwrap_or_default().to_owned();
                    let id = prop("id");
                    if id == me.id || id.is_empty() {
                        continue;
                    }
                    let routes = routes();
                    let best = info
                        .get_addresses_v4()
                        .into_iter()
                        .filter_map(|ip| {
                            routes
                                .iter()
                                .filter(|(local, mask, _)| {
                                    u32::from(*local) & u32::from(*mask)
                                        == u32::from(*ip) & u32::from(*mask)
                                })
                                .map(|(_, _, bridge)| (!bridge, *ip))
                                .min()
                        })
                        .min();
                    if let Some((lan, ip)) = best {
                        peers.lock().unwrap().insert(
                            info.get_fullname().into(),
                            DeviceInfo {
                                id,
                                name: prop("name"),
                                os: prop("os"),
                                ip: ip.to_string(),
                                port: info.get_port(),
                                connection_type: if lan {
                                    ConnectionType::Lan
                                } else {
                                    ConnectionType::UsbBridge
                                },
                                latency_ms: None,
                            },
                        );
                    }
                }
                ServiceEvent::ServiceRemoved(_, name) => {
                    peers.lock().unwrap().remove(&name);
                }
                _ => {}
            }
        }
    });
    Ok(daemon)
}
