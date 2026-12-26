//! IPv6 for peers, compatible with aMule 3.x, eMuleAI and emule-qt.
//!
//! - A second TCP listener on `[::]:tcp_port` takes peers over IPv6.
//! - Our address goes to peers (hello tag `0xAE`) and servers (login tag, `OP_IPV6_UPDATE`)
//!   only once it is known to be reachable: a server's dial-back probe reached it, or a peer
//!   from outside our /48 connected to it. A peer that knows it dials nothing else, so an
//!   address a firewall drops would cost connections.
//! - Sources come as IPv6-only records: server lists (the `0xFFFFFFFF` sentinel) and Kad
//!   (`ip6` tag). They are dialed over IPv6.
//!
//! Kad, UDP reasks, the server connection and NAT traversal stay on IPv4, as in aMule.

use std::net::{IpAddr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use openmule_proto::msg;
use serde::{Deserialize, Serialize};

/// When to tell peers and servers our IPv6 address.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Advertise {
    /// Once a server's probe or an incoming connection proved it reachable.
    #[default]
    Verified,
    /// Always: the TCP port is known to be open for IPv6.
    Always,
    Never,
}

/// The server's dial-back verdict on our address (`ST_IPV6_STATUS`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    #[default]
    None,
    Running,
    Reached,
    Failed,
}

impl Verdict {
    pub fn from_status(bits: u8) -> Self {
        match bits & 0x07 {
            0x07 => Self::Reached,
            0x05 => Self::Failed,
            0x01 => Self::Running,
            // 0x03: published on trust, which proves nothing.
            _ => Self::None,
        }
    }
}

/// An inbound connection proves the address for this long.
const PROOF: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug, Default)]
pub struct V6 {
    /// The IPv6 listener is up.
    pub listener: bool,
    /// Our global address, as the system picks it for outgoing traffic.
    pub local: Option<Ipv6Addr>,
    /// Nobody gets the address: the TCP port we tell others is not open on it.
    pub withheld: bool,
    /// The connected server probes the address we send it.
    pub server_probes: bool,
    pub verdict: Verdict,
    /// Last time a peer from outside our /48 connected to `local`.
    pub inbound_proof: Option<Instant>,
    /// The connected server relays IPv6 callbacks (its last SERVERIDENT said so).
    pub server_callback: bool,
    /// LowID sources that did not opt in to IPv6 callbacks, this server session.
    pub callback_refused: std::collections::HashSet<u32>,
}

impl V6 {
    /// We may ask the server for an IPv6 callback: it offers them and dialled us back.
    pub fn can_request_callback(&self) -> bool {
        self.server_callback && self.verdict == Verdict::Reached && self.can_tell().is_some()
    }

    fn can_tell(&self) -> Option<Ipv6Addr> {
        self.local.filter(|_| self.listener && !self.withheld)
    }

    fn reachable(&self, mode: Advertise) -> bool {
        match mode {
            Advertise::Never => false,
            Advertise::Always => true,
            Advertise::Verified => {
                self.verdict != Verdict::Failed
                    && (self.verdict == Verdict::Reached
                        || self.inbound_proof.is_some_and(|t| t.elapsed() < PROOF))
            }
        }
    }

    /// The address to give peers, if any.
    pub fn advertised(&self, mode: Advertise) -> Option<Ipv6Addr> {
        self.can_tell().filter(|_| self.reachable(mode))
    }

    /// The address to give the server: a probing server gets it before it is proved,
    /// so it can test it.
    pub fn for_server(&self, mode: Advertise) -> Option<Ipv6Addr> {
        if self.server_probes && mode != Advertise::Never {
            self.can_tell()
        } else {
            self.advertised(mode)
        }
    }

    /// Why we do or do not advertise, for display.
    pub fn state(&self, mode: Advertise) -> &'static str {
        if !self.listener {
            "off"
        } else if self.local.is_none() {
            "no_address"
        } else if mode == Advertise::Never {
            "never"
        } else if mode == Advertise::Always {
            "always"
        } else if self.verdict == Verdict::Failed {
            "unreachable"
        } else if self.verdict == Verdict::Reached {
            "verified_by_server"
        } else if self.reachable(mode) {
            "verified_by_peer"
        } else if self.server_probes {
            "waiting"
        } else {
            "unverified"
        }
    }

    /// A peer connected to `to` (one of our addresses) from `from`.
    pub fn inbound(&mut self, from: &Ipv6Addr, to: &Ipv6Addr) {
        if Some(*to) == self.local && !same_48(from, to) {
            self.inbound_proof = Some(Instant::now());
        }
    }
}

