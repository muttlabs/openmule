//! NAT callbacks through eD2K servers: Lugdunum's (eserver 17.15), the wake keepalive
//! of ed2k-server 0.9.85, and its cross-server callback (0.9.86).
//!
//! A LowID asks its server (`OP_NAT_CALLBACKREQUEST`, server-way obfuscated UDP) to
//! forward its endpoint to another LowID; the target punches and dials it over NAT-T,
//! then asks for the reverse forward so the requester dials it too. On a wake server
//! the forward first wakes the target, which answers with fresh `0x9F` keepalives.

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddrV4;
use std::time::{Duration, Instant};

use openmule_proto::Md4Hash;
use openmule_proto::crypt;
use openmule_proto::msg::{self, NatForward, srvflag, udpflag};
use openmule_proto::opcodes::{server_udp, st};
use openmule_proto::packet::Packet;

use crate::{Engine, State, natt, util};

/// Our own server takes a burst of 10 `0xA6`, then one a second; we stay one below.
const BURST: f64 = 9.0;
/// Copies of a request that brought no answer: every 5 s, at most four.
const COPY_EVERY: Duration = Duration::from_secs(5);
const COPIES: u8 = 4;
/// A forward from a target this soon after our request answers it (no reverse).
const ANSWERED: Duration = Duration::from_secs(60);
/// The server's UDP quick path stays open this long after our last request.
const QUICK_PATH: Duration = Duration::from_secs(20);
const MAX_WAKES: usize = 16;
const WAKE_WAIT: Duration = Duration::from_secs(5);
const DUPLICATE: Duration = Duration::from_secs(10);
const ACTIONS_PER_MINUTE: usize = 20;
/// Cross-server: per server a burst of 5, then one per 2 s, at most 30 targets in 10 min.
const FOREIGN_BURST: f64 = 5.0;
const FOREIGN_TARGETS: usize = 30;
const FOREIGN_WAIT: Duration = Duration::from_secs(30);
const COOLDOWN: Duration = Duration::from_secs(600);
/// A missing key is asked for at most every 20 min, and looked for every 30 s.
const KEY_REASK: Duration = Duration::from_secs(1200);
const KEY_CHECK: Duration = Duration::from_secs(30);

/// A token bucket.
#[derive(Default)]
struct Pacer {
    tokens: f64,
    at: Option<Instant>,
}

