//! eD2K client UDP: queue reasks (`OP_REASKFILEPING`) so queued downloads need no
//! open TCP connection, in both roles. The datagrams share the Kad UDP socket.

use std::net::SocketAddrV4;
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

/// Datagram bytes for `p`, obfuscated when the peer supports it and we know our IP.
pub fn wrap(e: &Engine, p: &Packet, peer: Option<&Md4Hash>) -> Vec<u8> {
    let plain = p.encode_udp();
    let ip = e.state().public_ip();
    match (peer, ip, e.cfg().obfuscation) {
        (Some(h), Some(ip), true) => {
            let [m, r1, r2] = util::random_bytes();
            crypt::encrypt_ed2k_udp(&plain, h, ip, m, u16::from_le_bytes([r1, r2]))
        }
        _ => plain,
    }
}

/// `OP_DIRECTCALLBACKREQ`: asks a firewalled source with an open UDP port (Kad source
/// type 6) to connect to our TCP port.
pub fn direct_callback(e: &Engine) -> Packet {
    let mut w = Writer::new();
    w.u16(e.tcp_port);
    w.bytes(&e.user_hash.0);
    // Crypt layer supported and requested.
    w.u8(if e.cfg().obfuscation { 0b011 } else { 0 });
    Packet::new(proto::EMULE, op::DIRECTCALLBACKREQ, w.into_inner())
}

/// We are firewalled and published ourselves as a direct-callback source: connect to
/// the requester, at most once a minute per IP.
fn on_direct_callback(e: &Engine, from: SocketAddrV4, payload: &[u8]) {
    let mut r = Reader::new(payload);
    let Ok(port) = r.u16() else { return };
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
    tracing::debug!(
        "direct callback request: connecting to {}:{port}",
        from.ip()
    );
    e.connect_to(SocketAddrV4::new(*from.ip(), port));
}

/// Handles an eD2K client datagram; returns the answer to send back, if any.
pub fn on_packet(e: &Engine, from: SocketAddrV4, p: &Packet) -> Option<(Packet, Option<Md4Hash>)> {
    match p.opcode {
        op::REASKFILEPING => on_ping(e, from, &p.payload),
        op::DIRECTCALLBACKREQ => {
            on_direct_callback(e, from, &p.payload);
            None
        }
        op::REASKACK | op::FILENOTFOUND | op::QUEUEFULL => {
            on_answer(e, from, p);
            None
        }
        _ => None,
    }
}

/// Uploader side: a waiting client asks for its queue rank.
fn on_ping(e: &Engine, from: SocketAddrV4, payload: &[u8]) -> Option<(Packet, Option<Md4Hash>)> {
    let mut r = Reader::new(payload);
    let file = Md4Hash(r.array().ok()?);
    // UDP v4+ peers append their part status before the complete-source count.
    let extended = r.remaining() > 2;
    let mut st = e.state();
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
    let ratios: std::collections::HashMap<Md4Hash, f32> = st
        .uploads
        .waiting
        .iter()
        .map(|w| (w.user_hash, st.ratio(&w.user_hash)))
        .collect();
    let ratio = |u: &Md4Hash| ratios.get(u).copied().unwrap_or(1.0);
    let Some((rank, queued_for)) = st.uploads.reask(*from.ip(), &ratio) else {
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
        .find(|w| *w.addr.ip() == *from.ip())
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
fn on_answer(e: &Engine, from: SocketAddrV4, p: &Packet) {
    let mut st = e.state();
    let now = Instant::now();
    for d in st.downloads.values_mut() {
        let Some(key) = d
            .sources
            .iter()
            .find(|(_, s)| {
                s.reask_sent.is_some()
                    && s.udp_port == from.port()
                    && msg::id_to_ip(s.client_id) == *from.ip()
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
