//! Server UDP (each server listens on its TCP port + 4): status pings that keep user
//! and file counts, flags and obfuscation ports fresh and spot dead servers; searches
//! across every known server ("global" search); and source requests to the servers
//! we are not connected to.

use std::collections::VecDeque;
use std::net::SocketAddrV4;
use std::time::{Duration, Instant};

use openmule_proto::Md4Hash;
use openmule_proto::crypt;
use openmule_proto::msg::{self, SearchQuery};
use openmule_proto::opcodes::{proto, server_udp as op, st};
use openmule_proto::packet::Packet;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

use crate::download::Status;
use crate::{Engine, SearchResult, util};

#[derive(Debug)]
pub enum Cmd {
    /// Ask every other known server, one per second.
    Search(u32, SearchQuery),
}

/// eMule pings each server about every 4 hours.
const PING_EVERY: Duration = Duration::from_secs(4 * 3600);
/// An obfuscated ping's answer may take this long before the plain one goes.
const CRYPT_PING_WAIT: Duration = Duration::from_secs(20);
/// Source requests go to one server at a time, round robin.
const SOURCES_EVERY: Duration = Duration::from_secs(30);
/// Files per source request (eMule's `MAX_REQUESTS_PER_SERVER`).
const FILES_PER_REQUEST: usize = 35;
/// Late answers still count for this long after the last server was asked.
const SEARCH_GRACE: Duration = Duration::from_secs(5);

struct GlobalSearch {
    id: u32,
    query: SearchQuery,
    queue: VecDeque<SocketAddrV4>,
    last: Instant,
}

fn udp_addr(a: SocketAddrV4) -> SocketAddrV4 {
    SocketAddrV4::new(*a.ip(), a.port().wrapping_add(4))
}

pub async fn run(e: Engine, mut rx: mpsc::UnboundedReceiver<Cmd>) {
    let local = e.cfg().bind_ip().unwrap_or(std::net::Ipv4Addr::UNSPECIFIED);
    let sock = match UdpSocket::bind((local, 0)).await {
        Ok(s) => s,
        Err(err) => {
            tracing::warn!("server UDP disabled: {err}");
            return;
        }
    };
    let mut shutdown = e.shutdown.subscribe();
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let mut search: Option<GlobalSearch> = None;
    let mut next_sources = Instant::now() + Duration::from_secs(60);
    let mut sources_turn = 0usize;
    let mut buf = vec![0u8; 8192];
    loop {
        tokio::select! {
            _ = shutdown.changed() => return,
            c = rx.recv() => match c {
                Some(Cmd::Search(id, query)) => {
                    if let Some(old) = search.take() {
                        e.add_results(old.id, [], true);
                    }
                    let queue = others(&e).into();
                    search = Some(GlobalSearch { id, query, queue, last: Instant::now() });
                }
                None => return,
            },
            _ = tick.tick() => {
                if let Some(s) = &mut search {
                    let done = match s.queue.pop_front() {
                        Some(addr) => {
                            let flags = flags_of(&e, addr);
                            let p = msg::global_search_request(&s.query, flags);
                            let _ = sock.send_to(&p.encode_udp(), udp_addr(addr)).await;
                            s.last = Instant::now();
                            false
                        }
                        None => s.last.elapsed() > SEARCH_GRACE,
                    };
                    let stopped = !e.state().searches.get(&s.id).is_some_and(|x| x.running);
                    if done || stopped {
                        e.add_results(s.id, [], true);
                        search = None;
                    }
                }
                ping_one(&e, &sock).await;
                if Instant::now() >= next_sources {
                    next_sources = Instant::now() + SOURCES_EVERY;
                    ask_sources(&e, &sock, &mut sources_turn).await;
                }
            }
            r = sock.recv_from(&mut buf) => {
                let Ok((n, std::net::SocketAddr::V4(from))) = r else { continue };
                let Some((server, d)) = incoming(&e, from, &buf[..n]) else { continue };
                let Ok(p) = Packet::decode_udp(&d) else { continue };
                if p.proto == proto::EDONKEY {
                    on_packet(&e, server, &p, search.as_ref().map(|s| s.id));
                }
            }
        }
    }
}

/// A datagram from a listed server: plain from its TCP port + 4, or obfuscated (from
/// + 12 or its obfuscation port), keyed with a pending crypt ping's challenge or its key.
fn incoming(e: &Engine, from: SocketAddrV4, b: &[u8]) -> Option<(SocketAddrV4, Vec<u8>)> {
    let st = e.state();
    let s = st.servers.iter().find(|s| {
        s.entry.ip == *from.ip()
            && (s.entry.port.wrapping_add(4) == from.port()
                || s.entry.port.wrapping_add(12) == from.port()
                || s.entry.number(st::UDPPORTOBFUSCATION) == u64::from(from.port()))
    })?;
    if b.first() == Some(&0xE3) {
        return Some((s.addr(), b.to_vec()));
    }
    let challenge = s.crypt_ping.map(|_| s.challenge);
    let key = s.entry.number(st::UDPKEY) as u32;
    let d = challenge
        .into_iter()
        .chain([key])
        .find_map(|k| crypt::decrypt_server_udp(b, k, true))?;
    Some((s.addr(), d))
}

/// Known servers other than the one we are connected to.
fn others(e: &Engine) -> Vec<SocketAddrV4> {
    let st = e.state();
    let current = st
        .server
        .as_ref()
        .and_then(|s| s.address.parse::<SocketAddrV4>().ok());
    st.servers
        .iter()
        .map(|s| s.addr())
        .filter(|a| Some(*a) != current && !a.ip().is_unspecified())
        .collect()
}

