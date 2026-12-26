//! eD2K client UDP: queue reasks (`OP_REASKFILEPING`) so queued downloads need no
//! open TCP connection, in both roles. The datagrams share the Kad UDP socket.

use std::net::{IpAddr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use openmule_proto::Md4Hash;
use openmule_proto::crypt;
use openmule_proto::io::{Reader, Writer};
use openmule_proto::msg;
use openmule_proto::opcodes::{emule_udp as op, proto};
use openmule_proto::packet::Packet;

use crate::download::{SourceState, Status};
use crate::{Engine, util};

/// eMule asks a queued source again every 29 minutes.
pub const REASK: Duration = Duration::from_secs(29 * 60);
/// How long a reask may go unanswered before we fall back to TCP.
pub const ANSWER_TIME: Duration = Duration::from_secs(30);

/// `OP_REASKFILEPING` for `file`, in the layout the source's UDP version expects.
pub fn ping(file: &Md4Hash, parts: &[bool], udp_version: u32) -> Packet {
    let mut w = Writer::new();
    w.bytes(&file.0);
    if udp_version > 3 {
        w.bytes(&msg::encode_part_status(Some(parts)));
    }
    if udp_version > 2 {
        w.u16(0); // complete sources we know of
    }
    Packet::new(proto::EMULE, op::REASKFILEPING, w.into_inner())
}

/// Datagram bytes for `p` to `to`, obfuscated when the peer supports it and we know
/// the address it sees us from (our public IPv4, or our IPv6 for an IPv6 peer).
pub fn wrap(e: &Engine, p: &Packet, peer: Option<&Md4Hash>, to: IpAddr) -> Vec<u8> {
    let plain = p.encode_udp();
    let ip = {
        let st = e.state();
        match to {
            IpAddr::V4(_) => st.public_ip().map(IpAddr::V4),
            IpAddr::V6(_) => st.ipv6.local.map(IpAddr::V6),
        }
    };
    match (peer, ip, e.cfg().obfuscation) {
        (Some(h), Some(ip), true) => {
            let [m, r1, r2] = util::random_bytes();
            crypt::encrypt_ed2k_udp(&plain, h, ip, m, u16::from_le_bytes([r1, r2]))
        }
        _ => plain,
    }
}

/// `OP_DIRECTCALLBACKREQ`: asks a firewalled source with an open UDP port (Kad source
/// type 6) to connect to our TCP port, or with `natt`, to punch toward us for a NAT-T
/// stream (the NAT-T transports in the options byte).
pub fn direct_callback(e: &Engine, natt: bool) -> Packet {
    let mut w = Writer::new();
    w.u16(e.public_tcp_port());
    w.bytes(&e.user_hash.0);
    // Crypt layer supported and requested.
    // Bit 2: required.
    let c = e.cfg();
    let crypt = if c.require_obfuscation {
        0b111
    } else if c.obfuscation {
        0b011
    } else {
        0
    };
    w.u8(crypt | if natt { crate::natt::TRANSPORTS } else { 0 });
    Packet::new(proto::EMULE, op::DIRECTCALLBACKREQ, w.into_inner())
}

/// We are firewalled and published ourselves as a direct-callback source: connect to
/// the requester, at most once a minute per IP.
fn on_direct_callback(e: &Engine, from: SocketAddrV4, payload: &[u8]) {
    let mut r = Reader::new(payload);
    let Ok(port) = r.u16() else { return };
    let hash = r.array::<16>().ok().map(Md4Hash);
    let options = r.u8().unwrap_or(0);
    let now = Instant::now();
    {
        let mut st = e.state();
        if !st.kad.firewalled {
            return;
        }
        st.direct_callbacks
            .retain(|_, t| now.duration_since(*t) < Duration::from_secs(60));
        if st.direct_callbacks.insert(*from.ip(), now).is_some() {
            return;
        }
    }
    // A firewalled requester asks for a NAT-T stream: our TCP dial would not reach it.
    if let (Some(hash), true) = (hash, options & crate::natt::TRANSPORTS != 0)
        && e.natt.get().is_some()
    {
        crate::natt::on_direct(e, from, hash, options);
        return;
    }
    tracing::debug!(
        "direct callback request: connecting to {}:{port}",
        from.ip()
    );
    e.connect_to(SocketAddrV4::new(*from.ip(), port).into());
}

/// Handles an eD2K client datagram; returns the answer to send back, if any.
pub fn on_packet(e: &Engine, from: SocketAddr, p: &Packet) -> Option<(Packet, Option<Md4Hash>)> {
    match p.opcode {
        op::REASKFILEPING => on_ping(e, from.ip(), &p.payload),
        op::DIRECTCALLBACKREQ => {
            // A Kad feature, so IPv4 only.
            if let SocketAddr::V4(from) = from {
                on_direct_callback(e, from, &p.payload);
            }
            None
        }
        op::REASKACK | op::FILENOTFOUND | op::QUEUEFULL => {
            on_answer(e, from, p);
            None
        }
        op::HOLEPUNCH => {
            if let Some(n) = e.natt.get() {
                n.punched(from);
            }
            None
        }
        op::NATT_ENDPOINT_HINT => {
            if let SocketAddr::V4(from) = from {
                crate::natt::on_hint(e, from, &p.payload);
            }
            None
        }
        op::REASKCALLBACKUDP => {
            if let SocketAddr::V4(from) = from {
                relay_callback(e, from, &p.payload);
            }
            None
        }
        _ => None,
    }
}

/// Buddy side: a reask for the firewalled node we serve goes to it over TCP as
/// `OP_REASKCALLBACKTCP`: `<requester ip 4><udp port 2>` and the request after the buddy id.
/// At most one every 2 s per requester IP, and requests from 30 IPs a minute. A NAT-T
/// rendezvous (`OP_RENDEZVOUS`) that cannot be served gets a failure frame; one that
/// asks for it gets the node's endpoint as a hint, and a punch.
pub(crate) fn relay_callback(e: &Engine, from: SocketAddrV4, payload: &[u8]) {
    use crate::natt;
    if payload.len() < 32 {
        return;
    }
    let buddy_id: [u8; 16] = payload[..16].try_into().expect("16 bytes");
    // `<A0><hash 16><options 1><file 16>`, and the 7-byte tail ending in a transport hint.
    let rv = (payload.len() >= 66 && payload[32] == 0xA0).then(|| {
        let opts = payload[49];
        let hint = match payload.get(72) {
            Some(1) => 0x80,
            Some(2) => 0x40,
            _ => 0,
        };
        (
            Md4Hash(payload[33..49].try_into().expect("16 bytes")),
            opts,
            (opts | hint) & natt::TRANSPORTS,
        )
    });
    let now = Instant::now();
    let fail = |reason: u8, key: Option<Md4Hash>| {
        let f = natt::failure_frame(&buddy_id, reason);
        let p = Packet::new(f[0], f[1], f[2..].to_vec());
        let bytes = wrap(e, &p, key.as_ref(), (*from.ip()).into());
        let _ = e.kad_tx.send(crate::kad::Cmd::SendUdp(from.into(), bytes));
    };
    let key = rv.and_then(|(h, o, _)| (o & 1 != 0).then_some(h));
    let (tx, node) = {
        let mut st = e.state();
        st.buddy_relays
            .retain(|_, t| now.duration_since(*t) < Duration::from_secs(60));
        let recent = st
            .buddy_relays
            .get(from.ip())
            .is_some_and(|t| now.duration_since(*t) < Duration::from_secs(2));
        if recent {
            return;
        }
        let full = st.buddy_relays.len() >= 30;
        st.buddy_relays.insert(*from.ip(), now);
        let served = st.buddy_serving.and_then(|sid| st.sessions.get(&sid));
        let tx = served.map(|s| s.tx.clone());
        let node = served.and_then(|s| s.user_hash).zip(st.buddy_node);
        match (tx, full) {
            (None, _) => {
                drop(st);
                if rv.is_some() {
                    fail(natt::FAIL_NO_NODE, key);
                }
                return;
            }
            (Some(_), true) => {
                st.buddy_relays.remove(from.ip());
                drop(st);
                if rv.is_some() {
                    fail(natt::FAIL_LATER, key);
                }
                return;
            }
            (Some(tx), false) => (tx, node),
        }
    };
    // Both sides named their transports and share none: the meeting would fail anyway.
    if let (Some((_, _, asked)), Some((_, (_, opts)))) = (rv, node) {
        let served = opts & natt::TRANSPORTS;
        if asked != 0 && served != 0 && asked & served == 0 {
            fail(natt::FAIL_NO_TRANSPORT, key);
            return;
        }
    }
    let mut w = Vec::with_capacity(6 + payload.len() - 16);
    w.extend_from_slice(&from.ip().octets());
    w.extend_from_slice(&from.port().to_le_bytes());
    w.extend_from_slice(&payload[16..]);
    let p = Packet::new(
        proto::EMULE,
        openmule_proto::opcodes::emule::REASKCALLBACKTCP,
        w,
    );
    let _ = tx.send(crate::peer::Cmd::Send(p));
    // `OP_NATT_ENDPOINT_HINT`: where the node's UDP is seen from, which its NAT keeps.
    if let (Some((rhash, opts, _)), Some((node_hash, (at, node_opts)))) = (rv, node)
        && opts & natt::HINT_BIT != 0
        && natt::usable(e, *at.ip())
    {
        let mut h = Vec::with_capacity(56);
        h.push(1);
        h.extend_from_slice(&node_hash.0);
        h.extend_from_slice(&buddy_id);
        h.extend_from_slice(&payload[50..66]);
        h.extend_from_slice(&at.ip().octets());
        h.extend_from_slice(&at.port().to_le_bytes());
        h.push(node_opts);
        let key = (opts & 1 != 0).then_some(&rhash);
        e.state().buddy_hint = Some((now, from, h.clone(), key.copied()));
        for p in [
            Packet::new(proto::EMULE, op::NATT_ENDPOINT_HINT, h),
            Packet::new(proto::EMULE, op::HOLEPUNCH, Vec::new()),
        ] {
            let bytes = wrap(e, &p, key, (*from.ip()).into());
            let _ = e.kad_tx.send(crate::kad::Cmd::SendUdp(from.into(), bytes));
        }
    }
}

/// Uploader side: a waiting client asks for its queue rank.
fn on_ping(e: &Engine, from: IpAddr, payload: &[u8]) -> Option<(Packet, Option<Md4Hash>)> {
    let mut r = Reader::new(payload);
    let file = Md4Hash(r.array().ok()?);
    // UDP v4+ peers append their part status before the complete-source count.
    let extended = r.remaining() > 2;
    let mut st = e.state();
    let ours = st.shared.contains_key(&file) || st.downloads.contains_key(&file);
    if ours && let [.., lo, hi] = payload[16..] {
        st.complete_reports
            .insert(file, (u16::from_le_bytes([lo, hi]), Instant::now()));
    }
    let parts: Option<Option<Vec<bool>>> = if st.shared.contains_key(&file) {
        Some(None)
    } else {
        st.downloads
            .get(&file)
            .filter(|d| d.status != Status::Complete && d.part_status().iter().any(|x| *x))
            .map(|d| Some(d.part_status()))
    };
    let Some(parts) = parts else {
        return Some((
            Packet::new(proto::EMULE, op::FILENOTFOUND, Vec::new()),
            None,
        ));
    };
    let ratios = st.queue_weights();
    let ratio = |u: &Md4Hash| ratios.get(u).copied().unwrap_or(1.0);
    let Some((rank, queued_for)) = st.uploads.reask(from, &ratio) else {
        // Unknown to us: it must connect over TCP to queue.
        return None;
    };
    if queued_for != file {
        return None;
    }
    let user = st
        .uploads
        .waiting
        .iter()
        .find(|w| w.addr.ip() == from)
        .filter(|w| w.crypt)
        .map(|w| w.user_hash);
    drop(st);
    let mut w = Writer::new();
    if extended {
        w.bytes(&msg::encode_part_status(parts.as_deref()));
    }
    w.u16(rank);
    Some((
        Packet::new(proto::EMULE, op::REASKACK, w.into_inner()),
        user,
    ))
}

/// Downloader side: the answer to one of our reasks.
fn on_answer(e: &Engine, from: SocketAddr, p: &Packet) {
    let mut st = e.state();
    let now = Instant::now();
    for d in st.downloads.values_mut() {
        let Some(key) = d
            .sources
            .iter()
            .find(|(_, s)| {
                s.reask_sent.is_some()
                    && s.udp_port == from.port()
                    && match from.ip() {
                        IpAddr::V4(ip) => s.ipv6.is_none() && msg::id_to_ip(s.client_id) == ip,
                        IpAddr::V6(ip) => s.ipv6 == Some(ip),
                    }
            })
            .map(|(k, _)| *k)
        else {
            continue;
        };
        let part_count = d.part_count() as usize;
        match p.opcode {
            op::FILENOTFOUND => {
                d.sources.remove(&key);
            }
            op::QUEUEFULL => {
                let s = d.sources.get_mut(&key).expect("found above");
                s.reask_sent = None;
                s.next_try = now + REASK;
            }
            _ => {
                let s = d.sources.get_mut(&key).expect("found above");
                let mut r = Reader::new(&p.payload);
                if s.udp_version > 3 {
                    match msg::decode_part_status(&mut r) {
                        Ok(Some(parts)) if parts.len() >= part_count => {
                            s.parts = Some(parts[..part_count].to_vec());
                        }
                        Ok(None) => s.parts = None,
                        _ => {}
                    }
                }
                if let Ok(rank) = r.u16() {
                    s.queue_rank = rank;
                }
                s.reask_sent = None;
                s.state = SourceState::Queued;
                s.next_try = now + REASK;
            }
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_layout_follows_udp_version() {
        let f = Md4Hash::digest(b"f");
        assert_eq!(ping(&f, &[true], 2).payload.len(), 16);
        assert_eq!(ping(&f, &[true], 3).payload.len(), 18);
        // 16 hash + 2 count + 1 bitfield byte + 2 complete sources.
        assert_eq!(ping(&f, &[true], 4).payload.len(), 21);
    }
}
