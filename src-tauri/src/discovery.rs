use crate::{
    error::ResultOf,
    protocol::{ConnectionType, DeviceInfo},
};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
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
pub fn local() -> DeviceInfo {
    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .or_else(|_| {
            std::process::Command::new("hostname")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        })
        .unwrap_or_else(|_| "PrismDisplay".into());
    let ip = routes()
        .into_iter()
        .min_by_key(|(ip, _, _)| (!ip.is_private(), ip.is_link_local()))
        .map(|i| i.0)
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