fn same_48(a: &Ipv6Addr, b: &Ipv6Addr) -> bool {
    a.segments()[..3] == b.segments()[..3]
}

/// The global IPv6 the system would send from. No packet leaves: connecting a UDP socket
/// only picks the route.
pub fn local_address() -> Option<Ipv6Addr> {
    // shortcut: this may be a temporary (privacy) address, which rotates daily; it is
    // checked again every minute and the server is told when it changes.
    let s = UdpSocket::bind("[::]:0").ok()?;
    s.connect("[2001:4860:4860::8888]:53").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V6(ip) if msg::is_global_v6(&ip) => Some(ip),
        _ => None,
    }
}

/// The source key ID of a peer known only by its IPv6: 255.x.x.x, which no real IPv4 source
/// has, so the two kinds never collide.
pub fn pseudo_id(ip: &Ipv6Addr) -> u32 {
    let h = ip.octets().iter().fold(0x811C_9DC5u32, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    0xFF00_0000 | (h & 0x00FF_FFFF)
}

/// The source key ID of a connected peer.
pub fn peer_id(addr: &SocketAddr) -> u32 {
    match addr.ip() {
        IpAddr::V4(ip) => msg::ip_to_id(ip),
        IpAddr::V6(ip) => pseudo_id(&ip),
    }
}

/// Decodes a Kad `ip6` tag: exactly 32 hex digits.
pub fn from_hex(s: &str) -> Option<Ipv6Addr> {
    if s.len() != 32 {
        return None;
    }
    let n = u128::from_str_radix(s, 16).ok()?;
    Some(Ipv6Addr::from(n)).filter(msg::is_global_v6)
}

/// Encodes a Kad `ip6` tag: 32 uppercase hex digits.
pub fn to_hex(ip: &Ipv6Addr) -> String {
    format!("{:032X}", u128::from(*ip))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> Ipv6Addr {
        s.parse().unwrap()
    }

    #[test]
    fn advertises_only_what_is_proved() {
        let mut v = V6 {
            listener: true,
            local: Some(ip("2a01:4f8:1:2::5")),
            ..Default::default()
        };
        assert_eq!(v.advertised(Advertise::Verified), None);
        assert_eq!(v.state(Advertise::Verified), "unverified");
        assert_eq!(v.advertised(Advertise::Always), v.local);
        // A probing server gets the address to test it, peers do not yet.
        v.server_probes = true;
        assert_eq!(v.for_server(Advertise::Verified), v.local);
        assert_eq!(v.advertised(Advertise::Verified), None);
        v.verdict = Verdict::from_status(0x07);
        assert_eq!(v.advertised(Advertise::Verified), v.local);
        assert_eq!(v.state(Advertise::Verified), "verified_by_server");
        // A failed probe outranks a peer's proof.
        v.verdict = Verdict::from_status(0x05);
        v.inbound(&ip("2600::1"), &ip("2a01:4f8:1:2::5"));
        assert_eq!(v.advertised(Advertise::Verified), None);
        v.verdict = Verdict::None;
        assert_eq!(v.advertised(Advertise::Verified), v.local);
        assert_eq!(v.advertised(Advertise::Never), None);
        assert_eq!(v.for_server(Advertise::Never), None);
    }

    #[test]
    fn neighbours_prove_nothing() {
        let mut v = V6 {
            listener: true,
            local: Some(ip("2a01:4f8:1:2::5")),
            ..Default::default()
        };
        v.inbound(&ip("2a01:4f8:1:9::1"), &ip("2a01:4f8:1:2::5"));
        assert_eq!(v.inbound_proof, None);
        // Nor does a connection to another of our addresses.
        v.inbound(&ip("2600::1"), &ip("2a01:4f8:1:2::6"));
        assert_eq!(v.inbound_proof, None);
    }

    #[test]
    fn ids_and_hex() {
        let a = ip("2a01:4f8::1");
        assert!(pseudo_id(&a) >= 0xFF00_0000 && !msg::is_low_id(pseudo_id(&a)));
        assert_ne!(pseudo_id(&a), pseudo_id(&ip("2a01:4f8::2")));
        assert_eq!(to_hex(&a), "2A0104F8000000000000000000000001");
        assert_eq!(from_hex(&to_hex(&a)), Some(a));
        assert_eq!(from_hex("2a0104f8000000000000000000000001"), Some(a));
        assert_eq!(from_hex("2A0104F8"), None);
        assert_eq!(from_hex(&to_hex(&ip("fe80::1"))), None);
    }
}
