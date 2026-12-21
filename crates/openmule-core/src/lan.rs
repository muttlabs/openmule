//! Finds other openmule instances on the local network with mDNS (`_openmule._tcp.local.`)
//! and uses them as sources: they get asked for every download, and transfers with them
//! skip the bandwidth limits and the upload queue, since they never touch the internet link.
//!
//! What is announced: the user hash (already public on eD2K) and the TCP port, never the
//! shared files. Off by default (`lan_discovery`).

use std::net::Ipv4Addr;
use std::time::Instant;

use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent, ServiceInfo};
use openmule_proto::Md4Hash;

use crate::Engine;

const SERVICE: &str = "_openmule._tcp.local.";

#[derive(Debug, Clone)]
pub struct LanPeer {
    pub ip: Ipv4Addr,
    pub port: u16,
    pub nick: String,
    pub seen: Instant,
}

/// Announces this instance and keeps `State::lan_peers` up to date, on its own thread.
pub(crate) fn start(e: Engine) -> Result<(), mdns_sd::Error> {
    let daemon = ServiceDaemon::new()?;
    // shortcut: IPv4 only until openmule speaks IPv6 to peers.
    daemon.disable_interface(IfKind::IPv6)?;
    let me = e.user_hash;
    let nick = e.cfg().nick.clone();
    let host = format!("openmule-{}.local.", &me.to_string()[..8]);
    let txt = [("hash", me.to_string()), ("nick", nick)];
    let info = ServiceInfo::new(SERVICE, &me.to_string(), &host, "", e.tcp_port, &txt[..])?
        .enable_addr_auto();
    daemon.register(info)?;
    let events = daemon.browse(SERVICE)?;
    std::thread::Builder::new()
        .name("lan-discovery".into())
        .spawn(move || {
            let _daemon = daemon;
            while let Ok(ev) = events.recv() {
                match ev {
                    ServiceEvent::ServiceResolved(s) => {
                        let Some(hash) =
                            s.get_property_val_str("hash").and_then(|h| h.parse().ok())
                        else {
                            continue;
                        };
                        let Some(ip) = pick(s.get_addresses_v4(), &local_nets()) else {
                            continue;
                        };
                        let nick = s.get_property_val_str("nick").unwrap_or("").to_owned();
                        found(&e, hash, ip, s.port, nick);
                    }
                    ServiceEvent::ServiceRemoved(_, name) => {
                        if let Some(Ok(hash)) = name.split('.').next().map(str::parse::<Md4Hash>)
                            && e.state().lan_peers.remove(&hash).is_some()
                        {
                            tracing::info!("LAN peer {hash} left");
                        }
                    }
                    _ => {}
                }
            }
        })
        .map_err(|err| mdns_sd::Error::Msg(err.to_string()))?;
    Ok(())
}

fn found(e: &Engine, hash: Md4Hash, ip: Ipv4Addr, port: u16, nick: String) {
    if hash == e.user_hash || port == 0 {
        return;
    }
    let peer = LanPeer {
        ip,
        port,
        nick,
        seen: Instant::now(),
    };
    if e.state().lan_peers.insert(hash, peer).is_none() {
        e.log(
            "info",
            format!("Found openmule on the local network at {ip}"),
        );
    }
}

/// Our IPv4 networks as (address, netmask).
fn local_nets() -> Vec<(u32, u32)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() => {
                Some((u32::from(a.ip), u32::from(a.netmask)))
            }
            _ => None,
        })
        .collect()
}

/// The private address to reach the peer on. An mDNS answer may list several (virtual
/// bridges, VPNs): prefer one on a network we are on, link-local last.
fn pick(addrs: impl IntoIterator<Item = Ipv4Addr>, nets: &[(u32, u32)]) -> Option<Ipv4Addr> {
    let ours = |ip: &Ipv4Addr| nets.iter().any(|&(n, m)| u32::from(*ip) & m == n & m);
    addrs
        .into_iter()
        .filter(|ip| ip.is_private() || ip.is_link_local())
        .min_by_key(|ip| (!ours(ip), ip.is_link_local(), *ip))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_a_private_address() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        assert_eq!(pick([ip("8.8.8.8"), ip("127.0.0.1")], &[]), None);
        assert_eq!(
            pick([ip("169.254.3.4"), ip("192.168.1.20"), ip("1.2.3.4")], &[]),
            Some(ip("192.168.1.20"))
        );
        assert_eq!(pick([ip("169.254.3.4")], &[]), Some(ip("169.254.3.4")));
        // A virtual bridge sorts first by address, but our network wins.
        let home = [(
            u32::from(ip("192.168.1.39")),
            u32::from(ip("255.255.255.0")),
        )];
        assert_eq!(
            pick([ip("192.168.1.20"), ip("172.17.0.1")], &home),
            Some(ip("192.168.1.20"))
        );
    }
}