fn flags_of(e: &Engine, addr: SocketAddrV4) -> u32 {
    e.state()
        .servers
        .iter()
        .find(|s| s.addr() == addr)
        .map_or(0, |s| s.entry.number(st::UDPFLAGS) as u32)
}

/// Pings the server that waited longest, if one is due: obfuscated first when we know our
/// public IP (its answer always carries the UDP key), plain 20 s later if unanswered. Like
/// eMule, an unanswered plain ping counts as a failure until the answer arrives, except in
/// a round brought forward for a NAT callback's key.
async fn ping_one(e: &Engine, sock: &UdpSocket) {
    let now = Instant::now();
    let obfuscation = e.cfg().obfuscation;
    let due = {
        let mut st = e.state();
        let public = st.public_ip();
        let s = st
            .servers
            .iter_mut()
            .filter(|s| !s.entry.ip.is_unspecified())
            .filter(|s| match s.crypt_ping {
                Some(t) => now.duration_since(t) > CRYPT_PING_WAIT,
                None => {
                    s.last_ping
                        .is_none_or(|t| now.duration_since(t) > PING_EVERY)
                        || s.recover_at.is_some_and(|t| now >= t)
                }
            })
            .min_by_key(|s| s.last_ping);
        s.map(|s| {
            s.last_ping = Some(now);
            if s.crypt_ping.is_none() && obfuscation && public.is_some() {
                s.challenge = util::random_u32().max(1);
                s.crypt_ping = Some(now);
                let pad = util::random_bytes::<15>();
                let n = (util::random_u32() % 16) as usize;
                let to = SocketAddrV4::new(s.entry.ip, s.entry.port.wrapping_add(12));
                (to, msg::crypt_ping(s.challenge, &pad[..n]))
            } else {
                s.challenge = 0x55AA_0000 | (util::random_u32() & 0xFFFF);
                s.crypt_ping = None;
                if s.recover_at.take().is_none() {
                    s.failures += 1;
                }
                (
                    udp_addr(s.addr()),
                    msg::server_status_request(s.challenge).encode_udp(),
                )
            }
        })
    };
    if let Some((to, bytes)) = due {
        let _ = sock.send_to(&bytes, to).await;
    }
}

/// Asks the next server for sources of the downloads that still need them.
async fn ask_sources(e: &Engine, sock: &UdpSocket, turn: &mut usize) {
    let servers = others(e);
    if servers.is_empty() {
        return;
    }
    let addr = servers[*turn % servers.len()];
    *turn += 1;
    let flags = flags_of(e, addr);
    let files: Vec<(Md4Hash, u64)> = {
        let st = e.state();
        let mut v: Vec<_> = st
            .downloads
            .values()
            .filter(|d| d.status == Status::Downloading && d.sources.len() < 300)
            .filter(|d| {
                d.size <= openmule_proto::OLD_MAX_FILE_SIZE || flags & msg::udpflag::LARGEFILES != 0
            })
            .map(|d| (d.sources.len(), d.hash, d.size))
            .collect();
        v.sort();
        v.into_iter()
            .map(|(_, h, s)| (h, s))
            .take(FILES_PER_REQUEST)
            .collect()
    };
    if files.is_empty() {
        return;
    }
    let p = msg::global_sources_request(&files, flags);
    let _ = sock.send_to(&p.encode_udp(), udp_addr(addr)).await;
}

fn on_packet(e: &Engine, server: SocketAddrV4, p: &Packet, search: Option<u32>) {
    match p.opcode {
        op::GLOBSERVSTATRES => {
            let Ok(s) = msg::ServerStatus::decode(&p.payload) else {
                return;
            };
            let mut stt = e.state();
            let public = stt.public_ip();
            let Some(info) = stt.servers.iter_mut().find(|x| x.addr() == server) else {
                return;
            };
            if info.challenge == 0 || s.challenge != info.challenge {
                return;
            }
            info.challenge = 0;
            info.failures = 0;
            info.crypt_ping = None;
            info.recover_at = None;
            // A plain answer from some servers carries no key: keep the one we have.
            let keyed = s.udp_key != 0;
            if keyed {
                info.udp_key_for = Some(public);
            }
            info.users = s.users;
            info.files = s.files;
            // Servers that announce obfuscation without ports use the defaults.
            let tcp_obf = match (
                s.tcp_obfuscation_port,
                s.udp_flags & msg::udpflag::TCPOBFUSCATION,
            ) {
                (0, 0) => 0,
                (0, _) => server.port(),
                (p, _) => p,
            };
            let entry = &mut info.entry;
            entry.set_number(st::UDPFLAGS, s.udp_flags);
            entry.set_number(st::TCPPORTOBFUSCATION, u32::from(tcp_obf));
            entry.set_number(st::UDPPORTOBFUSCATION, u32::from(s.udp_obfuscation_port));
            if keyed {
                entry.set_number(st::UDPKEY, s.udp_key);
            }
            entry.set_number(st::MAXUSERS, s.max_users);
            entry.set_number(st::LOWIDUSERS, s.low_id_users);
        }
        op::GLOBSEARCHRES => {
            let (Some(id), Ok(found)) = (search, msg::decode_global_results(&p.payload)) else {
                return;
            };
            e.add_results(id, found.iter().filter_map(SearchResult::from_entry), false);
        }
        op::GLOBFOUNDSOURCES => {
            let Ok(found) = msg::decode_global_sources(&p.payload) else {
                return;
            };
            for (file, sources) in found {
                let n = sources
                    .iter()
                    .filter(|s| e.add_source(&file, s, Some(server)))
                    .count();
                if n > 0 {
                    tracing::debug!("server {server} (UDP): {n} new sources for {file}");
                }
            }
        }
        _ => {}
    }
}