impl Pacer {
    /// Takes a token, leaving `keep` of them for more urgent requests.
    fn take(&mut self, now: Instant, burst: f64, every: Duration, keep: f64) -> bool {
        let refill = self.at.map_or(burst, |t| {
            now.duration_since(t).as_secs_f64() / every.as_secs_f64()
        });
        self.tokens = (self.tokens + refill).min(burst);
        self.at = Some(now);
        if self.tokens - 1.0 < keep {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}

/// A target we asked our server to call back.
struct Asked {
    file: Md4Hash,
    last: Instant,
    copies: u8,
    answered: bool,
}

/// A target asked through its own server.
struct Target {
    at: Instant,
    hash: Option<Md4Hash>,
    answered: bool,
}

#[derive(Default)]
struct Foreign {
    pacer: Pacer,
    targets: HashMap<u32, Target>,
}

/// The engine's NAT callback bookkeeping.
#[derive(Default)]
pub struct Book {
    pacer: Pacer,
    asked: HashMap<u32, Asked>,
    last_request: Option<Instant>,
    /// Requester ID -> when its wake came.
    wakes: HashMap<u32, Instant>,
    seen: HashMap<(SocketAddrV4, u32), Instant>,
    actions: VecDeque<Instant>,
    foreign: HashMap<SocketAddrV4, Foreign>,
    /// When we last looked for servers whose key a NAT callback waits for.
    pub(crate) key_check: Option<Instant>,
}

impl Book {
    /// A new server session: a new pacer, nothing pending.
    pub fn reset(&mut self) {
        self.pacer = Pacer::default();
        self.asked.clear();
        self.wakes.clear();
        self.last_request = None;
    }

    /// Room for a cross-server request to `target` on `server`, taken if there is.
    fn admit_foreign(&mut self, server: SocketAddrV4, target: u32, now: Instant) -> bool {
        let f = self.foreign.entry(server).or_default();
        f.targets.retain(|_, t| now.duration_since(t.at) < COOLDOWN);
        if f.targets.contains_key(&target)
            || f.targets.len() >= FOREIGN_TARGETS
            || !f
                .pacer
                .take(now, FOREIGN_BURST, Duration::from_secs(2), 0.0)
        {
            return false;
        }
        f.targets.insert(
            target,
            Target {
                at: now,
                hash: None,
                answered: false,
            },
        );
        true
    }

    /// One more acted-on forward, unless it repeats one or the minute's limit is hit.
    fn act(&mut self, to: SocketAddrV4, requester: u32, now: Instant) -> bool {
        self.seen
            .retain(|_, at| now.duration_since(*at) < DUPLICATE);
        while self
            .actions
            .front()
            .is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(60))
        {
            self.actions.pop_front();
        }
        if self.seen.contains_key(&(to, requester)) || self.actions.len() >= ACTIONS_PER_MINUTE {
            return false;
        }
        self.seen.insert((to, requester), now);
        self.actions.push_back(now);
        true
    }
}

/// How to reach a listed server the server way: its obfuscation UDP port, its UDP key
/// for our address, and its UDP flags (from its last status answer).
#[derive(Clone, Copy)]
pub(crate) struct Way {
    pub to: SocketAddrV4,
    pub key: u32,
    pub udp_flags: u32,
}

pub(crate) fn way(st: &State, server: SocketAddrV4) -> Option<Way> {
    let s = st.servers.iter().find(|s| s.addr() == server)?;
    let port = s.entry.number(st::UDPPORTOBFUSCATION) as u16;
    let key = s.entry.number(st::UDPKEY) as u32;
    // The key is for the public IP we had when it came; another one makes it stale. One
    // that came while ours was unknown lasts until we learn it: it may be for another.
    let fresh = s.udp_key_for == Some(st.public_ip());
    (port != 0 && key != 0 && fresh).then_some(Way {
        to: SocketAddrV4::new(*server.ip(), port),
        key,
        udp_flags: s.entry.number(st::UDPFLAGS) as u32,
    })
}

/// Brings `server`'s next status ping forward, to now or 20 min after its last one: a
/// NAT callback waits for its UDP key. Never later, and not while a ping is out.
pub(crate) fn recover(st: &mut State, server: SocketAddrV4, now: Instant) {
    let Some(s) = st.servers.iter_mut().find(|s| s.addr() == server) else {
        return;
    };
    let flags = s.entry.number(st::UDPFLAGS) as u32;
    if s.crypt_ping.is_some() || (flags != 0 && flags & udpflag::UDPOBFUSCATION == 0) {
        return;
    }
    let at = s.last_ping.map_or(now, |t| (t + KEY_REASK).max(now));
    s.recover_at = Some(s.recover_at.map_or(at, |r| r.min(at)));
}

/// Servers whose UDP key a NAT callback waits for: our callback server, and listed
/// cross-server ones our LowID sources name. Their pings come early.
fn recover_keys(st: &mut State, now: Instant) {
    if st.public_ip().is_none() {
        return; // the ping would go plain, which Lugdunum answers without a key
    }
    let mut need: Vec<SocketAddrV4> = st
        .server
        .as_ref()
        .filter(|c| c.nat_callback)
        .and_then(|c| c.address.parse().ok())
        .into_iter()
        .collect();
    let foreign: std::collections::HashSet<SocketAddrV4> = st
        .servers
        .iter()
        .filter(|s| s.entry.number(st::UDPFLAGS) as u32 & udpflag::FOREIGN_NAT_CALLBACK != 0)
        .map(|s| s.addr())
        .collect();
    for d in st.downloads.values() {
        need.extend(
            d.sources
                .values()
                .filter(|s| msg::is_low_id(s.client_id))
                .filter_map(|s| s.server.filter(|a| foreign.contains(a))),
        );
    }
    need.sort();
    need.dedup();
    need.retain(|a| way(st, *a).is_none());
    for a in need {
        recover(st, a, now);
    }
}

/// A server that takes cross-server callbacks.
pub(crate) fn takes_foreign(w: &Way) -> bool {
    w.udp_flags & udpflag::FOREIGN_NAT_CALLBACK != 0
}

/// Sends `p` to the server the server way, from the client UDP socket.
fn send(e: &Engine, w: &Way, p: &Packet) {
    let random = util::random_u32() as u16;
    let bytes = crypt::encrypt_server_udp(&p.encode_udp(), w.key, random, true);
    let _ = e.kad_tx.send(crate::kad::Cmd::SendUdp(w.to.into(), bytes));
}

/// The callback-active state of a session: a 24-byte `IDCHANGE` with TCP flag `0x1000`
/// answering our opt-in; the wake keepalive when the server also sets `0x100000`.
pub(crate) fn session_flags(tcp_flags: u32, extended: bool, udp_flags: u32) -> (bool, bool) {
    let active = extended && tcp_flags & srvflag::NAT_CALLBACK != 0;
    let wake = active
        && (tcp_flags & srvflag::PUNCH_WAKE != 0 || udp_flags & udpflag::FOREIGN_NAT_CALLBACK != 0);
    (active, wake)
}

/// Our current server, when the NAT callback runs with it.
fn current(st: &State) -> Option<(SocketAddrV4, Way, u32, bool)> {
    let c = st.server.as_ref().filter(|c| c.nat_callback)?;
    let addr = c.address.parse().ok()?;
    Some((addr, way(st, addr)?, c.flags, c.wake))
}

/// Sends a `0x9F` keepalive to our server: server-way to its obfuscation port on a wake
/// server whose key we know, else plain to its TCP port + 4.
pub(crate) fn keepalive(e: &Engine) {
    let (to, key) = {
        let st = e.state();
        let Some(c) = st.server.as_ref() else { return };
        let Ok(addr) = c.address.parse::<SocketAddrV4>() else {
            return;
        };
        match way(&st, addr).filter(|_| c.wake) {
            Some(w) => (w.to, Some(w.key)),
            None => (
                SocketAddrV4::new(*addr.ip(), addr.port().wrapping_add(4)),
                None,
            ),
        }
    };
    let p = msg::natt_keepalive(&e.user_hash).encode_udp();
    let bytes = match key {
        Some(k) => crypt::encrypt_server_udp(&p, k, util::random_u32() as u16, true),
        None => p,
    };
    let _ = e.kad_tx.send(crate::kad::Cmd::SendUdp(to.into(), bytes));
}

/// The wake answer: `0x9F` at 0, 0.5 and 1 s.
fn keepalive_burst(e: &Engine) {
    let e = e.clone();
    tokio::spawn(async move {
        for i in 0..3 {
            if i > 0 {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            keepalive(&e);
        }
    });
}

/// Whether we can ask our server for NAT callbacks now.
pub(crate) fn can_request(st: &State) -> bool {
    current(st).is_some()
}

/// Asks our server to forward our endpoint to LowID `target` (odd IDs only), paced.
/// Records `file` so the session that follows asks for it.
pub(crate) fn request(e: &Engine, target: u32, file: Md4Hash) -> bool {
    let now = Instant::now();
    let (w, us) = {
        let mut st = e.state();
        let Some((_, w, ..)) = current(&st) else {
            return false;
        };
        let us = st.our_id();
        // The last token is kept for a reverse callback.
        if target & 1 == 0 || !st.natcb.pacer.take(now, BURST, Duration::from_secs(1), 1.0) {
            return false;
        }
        st.natcb.asked.insert(
            target,
            Asked {
                file,
                last: now,
                copies: 0,
                answered: false,
            },
        );
        st.natcb.last_request = Some(now);
        st.callbacks.insert(target, (file, now));
        (w, us)
    };
    tracing::debug!("asking the server for a NAT callback from {target}");
    send(e, &w, &msg::nat_callback_request(target, us));
    true
}

/// Asks LowID `target`'s own server (`server`, not ours) to wake it toward us.
pub(crate) fn request_foreign(
    e: &Engine,
    server: SocketAddrV4,
    target: u32,
    hash: Option<Md4Hash>,
    file: Md4Hash,
) -> bool {
    let now = Instant::now();
    let (w, crypt) = {
        let mut st = e.state();
        let Some(w) = way(&st, server).filter(takes_foreign) else {
            return false;
        };
        if target & 1 == 0 || !st.natcb.admit_foreign(server, target, now) {
            return false;
        }
        if let Some(t) = st
            .natcb
            .foreign
            .get_mut(&server)
            .and_then(|f| f.targets.get_mut(&target))
        {
            t.hash = hash;
        }
        st.callbacks.insert(target, (file, now));
        (w, e.cfg().obfuscation)
    };
    tracing::debug!("asking {server} to wake its LowID {target} toward us");
    let opts = if crypt { 0b001 } else { 0 };
    let p = msg::foreign_callback_request(target, opts, crypt.then_some(&e.user_hash));
    send(e, &w, &p);
    true
}

/// Once a second: copies of own-server requests that brought nothing in 5 s, and
/// expired bookkeeping.
pub(crate) fn tick(e: &Engine) {
    let now = Instant::now();
    let mut copies = Vec::new();
    let (w, us) = {
        let mut st = e.state();
        if st
            .natcb
            .key_check
            .is_none_or(|t| now.duration_since(t) >= KEY_CHECK)
        {
            st.natcb.key_check = Some(now);
            recover_keys(&mut st, now);
        }
        let cur = current(&st);
        let us = st.our_id();
        let State {
            natcb, callbacks, ..
        } = &mut *st;
        natcb
            .asked
            .retain(|_, a| now.duration_since(a.last) < ANSWERED);
        for f in natcb.foreign.values_mut() {
            f.targets.retain(|_, t| now.duration_since(t.at) < COOLDOWN);
        }
        let Some((_, w, ..)) = cur else { return };
        for (id, a) in natcb.asked.iter_mut() {
            let due = !a.answered
                && a.copies < COPIES
                && now.duration_since(a.last) >= COPY_EVERY
                // Its hello takes the entry: no session came yet.
                && callbacks.contains_key(id);
            // Copies leave two tokens: a reverse, then a first request, go before them.
            if due && natcb.pacer.take(now, BURST, Duration::from_secs(1), 2.0) {
                a.copies += 1;
                a.last = now;
                copies.push(*id);
            }
        }
        if !copies.is_empty() {
            natcb.last_request = Some(now);
            for id in &copies {
                if let Some(a) = natcb.asked.get(id) {
                    callbacks.insert(*id, (a.file, now));
                }
            }
        }
        (w, us)
    };
    for id in copies {
        send(e, &w, &msg::nat_callback_request(id, us));
    }
}

/// A forward from our server: `0x37` over TCP, or a server-way `0xA7` (`udp`).
pub(crate) fn on_forward(e: &Engine, f: NatForward, udp: bool) {
    let now = Instant::now();
    let to = SocketAddrV4::new(f.ip, f.udp_port);
    let peer = f.crypt.map(|(_, h)| h).filter(|h| *h != Md4Hash::default());
    let crypt = peer.is_some() && f.crypt.is_some_and(|(c, _)| c & 1 != 0);
    if f.udp_port == 0 || !natt::usable(e, f.ip) || e.natt.get().is_none() {
        return;
    }
    let (wake, punch_server, foreign_server) = {
        let st = e.state();
        let Some((_, w, flags, wake)) = current(&st) else {
            return;
        };
        let recent = st
            .natcb
            .last_request
            .is_some_and(|t| now.duration_since(t) < QUICK_PATH);
        let wake = wake && (!udp || (f.requester == 0 && recent));
        (
            wake,
            flags & srvflag::LOWID_HOLEPUNCH != 0,
            takes_foreign(&w),
        )
    };
    if wake && f.requester == 0 && foreign_server {
        // A client on another server: punch and wait to be dialled.
        if !e.state().natcb.act(to, 0, now) {
            return;
        }
        tracing::debug!("NAT callback: woken for {to}, a client on another server");
        keepalive_burst(e);
        natt::rendezvous(e, to, peer.unwrap_or_default(), crypt, false);
        return;
    }
    if wake && f.requester != 0 && punch_server {
        // A 0x61 should follow and say who dials; else we dial in 5 s.
        let repeat = {
            let mut st = e.state();
            let w = &mut st.natcb.wakes;
            w.retain(|_, at| now.duration_since(*at) < WAKE_WAIT * 2);
            if w.contains_key(&f.requester) {
                true
            } else if w.len() >= MAX_WAKES {
                return;
            } else {
                w.insert(f.requester, now);
                false
            }
        };
        keepalive_burst(e);
        if repeat {
            return;
        }
        tracing::debug!("NAT callback: woken for {to}");
        natt::rendezvous(e, to, peer.unwrap_or_default(), crypt, false);
        let e = e.clone();
        tokio::spawn(async move {
            tokio::time::sleep(WAKE_WAIT).await;
            if e.state().natcb.wakes.remove(&f.requester).is_some() {
                dial(&e, to, peer, crypt, f.requester);
            }
        });
        return;
    }
    dial(&e.clone(), to, peer, crypt, f.requester);
}

/// A `0x61` names `requester`: its wake is answered.
pub(crate) fn woken(e: &Engine, requester: Option<u32>) {
    if let Some(id) = requester {
        e.state().natcb.wakes.remove(&id);
    }
}

/// Punches and dials a forwarded endpoint, then asks for the reverse forward unless
/// this one answers our own request.
fn dial(e: &Engine, to: SocketAddrV4, peer: Option<Md4Hash>, crypt: bool, requester: u32) {
    let now = Instant::now();
    let (reverse, w, us) = {
        let mut st = e.state();
        if !st.natcb.act(to, requester, now) {
            return;
        }
        let ours = st
            .natcb
            .asked
            .get_mut(&requester)
            .map(|a| a.answered = true);
        let reverse = requester != 0
            && ours.is_none()
            && st.natcb.pacer.take(now, BURST, Duration::from_secs(1), 0.0);
        (reverse, current(&st).map(|c| c.1), st.our_id())
    };
    tracing::debug!("NAT callback: dialling {to} (requester {requester})");
    natt::callback_dial(e, to, peer, crypt);
    if let (true, Some(w)) = (reverse, w) {
        send(e, &w, &msg::nat_callback_request(requester, us));
    }
}

/// A server-way datagram on the client UDP socket from a listed server: an `0xA7` from
/// our server, or a cross-server answer from a server we asked. True when it was one.
pub(crate) fn receive(e: &Engine, data: &[u8], from: SocketAddrV4) -> bool {
    if data.first().is_none_or(|b| *b == 0xE3) {
        return false;
    }
    let (ways, ours) = {
        let st = e.state();
        if st.servers.iter().all(|s| s.entry.ip != *from.ip()) {
            return false;
        }
        let ours = current(&st).map(|c| c.0);
        let ways: Vec<(SocketAddrV4, Way)> = st
            .servers
            .iter()
            .filter(|s| s.entry.ip == *from.ip())
            .filter_map(|s| Some((s.addr(), way(&st, s.addr())?)))
            .collect();
        (ways, ours)
    };
    for (server, w) in ways {
        let Some(d) = crypt::decrypt_server_udp(data, w.key, true) else {
            continue;
        };
        let Ok(p) = Packet::decode_udp(&d) else {
            return true;
        };
        if p.opcode != server_udp::NAT_CALLBACKREQUESTED_UDP {
            return true;
        }
        let Some(f) = NatForward::decode(&p.payload) else {
            return true;
        };
        if Some(server) == ours {
            on_forward(e, f, true);
        } else if p.payload.len() == 27 {
            on_foreign_answer(e, server, f);
        }
        return true;
    }
    false
}

/// The source's own server answers our cross-server request with its endpoint.
fn on_foreign_answer(e: &Engine, server: SocketAddrV4, f: NatForward) {
    let now = Instant::now();
    let Some((crypt, hash)) = f.crypt else { return };
    let to = SocketAddrV4::new(f.ip, f.udp_port);
    if f.udp_port == 0 || !natt::usable(e, f.ip) {
        return;
    }
    {
        let mut st = e.state();
        let Some(t) = st
            .natcb
            .foreign
            .get_mut(&server)
            .and_then(|s| s.targets.get_mut(&f.requester))
        else {
            return;
        };
        let pending = !t.answered && now.duration_since(t.at) < FOREIGN_WAIT;
        if !pending || t.hash.is_some_and(|h| h != hash) {
            return;
        }
        t.answered = true;
    }
    tracing::debug!("{server} says its LowID {} is at {to}", f.requester);
    let peer = (hash != Md4Hash::default()).then_some(hash);
    natt::callback_dial(e, to, peer, peer.is_some() && crypt & 1 != 0);
}

/// Sources of a server that takes cross-server callbacks: worth keeping as LowIDs.
pub(crate) fn foreign_servers(st: &State) -> std::collections::HashSet<SocketAddrV4> {
    st.servers
        .iter()
        .map(|s| s.addr())
        .filter(|a| way(st, *a).is_some_and(|w| takes_foreign(&w)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacer_bursts_then_refills() {
        let mut p = Pacer::default();
        let t = Instant::now();
        let n = (0..20)
            .filter(|_| p.take(t, BURST, Duration::from_secs(1), 1.0))
            .count();
        assert_eq!(n, 8); // the last token stays for a reverse
        assert!(p.take(t, BURST, Duration::from_secs(1), 0.0));
        assert!(!p.take(t, BURST, Duration::from_secs(1), 0.0));
        assert!(p.take(
            t + Duration::from_secs(1),
            BURST,
            Duration::from_secs(1),
            0.0
        ));
    }

    #[test]
    fn foreign_requests_are_capped() {
        let mut b = Book::default();
        let s = SocketAddrV4::new([1, 2, 3, 4].into(), 4661);
        let t = Instant::now();
        let n = (0..10).filter(|i| b.admit_foreign(s, 2 * i + 1, t)).count();
        assert_eq!(n, 5);
        assert!(
            !b.admit_foreign(s, 1, t + Duration::from_secs(60)),
            "cooldown"
        );
        assert!(b.admit_foreign(s, 99, t + Duration::from_secs(60)));
    }

    #[test]
    fn repeated_forwards_are_acted_on_once() {
        let mut b = Book::default();
        let to = SocketAddrV4::new([1, 2, 3, 4].into(), 4672);
        let t = Instant::now();
        assert!(b.act(to, 7, t));
        assert!(!b.act(to, 7, t + Duration::from_secs(5)));
        assert!(b.act(to, 7, t + Duration::from_secs(11)));
    }

    #[test]
    fn only_an_extended_idchange_activates() {
        assert_eq!(session_flags(0x1000, false, 0), (false, false));
        assert_eq!(session_flags(0x1000, true, 0), (true, false));
        assert_eq!(session_flags(0x10_1000, true, 0), (true, true));
        assert_eq!(session_flags(0x1000, true, 0x10_0000), (true, true));
        assert_eq!(session_flags(0x10_0000, true, 0), (false, false));
    }
}
