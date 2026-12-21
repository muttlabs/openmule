//! NAT traversal between two firewalled (LowID) clients. A rendezvous tells both sides the
//! other's UDP endpoint: a server that coordinates hole punches (`OP_LOWID_HOLEPUNCH_*`),
//! or the Kad buddy of a firewalled source (`OP_RENDEZVOUS` in `OP_REASKCALLBACKUDP`).
//! Both punch their NATs, and the requester dials the other over QUIC or uTP carried in
//! the client UDP socket. Wire format: the NAT-T protocol as eMuleAI, emule-qt and aMule
//! speak it.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use openmule_proto::msg::HolePunch;
use openmule_proto::opcodes::{emule_udp, proto};
use openmule_proto::packet::Packet;
use openmule_proto::{Md4Hash, crypt};
use quinn::udp::{RecvMeta, Transmit};
use tokio::io::DuplexStream;
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use tokio_rustls::rustls;

use crate::{Engine, util, utp};

/// UDP protocol byte of NAT-T frames (`OP_UDPRESERVEDPROT2`); the next byte is the type.
pub const PROTO: u8 = 0xB2;
const UTP: u8 = 0x00;
const QUIC: u8 = 0x01;
const CAPS: u8 = 0x02;
const CAPS_ACK: u8 = 0x03;
/// `OP_NATT_FRAME_FAILED`: `<id 16><reason 1>`, a NAT-T request that will not be served.
const FAILED: u8 = 0x04;
pub const FAIL_NO_TRANSPORT: u8 = 1;
pub const FAIL_LATER: u8 = 2;
pub const FAIL_NO_NODE: u8 = 3;
/// `OP_NATT_FRAME_IPV6HANDOFF`: a served node names its IPv6 for a QUIC dial there.
const HANDOFF: u8 = 0x11;
/// Rendezvous extension element: the requester's IPv6 UDP endpoint, `<ipv6 16><port 2>`.
const EXT_UDP6: u8 = 0x01;
/// Connect-option bit of a rendezvous request: send me an endpoint hint.
pub const HINT_BIT: u8 = 0x20;
/// The transports we serve, as connect-option bits: uTP and QUIC.
pub const TRANSPORTS: u8 = 0x80 | 0x40;
const OPT_QUIC: u8 = 0x40;
const OPT_UTP: u8 = 0x80;
/// `OP_RENDEZVOUS`, inside an `OP_REASKCALLBACKUDP` to a source's Kad buddy.
const RENDEZVOUS: u8 = 0xA0;
const ALPN: &[u8] = b"ed2k-ai-natt-quic-v1";
/// QUIC payload per datagram: with the frame header and obfuscation it fits 1232 bytes.
const MAX_QUIC: u16 = 1222;
const PROOF_LEN: usize = 37;
const CAPS_LEN: usize = 54;
/// How long a rendezvous vouches for the peer's hash, and how long its IP may dial us
/// (eMuleAI keeps retrying for minutes).
const VOUCHED: Duration = Duration::from_secs(30);
const ADMITTED: Duration = Duration::from_secs(180);
const MAX_CONNECTIONS: usize = 256;
const HOLD: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Table {
    our_ip: Option<Ipv4Addr>,
    our_ip6: Option<Ipv6Addr>,
    obfuscate: bool,
    /// IPs a rendezvous named, with the peer hash it vouched for.
    expected: HashMap<IpAddr, (Md4Hash, Instant)>,
    /// Endpoints we obfuscate our datagrams to, with the peer's hash.
    keys: HashMap<SocketAddr, (Md4Hash, Instant)>,
    /// CAPS answered, by IP (one every 3 s).
    acked: HashMap<IpAddr, Instant>,
    /// Hole-punch infos seen, by peer hash (repeats within 10 s are dropped).
    seen: HashMap<Md4Hash, Instant>,
    /// Infos we did not ask for in the last minute.
    unsolicited: VecDeque<Instant>,
    /// Our CAPS waiting for an answer, by IP.
    caps_wait: HashMap<IpAddr, oneshot::Sender<u8>>,
    /// Rendezvous waiting for the peer's punch, by peer hash.
    waiting: HashMap<Md4Hash, Waiting>,
    /// When something last came from an IP: it ends the punch schedules toward it.
    heard: HashMap<IpAddr, Instant>,
    /// Punch schedules running, by endpoint, with their generation.
    schedules: HashMap<SocketAddr, u64>,
    /// Port sweeps: one per address every 5 minutes, ten a minute in all.
    sweeps: HashMap<IpAddr, Instant>,
    sweep_log: VecDeque<Instant>,
    /// Failure frames sent, by address (one every 3 s).
    failed_sent: HashMap<IpAddr, Instant>,
    /// Ports earlier Kad records of a source named at its address: first sweep steps.
    known: HashMap<IpAddr, Vec<u16>>,
    /// The last dial datagram to a schedule's endpoint: no punch to another port of that
    /// address for 1 s, so the port it went to stays the open one for the answer.
    holds: HashMap<IpAddr, (SocketAddr, Instant)>,
}

/// A rendezvous waiting for the peer: its IP, and for a Kad buddy rendezvous the buddy we
/// asked, the buddy ID and the file, which a hint or a failure frame from it must name.
struct Waiting {
    /// The target's address, and those of its former endpoints.
    ips: Vec<IpAddr>,
    buddy: Option<(SocketAddrV4, [u8; 16], Md4Hash)>,
    tx: mpsc::UnboundedSender<Heard>,
}

enum Heard {
    Punch(SocketAddr),
    Hint(SocketAddrV4),
    Failed,
}

impl Table {
    fn heard(&mut self, ip: IpAddr) {
        let now = Instant::now();
        self.heard
            .retain(|_, at| now.duration_since(*at) < Duration::from_secs(60));
        self.heard.insert(ip, now);
    }

    /// A dial datagram goes to `to`: hold the schedules at its address on that port.
    fn hold(&mut self, to: SocketAddr) {
        let named = self.schedules.contains_key(&to)
            || self
                .known
                .get(&to.ip())
                .is_some_and(|p| p.contains(&to.port()));
        if named {
            self.holds.retain(|_, (_, at)| at.elapsed() < HOLD);
            self.holds.insert(to.ip(), (to, Instant::now()));
        }
    }

    /// A punch to `a` would close the port a dial holds open.
    fn held_elsewhere(&self, a: SocketAddr) -> bool {
        self.holds
            .get(&a.ip())
            .is_some_and(|(p, at)| *p != a && at.elapsed() < HOLD)
    }

    /// Spends the sweep budget for `ip`, if it has any left.
    fn take_sweep(&mut self, ip: IpAddr) -> bool {
        let now = Instant::now();
        self.sweeps
            .retain(|_, at| now.duration_since(*at) < Duration::from_secs(300));
        while self
            .sweep_log
            .front()
            .is_some_and(|at| now.duration_since(*at) >= Duration::from_secs(60))
        {
            self.sweep_log.pop_front();
        }
        if self.sweeps.contains_key(&ip) || self.sweep_log.len() >= 10 {
            return false;
        }
        self.sweeps.insert(ip, now);
        self.sweep_log.push_back(now);
        true
    }

    fn admitted(&self, ip: IpAddr, within: Duration) -> Option<Md4Hash> {
        self.expected
            .get(&ip)
            .filter(|(_, t)| t.elapsed() < within)
            .map(|(h, _)| *h)
    }

    /// The hash an admitted peer must prove, when one is known.
    fn vouched(&self, ip: IpAddr) -> Option<Md4Hash> {
        self.admitted(ip, VOUCHED)
            .filter(|h| *h != Md4Hash::default())
    }

    /// Wraps a frame for `to`: obfuscated with the peer's hash when we can.
    fn wrap(&self, frame: Vec<u8>, to: SocketAddr, peer: Option<&Md4Hash>) -> Vec<u8> {
        let peer = peer.or(self.keys.get(&to).map(|(h, _)| h));
        let ours = match to {
            SocketAddr::V4(_) => self.our_ip.map(IpAddr::V4),
            SocketAddr::V6(_) => self.our_ip6.map(IpAddr::V6),
        };
        match (self.obfuscate, ours, peer) {
            (true, Some(ip), Some(h)) => {
                let [m, r1, r2] = util::random_bytes();
                crypt::encrypt_ed2k_udp(&frame, h, ip, m, u16::from_le_bytes([r1, r2]))
            }
            _ => frame,
        }
    }
}

type Accepted = (SocketAddr, DuplexStream);

/// A uTP stream's inbox and where its packets go (moved when the peer's NAT remaps).
struct UtpLink {
    tx: mpsc::Sender<utp::Inbound>,
    to: Arc<Mutex<SocketAddrV4>>,
}

/// The QUIC endpoint and uTP streams that ride on the client UDP socket.
pub struct Natt {
    pub endpoint: quinn::Endpoint,
    client: quinn::ClientConfig,
    table: Arc<Mutex<Table>>,
    inbox: mpsc::Sender<(SocketAddr, Vec<u8>)>,
    sock: Arc<UdpSocket>,
    /// The client UDP socket on IPv6, when there is one: QUIC NAT-T rides it too.
    sock6: Option<Arc<UdpSocket>>,
    own: Md4Hash,
    /// uTP streams by peer endpoint and the id their packets carry to us.
    utp: Mutex<HashMap<(SocketAddr, u16), UtpLink>>,
    utp_in: mpsc::Sender<Accepted>,
    utp_accept: Mutex<Option<mpsc::Receiver<Accepted>>>,
}

impl Natt {
    pub fn new(
        sock: Arc<UdpSocket>,
        sock6: Option<Arc<UdpSocket>>,
        own: Md4Hash,
        obfuscate: bool,
    ) -> io::Result<Self> {
        let table = Arc::new(Mutex::new(Table {
            obfuscate,
            ..Table::default()
        }));
        let (inbox, rx) = mpsc::channel(1024);
        let (utp_in, utp_accept) = mpsc::channel(16);
        let socket = Arc::new(Socket {
            sock: sock.clone(),
            sock6: sock6.clone(),
            table: table.clone(),
            rx: Mutex::new(rx),
        });
        let mut ep = quinn::EndpointConfig::default();
        ep.max_udp_payload_size(MAX_QUIC)
            .map_err(io::Error::other)?;
        let endpoint = quinn::Endpoint::new_with_abstract_socket(
            ep,
            Some(server_config()?),
            socket,
            Arc::new(quinn::TokioRuntime),
        )?;
        Ok(Self {
            endpoint,
            client: client_config()?,
            table,
            inbox,
            sock,
            sock6,
            own,
            utp: Mutex::new(HashMap::new()),
            utp_in,
            utp_accept: Mutex::new(Some(utp_accept)),
        })
    }

    fn table(&self) -> std::sync::MutexGuard<'_, Table> {
        self.table.lock().expect("natt table")
    }

    pub fn set_our_ip(&self, ip: Ipv4Addr) {
        self.table().our_ip = Some(ip);
    }

    pub fn set_our_ip6(&self, ip: Option<Ipv6Addr>) {
        self.table().our_ip6 = ip;
    }

    /// A rendezvous named `ip` as the peer with `hash`: take its dial, and obfuscate to it.
    pub fn expect(&self, ip: impl Into<IpAddr>, hash: Md4Hash) {
        let mut t = self.table();
        t.expected.retain(|_, (_, at)| at.elapsed() < ADMITTED);
        t.expected.insert(ip.into(), (hash, Instant::now()));
    }

    /// `a` is our own client UDP socket: the same port at a loopback address or ours.
    fn is_self(&self, a: SocketAddr) -> bool {
        let Some(port) = self
            .sock_for(&a)
            .and_then(|s| s.local_addr().ok())
            .map(|l| l.port())
        else {
            return false;
        };
        let t = self.table();
        a.port() == port
            && (a.ip().is_loopback()
                || Some(a.ip()) == t.our_ip.map(IpAddr::V4)
                || Some(a.ip()) == t.our_ip6.map(IpAddr::V6))
    }

    /// The socket for `to`'s address family.
    fn sock_for(&self, to: &SocketAddr) -> Option<&UdpSocket> {
        match to {
            SocketAddr::V4(_) => Some(&self.sock),
            SocketAddr::V6(_) => self.sock6.as_deref(),
        }
    }

    /// Handles a NAT-T frame (`raw` starts with [`PROTO`], already de-obfuscated).
    /// uTP and failure frames come over IPv4 only; QUIC and CAPS over either.
    pub fn receive(&self, from: SocketAddr, raw: &[u8]) {
        let v4 = match from {
            SocketAddr::V4(a) => Some(a),
            SocketAddr::V6(_) => None,
        };
        match (raw.get(1), v4) {
            (Some(&QUIC), _) if raw.len() > 2 => {
                self.learn_key(from);
                let _ = self.inbox.try_send((from, raw[2..].to_vec()));
            }
            (Some(&UTP), Some(v4)) if raw.len() > 2 => {
                self.learn_key(from);
                self.utp_receive(v4, &raw[2..]);
            }
            (Some(&CAPS), _) => self.answer_caps(from, &raw[2..]),
            (Some(&CAPS_ACK), _) => self.on_caps_ack(from, &raw[2..]),
            (Some(&FAILED), Some(v4)) => self.on_failed(v4, &raw[2..]),
            (Some(&HANDOFF), None) => self.on_handoff(from, &raw[2..]),
            _ => {}
        }
    }

    /// Obfuscates to an expected peer at whatever port its NAT shows (the server may
    /// have seen another).
    fn learn_key(&self, from: SocketAddr) {
        let mut t = self.table();
        if let Some(h) = t.admitted(from.ip(), ADMITTED) {
            t.heard(from.ip());
            t.keys.retain(|_, (_, at)| at.elapsed() < ADMITTED);
            t.keys.entry(from).or_insert((h, Instant::now()));
        }
    }

    /// Routes a uTP packet to its stream, or opens one for a SYN from an expected peer.
    /// Anything else gets no answer: a reset would make eMuleAI dial again at once.
    fn utp_receive(&self, from: SocketAddrV4, d: &[u8]) {
        let Some((h, at)) = utp::Header::parse(d) else {
            return;
        };
        let id = utp::local_id(&h);
        let key = (SocketAddr::V4(from), id);
        let mut conns = self.utp.lock().expect("utp streams");
        let admitted = self
            .table()
            .admitted((*from.ip()).into(), ADMITTED)
            .is_some();
        // The peer's NAT showed another port than the one we met it at: follow it.
        if !conns.contains_key(&key) && h.ty != utp::ST_SYN && admitted {
            let moved = conns
                .keys()
                .find(|(a, i)| *i == id && a.ip() == IpAddr::V4(*from.ip()))
                .copied();
            if let Some(old) = moved.and_then(|k| conns.remove(&k)) {
                tracing::debug!("NAT-T: uTP stream moved to {from}");
                *old.to.lock().expect("utp peer") = from;
                conns.insert(key, old);
            }
        }
        if let Some(link) = conns.get(&key) {
            if link.tx.try_send((h, d[at..].to_vec())).is_err() && link.tx.is_closed() {
                conns.remove(&key);
            }
            return;
        }
        if h.ty != utp::ST_SYN || !admitted {
            return;
        }
        conns.retain(|_, l| !l.tx.is_closed());
        if conns.len() >= MAX_CONNECTIONS {
            return;
        }
        let (tx, rx) = mpsc::channel(512);
        let to = Arc::new(Mutex::new(from));
        conns.insert(key, UtpLink { tx, to: to.clone() });
        let stream = utp::accept(self.utp_out(to), h, rx);
        let _ = self.utp_in.try_send((from.into(), stream));
    }

    /// Sends uTP packets to `to`, framed and obfuscated like every NAT-T datagram.
    fn utp_out(&self, to: Arc<Mutex<SocketAddrV4>>) -> utp::Out {
        let (sock, table) = (self.sock.clone(), self.table.clone());
        Arc::new(move |p: Vec<u8>| {
            let to = *to.lock().expect("utp peer");
            let mut frame = Vec::with_capacity(p.len() + 2);
            frame.extend_from_slice(&[PROTO, UTP]);
            frame.extend_from_slice(&p);
            let bytes = {
                let mut t = table.lock().expect("natt table");
                t.hold(to.into());
                t.wrap(frame, to.into(), None)
            };
            // A full socket buffer drops the packet; uTP sends it again.
            let _ = sock.try_send_to(&bytes, to.into());
        })
    }

    /// Dials `to` over uTP.
    pub async fn connect_utp(&self, to: SocketAddrV4, peer: Md4Hash) -> io::Result<DuplexStream> {
        if peer != Md4Hash::default() {
            self.table().keys.insert(to.into(), (peer, Instant::now()));
        }
        let id = util::random_u32() as u16;
        let (tx, rx) = mpsc::channel(512);
        let dest = Arc::new(Mutex::new(to));
        self.utp.lock().expect("utp streams").insert(
            (to.into(), id),
            UtpLink {
                tx,
                to: dest.clone(),
            },
        );
        utp::connect(self.utp_out(dest), id, rx).await
    }

    /// Asks `to` which transports it serves: up to three CAPS, 500 ms apart, and 1.5 s
    /// for the answer's options.
    async fn probe(&self, to: SocketAddr, peer: Md4Hash) -> Option<u8> {
        let sock = self.sock_for(&to)?;
        let (tx, rx) = oneshot::channel();
        self.table().caps_wait.insert(to.ip(), tx);
        let caps = Caps {
            options: TRANSPORTS,
            sender: self.own,
            peer,
            file: Md4Hash::default(),
        };
        let mut frame = vec![PROTO, CAPS];
        frame.extend_from_slice(&caps.encode());
        let send = async {
            for _ in 0..3 {
                let bytes = {
                    let mut t = self.table();
                    t.hold(to);
                    t.wrap(frame.clone(), to, Some(&peer))
                };
                let _ = sock.send_to(&bytes, to).await;
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            std::future::pending::<()>().await;
        };
        let answer = tokio::select! {
            r = rx => r.ok(),
            _ = send => None,
            _ = tokio::time::sleep(Duration::from_millis(1500)) => None,
        };
        self.table().caps_wait.remove(&to.ip());
        answer
    }

    fn on_caps_ack(&self, from: SocketAddr, p: &[u8]) {
        let Some(caps) = Caps::decode(p) else { return };
        if caps.sender == Md4Hash::default() || caps.options == 0 || caps.peer != self.own {
            return;
        }
        if let Some(tx) = self.table().caps_wait.remove(&from.ip()) {
            let _ = tx.send(caps.options);
        }
    }

    /// A peer's `OP_HOLEPUNCH` reached us: our punches toward it stop, and a rendezvous
    /// waiting for it dials where it came from (a swept port, maybe).
    pub fn punched(&self, from: SocketAddr) {
        if self.is_self(from) {
            return; // our own sweep came back to us
        }
        let mut t = self.table();
        t.heard(from.ip());
        for w in t.waiting.values().filter(|w| w.ips.contains(&from.ip())) {
            let _ = w.tx.send(Heard::Punch(from));
        }
    }

    /// A source we asked through its buddy hands us its IPv6: dial QUIC where the frame
    /// came from (its firewall is open toward us now).
    fn on_handoff(&self, from: SocketAddr, p: &[u8]) {
        if p.len() < 25 || p[0] != 1 || p[1] & 0x01 == 0 || p[22] & OPT_QUIC == 0 {
            return;
        }
        let peer = Md4Hash(p[6..22].try_into().expect("16 bytes"));
        let mut t = self.table();
        if let Some(w) = t.waiting.get(&peer) {
            let _ = w.tx.send(Heard::Punch(from));
            t.expected.insert(from.ip(), (peer, Instant::now()));
            t.heard(from.ip());
        }
    }

    /// A failure frame from the buddy we asked, or from the peer itself: stop waiting,
    /// unless it only says "later".
    fn on_failed(&self, from: SocketAddrV4, p: &[u8]) {
        let Some(id) = p.get(..16).filter(|id| **id != [0; 16]) else {
            return;
        };
        if p[16..].first().is_none_or(|r| *r == FAIL_LATER) {
            return;
        }
        let t = self.table();
        for (peer, w) in &t.waiting {
            let by_buddy = w.buddy.is_some_and(|(b, bid, _)| b == from && bid == id);
            let by_peer = w.ips.contains(&IpAddr::V4(*from.ip())) && peer.0 == id;
            if by_buddy || by_peer {
                tracing::debug!("NAT-T: {from} says the rendezvous with {peer} fails");
                let _ = w.tx.send(Heard::Failed);
            }
        }
    }

    /// Tells `to` that its NAT-T request will not be served, at most once every 3 s.
    fn send_failure(&self, to: SocketAddrV4, id: &[u8; 16], reason: u8, key: Option<&Md4Hash>) {
        let bytes = {
            let mut t = self.table();
            let now = Instant::now();
            t.failed_sent
                .retain(|_, at| now.duration_since(*at) < Duration::from_secs(3));
            if t.failed_sent.insert((*to.ip()).into(), now).is_some() {
                return;
            }
            t.wrap(failure_frame(id, reason), to.into(), key)
        };
        let _ = self.sock.try_send_to(&bytes, to.into());
    }

    /// Answers a capability request from a peer a rendezvous announced: we serve QUIC.
    fn answer_caps(&self, from: SocketAddr, p: &[u8]) {
        let Some(caps) = Caps::decode(p) else { return };
        if caps.peer != Md4Hash::default() && caps.peer != self.own {
            return;
        }
        let bytes = {
            let mut t = self.table();
            if t.admitted(from.ip(), VOUCHED).is_none() {
                return;
            }
            t.acked
                .retain(|_, at| at.elapsed() < Duration::from_secs(3));
            if t.acked.len() >= 256 || t.acked.insert(from.ip(), Instant::now()).is_some() {
                return;
            }
            let ack = Caps {
                options: TRANSPORTS,
                sender: self.own,
                peer: caps.sender,
                file: caps.file,
            };
            let mut frame = vec![PROTO, CAPS_ACK];
            frame.extend_from_slice(&ack.encode());
            t.wrap(frame, from, Some(&caps.sender))
        };
        if let Some(sock) = self.sock_for(&from) {
            let _ = sock.try_send_to(&bytes, from);
        }
    }

    /// Punches our NAT toward `to`: every 100 ms for half a second, so the peer's first
    /// punch finds the mapping open. With `sweep`, and nothing heard from the peer by
    /// then, one port of `to ± 16` per 175 ms step after it (nearest first, the given
    /// endpoint punched before each), for NATs that map the peer a few ports away. The
    /// last punch goes to the given endpoint again. A new schedule for the same endpoint
    /// replaces this one; anything from the peer's address ends it.
    // shortcut: no 1 s hold of the sweep while a dial packet goes out; add it if a NAT
    // that keeps only the last port sent to drops our dials.
    pub fn punch(&self, to: impl Into<SocketAddr>, peer: Md4Hash, obfuscated: bool, sweep: bool) {
        let to: SocketAddr = to.into();
        let Some(sock) = self.sock_for(&to).map(|_| match to {
            SocketAddr::V4(_) => self.sock.clone(),
            SocketAddr::V6(_) => self.sock6.clone().expect("checked"),
        }) else {
            return;
        };
        // IPv6 has no NAT to remap ports: only its firewall to open.
        let sweep = sweep && to.is_ipv4();
        let plain = Packet::new(proto::EMULE, emule_udp::HOLEPUNCH, Vec::new()).encode_udp();
        let (bytes, generation) = {
            let mut t = self.table();
            let g = t.schedules.get(&to).map_or(0, |g| g + 1);
            t.schedules.insert(to, g);
            (t.wrap(plain, to, obfuscated.then_some(&peer)), g)
        };
        let table = self.table.clone();
        let own = SocketAddr::new(to.ip(), sock.local_addr().map_or(0, |l| l.port()));
        let skip_own = self.is_self(own);
        let started = Instant::now();
        tokio::spawn(async move {
            let stop = || {
                let t = table.lock().expect("natt table");
                t.schedules.get(&to) != Some(&generation)
                    || t.heard.get(&to.ip()).is_some_and(|at| *at > started)
            };
            // False when a dial holds another port of the address open.
            let send = |a: SocketAddr| {
                if table.lock().expect("natt table").held_elsewhere(a) {
                    return false;
                }
                let _ = sock.try_send_to(&bytes, a);
                true
            };
            let mut ended = false;
            for _ in 0..5 {
                if stop() {
                    ended = true;
                    break;
                }
                send(to);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            // Ports earlier records named come first and cost no sweep budget.
            let mut steps: Vec<u16> = match (ended, to) {
                (false, SocketAddr::V4(_)) => {
                    let t = table.lock().expect("natt table");
                    t.known.get(&to.ip()).cloned().unwrap_or_default()
                }
                _ => Vec::new(),
            };
            let swept = !ended && sweep && table.lock().expect("natt table").take_sweep(to.ip());
            if swept {
                tracing::debug!("NAT-T: sweeping the ports around {to}");
                steps.extend(swept_ports(to.port()));
            }
            let mut seen = std::collections::HashSet::from([to.port()]);
            steps.retain(|p| seen.insert(*p) && !(skip_own && *p == own.port()));
            let mut i = 0;
            // A dial that keeps holding the address ends the schedule after 30 s.
            while i < steps.len() && !stop() && started.elapsed() < Duration::from_secs(30) {
                send(to);
                if send(SocketAddr::new(to.ip(), steps[i])) {
                    i += 1;
                }
                tokio::time::sleep(Duration::from_millis(175)).await;
            }
            if !steps.is_empty() {
                send(to);
            }
            let mut t = table.lock().expect("natt table");
            if t.schedules.get(&to) == Some(&generation) {
                t.schedules.remove(&to);
            }
        });
    }

    /// One punch to `to`, holding its address on that port as a dial datagram does.
    fn nudge(&self, to: SocketAddrV4, peer: Md4Hash, crypt: bool) {
        let plain = Packet::new(proto::EMULE, emule_udp::HOLEPUNCH, Vec::new()).encode_udp();
        let bytes = {
            let mut t = self.table();
            t.hold(to.into());
            t.wrap(plain, to.into(), crypt.then_some(&peer))
        };
        let _ = self.sock.try_send_to(&bytes, to.into());
    }

    /// Takes a hole-punch info unless it repeats one from the last 10 s, or it is one
    /// more of more than 20 a minute that we did not ask for.
    fn admit_info(&self, hash: &Md4Hash, asked: bool) -> bool {
        let mut t = self.table();
        let now = Instant::now();
        t.seen
            .retain(|_, at| at.elapsed() < Duration::from_secs(10));
        if t.seen.insert(*hash, now).is_some() {
            return false;
        }
        if !asked {
            while t
                .unsolicited
                .front()
                .is_some_and(|at| at.elapsed() > Duration::from_secs(60))
            {
                t.unsolicited.pop_front();
            }
            if t.unsolicited.len() >= 20 {
                return false;
            }
            t.unsolicited.push_back(now);
        }
        true
    }

    /// Dials `to` and opens the eD2K stream to the peer with hash `peer`.
    pub async fn connect(&self, to: SocketAddr, peer: Md4Hash) -> io::Result<Link> {
        self.table().keys.insert(to, (peer, Instant::now()));
        let c = self
            .endpoint
            .connect_with(self.client.clone(), to, "amule")
            .map_err(io::Error::other)?;
        let conn = timeout(Duration::from_secs(10), c)
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "QUIC handshake"))?
            .map_err(io::Error::other)?;
        streams(conn, &self.own, Some(peer)).await
    }

    /// Completes an inbound connection: TLS handshake and the peer's proof.
    async fn accept(&self, inc: quinn::Incoming, peer: Option<Md4Hash>) -> io::Result<Link> {
        let conn = timeout(Duration::from_secs(10), inc)
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "QUIC handshake"))?
            .map_err(io::Error::other)?;
        streams(conn, &self.own, peer).await
    }
}

/// A QUIC connection carrying one eD2K session: our stream out, the peer's in.
pub struct Link {
    pub conn: quinn::Connection,
    pub send: quinn::SendStream,
    pub recv: quinn::RecvStream,
}

/// Each side opens a stream, writes its proof and then eD2K packets, and reads the first
/// stream the peer opens (or the peer's answer on its own, as some clients send it).
async fn streams(
    conn: quinn::Connection,
    own: &Md4Hash,
    peer: Option<Md4Hash>,
) -> io::Result<Link> {
    let res = timeout(Duration::from_secs(20), async {
        let (mut send, mut ours) = conn.open_bi().await.map_err(io::Error::other)?;
        send.write_all(&proof(own, peer.as_ref()))
            .await
            .map_err(io::Error::other)?;
        let theirs = async {
            let (_, mut r) = conn.accept_bi().await.map_err(io::Error::other)?;
            let mut b = [0u8; PROOF_LEN];
            r.read_exact(&mut b).await.map_err(io::Error::other)?;
            io::Result::Ok((r, b))
        };
        let answer = async move {
            let mut b = [0u8; PROOF_LEN];
            match ours.read_exact(&mut b).await {
                Ok(()) => (ours, b),
                Err(_) => std::future::pending().await,
            }
        };
        let (recv, b) = tokio::select! {
            r = theirs => r?,
            r = answer => r,
        };
        check_proof(&b, own, peer.as_ref())?;
        io::Result::Ok((send, recv))
    })
    .await;
    match res {
        Ok(Ok((send, recv))) => Ok(Link { conn, send, recv }),
        Ok(Err(err)) => Err(err),
        Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, "no NAT-T proof")),
    }
}

/// `EAQN1`: who we are and whom we expect.
fn proof(own: &Md4Hash, peer: Option<&Md4Hash>) -> [u8; PROOF_LEN] {
    let mut b = [0u8; PROOF_LEN];
    b[..5].copy_from_slice(b"EAQN1");
    b[5..21].copy_from_slice(&own.0);
    if let Some(p) = peer {
        b[21..].copy_from_slice(&p.0);
    }
    b
}

fn check_proof(b: &[u8; PROOF_LEN], own: &Md4Hash, peer: Option<&Md4Hash>) -> io::Result<()> {
    let sender = &b[5..21];
    let target = &b[21..];
    let ok = &b[..5] == b"EAQN1"
        && (target == own.0 || target == [0; 16])
        && peer.is_none_or(|p| p.0 == sender);
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bad NAT-T proof",
        ))
    }
}

/// The `EAQC` capability frame (CAPS and CAPS_ACK).
struct Caps {
    options: u8,
    sender: Md4Hash,
    peer: Md4Hash,
    file: Md4Hash,
}

impl Caps {
    fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < CAPS_LEN || &p[..4] != b"EAQC" || p[4] != 1 {
            return None;
        }
        let h = |at: usize| Md4Hash(p[at..at + 16].try_into().expect("16 bytes"));
        Some(Self {
            options: p[5],
            sender: h(6),
            peer: h(22),
            file: h(38),
        })
    }

    fn encode(&self) -> [u8; CAPS_LEN] {
        let mut b = [0u8; CAPS_LEN];
        b[..4].copy_from_slice(b"EAQC");
        b[4] = 1;
        b[5] = self.options;
        b[6..22].copy_from_slice(&self.sender.0);
        b[22..38].copy_from_slice(&self.peer.0);
        b[38..].copy_from_slice(&self.file.0);
        b
    }
}

/// A hole-punch info from our server: expect the peer, punch, and dial it when we asked.
pub fn on_info(e: &Engine, h: HolePunch) {
    let Some(n) = e.natt.get() else { return };
    let ip = h.ip;
    if !usable(e, ip) || h.udp_port == 0 {
        return;
    }
    let asked = h
        .peer_id
        .is_some_and(|id| e.state().punches.remove(&id).is_some());
    if !n.admit_info(&h.user_hash, asked) {
        return;
    }
    if let Some((own, _)) = h.own {
        n.set_our_ip(own);
        e.state().natt_ip = Some(own);
    }
    rendezvous(
        e,
        SocketAddrV4::new(ip, h.udp_port),
        h.user_hash,
        h.crypt & 1 != 0,
        asked,
    );
}

/// A peer address a rendezvous may name: public, and neither banned nor filtered.
pub(crate) fn usable(e: &Engine, ip: Ipv4Addr) -> bool {
    let odd = ip.is_unspecified()
        || (ip.is_loopback() && !cfg!(test))
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast();
    !odd && !e.state().blocked(ip)
}

/// `OP_REASKCALLBACKUDP` with `OP_RENDEZVOUS`, to a firewalled source's Kad buddy:
/// `<buddy id 16><zero 16><A0><our hash 16><options 1><file 16><our ip 4><udp port 2><hint 1>`.
/// The options name our transports and ask the buddy for an endpoint hint.
pub fn rendezvous_request(e: &Engine, buddy_id: &[u8; 16], file: &Md4Hash) -> Packet {
    let (crypt, ip) = {
        let c = e.cfg().obfuscation;
        (if c { 0b011 } else { 0 }, e.state().public_ip())
    };
    let mut p = Vec::with_capacity(32 + 41);
    p.extend_from_slice(buddy_id);
    p.extend_from_slice(&[0; 16]);
    p.push(RENDEZVOUS);
    p.extend_from_slice(&e.user_hash.0);
    p.push(crypt | TRANSPORTS | HINT_BIT);
    p.extend_from_slice(&file.0);
    p.extend_from_slice(&ip.unwrap_or(Ipv4Addr::UNSPECIFIED).octets());
    p.extend_from_slice(&e.udp_port.to_le_bytes());
    p.push(2); // we prefer QUIC
    // Our IPv6 endpoint: the source may hand us its own there, for a QUIC dial.
    if let Some((ip6, port)) = our_udp6(e) {
        p.extend_from_slice(&[EXT_UDP6, 18]);
        p.extend_from_slice(&ip6.octets());
        p.extend_from_slice(&port.to_le_bytes());
    }
    Packet::new(proto::EMULE, emule_udp::REASKCALLBACKUDP, p)
}

/// Our global IPv6 and the port of the IPv6 client UDP socket, when NAT-T can use them.
fn our_udp6(e: &Engine) -> Option<(Ipv6Addr, u16)> {
    let port = e.natt.get()?.sock6.as_ref()?.local_addr().ok()?.port();
    Some((e.state().ipv6.local?, port))
}

/// The first `EXT_UDP6` element of a rendezvous extension block, if it is usable.
fn ext_udp6(mut b: &[u8]) -> Option<SocketAddrV6> {
    let mut found = None;
    while !b.is_empty() {
        let (&[ty, len], rest) = b.split_first_chunk::<2>()?;
        let value = rest.get(..len as usize)?;
        if ty == EXT_UDP6 && value.len() >= 18 && found.is_none() {
            let ip = Ipv6Addr::from(<[u8; 16]>::try_from(&value[..16]).expect("16 bytes"));
            let port = u16::from_le_bytes([value[16], value[17]]);
            if port != 0 && openmule_proto::msg::is_global_v6(&ip) {
                found = Some(SocketAddrV6::new(ip, port, 0, 0));
            }
        }
        b = &rest[len as usize..];
    }
    found
}

/// The `0xB2 11` frame: `<version 1><flags 1><client id 4><our hash 16><options 1>
/// <tcp port 2><our ipv6 16>`; the flags say caps, answer, and that the IPv6 is there.
fn handoff_frame(e: &Engine, ip6: Ipv6Addr) -> Vec<u8> {
    let id = e.state().our_id();
    let mut f = vec![PROTO, HANDOFF, 1, 0x04 | 0x02 | 0x01];
    f.extend_from_slice(&id.to_le_bytes());
    f.extend_from_slice(&e.user_hash.0);
    f.push(OPT_QUIC);
    f.extend_from_slice(&e.tcp_port.to_le_bytes());
    f.extend_from_slice(&ip6.octets());
    f
}

/// Served side of an IPv6 handoff: expect and punch the requester's IPv6 endpoint, and
/// send it our handoff frame every 2 s until it answers or 30 s pass. It dials QUIC.
fn hand_off(e: &Engine, to: SocketAddrV6, peer: Md4Hash, crypt: bool) {
    let (Some(n), Some((ip6, _))) = (e.natt.get(), our_udp6(e)) else {
        return;
    };
    let to = SocketAddr::V6(to);
    if e.state().blocked_addr(&to) {
        return;
    }
    tracing::debug!("NAT-T: handing {to} our IPv6");
    n.expect(to.ip(), peer);
    n.punch(to, peer, crypt, false);
    let frame = handoff_frame(e, ip6);
    let e = e.clone();
    tokio::spawn(async move {
        let started = Instant::now();
        while started.elapsed() < VOUCHED {
            let Some(n) = e.natt.get() else { return };
            let bytes = {
                let t = n.table();
                if t.heard.get(&to.ip()).is_some_and(|at| *at > started) {
                    return;
                }
                t.wrap(frame.clone(), to, crypt.then_some(&peer))
            };
            if let Some(sock) = n.sock_for(&to) {
                let _ = sock.try_send_to(&bytes, to);
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

/// The `0xB2 04` frame: `<id 16><reason 1>`.
pub fn failure_frame(id: &[u8; 16], reason: u8) -> Vec<u8> {
    let mut f = vec![PROTO, FAILED];
    f.extend_from_slice(id);
    f.push(reason);
    f
}

/// The ports a sweep tries around `given`, nearest first, within 1024–65535.
fn swept_ports(given: u16) -> Vec<u16> {
    (1..=16i32)
        .flat_map(|d| [i32::from(given) + d, i32::from(given) - d])
        .filter(|p| (1024..=65535).contains(p))
        .map(|p| p as u16)
        .collect()
}

/// How a rendezvous we started asks the peer to punch back.
pub(crate) struct Ask {
    /// Where the request goes and its bytes (sent up to `tries` times, `every` apart).
    pub to: SocketAddr,
    pub bytes: Vec<u8>,
    pub tries: u32,
    pub every: Duration,
    /// For a Kad buddy rendezvous: the buddy, its ID and the file.
    pub buddy: Option<(SocketAddrV4, [u8; 16], Md4Hash)>,
}

/// Asks firewalled source `peer` (Kad endpoint `target`) through its buddy to punch
/// toward us, punches back, and dials where its punch came from (or where the buddy's
/// hint and the record say it is, after 3 s).
pub(crate) fn kad_rendezvous(
    e: &Engine,
    (buddy, buddy_id): (SocketAddrV4, [u8; 16]),
    target: SocketAddrV4,
    former: &[SocketAddrV4],
    peer: Md4Hash,
    file: Md4Hash,
    crypt: bool,
) {
    // Plain, as any reask through a buddy: the buddy's key is not known.
    let bytes = rendezvous_request(e, &buddy_id, &file).encode_udp();
    tracing::debug!("NAT-T: asking {target} through its Kad buddy {buddy}");
    let ask = Ask {
        to: buddy.into(),
        bytes,
        tries: 3,
        every: Duration::from_secs(5),
        buddy: Some((buddy, buddy_id, file)),
    };
    meet(
        e,
        target,
        former,
        peer,
        crypt,
        Some(ask),
        Duration::from_secs(3),
    );
}

/// Asks a firewalled type 6 source at its Kad endpoint `target` for a NAT-T callback
/// (`OP_DIRECTCALLBACKREQ` with our transports), punches it, and dials where its punch
/// came from, or `target` after 1 s.
pub(crate) fn direct_rendezvous(
    e: &Engine,
    target: SocketAddrV4,
    former: &[SocketAddrV4],
    peer: Md4Hash,
    crypt: bool,
) {
    let p = crate::reask::direct_callback(e, true);
    let bytes = crate::reask::wrap(e, &p, crypt.then_some(&peer), (*target.ip()).into());
    tracing::debug!("NAT-T: asking {target} for a direct NAT-T callback");
    let ask = Ask {
        to: target.into(),
        bytes,
        tries: 3,
        every: Duration::from_secs(2),
        buddy: None,
    };
    meet(
        e,
        target,
        former,
        peer,
        crypt,
        Some(ask),
        Duration::from_secs(1),
    );
}

/// Our Kad buddy forwards a rendezvous (`OP_REASKCALLBACKTCP`): `<requester ip 4><udp
/// port 2>`, 16 zero bytes, then the `OP_RENDEZVOUS` request. We punch; it dials.
pub fn on_forwarded(e: &Engine, p: &[u8]) -> bool {
    let Some(body) = p.get(6..).filter(|b| b.len() >= 50) else {
        return false;
    };
    if body[..16] != [0; 16] || body[16] != RENDEZVOUS {
        return false;
    }
    let Some(n) = e.natt.get() else { return true };
    let ip = Ipv4Addr::new(p[0], p[1], p[2], p[3]);
    let port = u16::from_le_bytes([p[4], p[5]]);
    let hash = Md4Hash(body[17..33].try_into().expect("16 bytes"));
    let options = body[33];
    let hint = body.get(56).copied().unwrap_or(0);
    // With no transport declared there is nothing to meet over.
    let declared = options & TRANSPORTS != 0 || matches!(hint, 1 | 2);
    if !declared || hash == Md4Hash::default() || port == 0 || !usable(e, ip) {
        return true;
    }
    let to = SocketAddrV4::new(ip, port);
    let crypt = options & 1 != 0;
    if n.admit_info(&hash, false) {
        rendezvous(e, to, hash, crypt, false);
        // Our buddy relayed a rendezvous we act on: tell it our NAT's port again.
        let _ = e.kad_tx.send(crate::kad::Cmd::BuddyRefresh);
        if let Some(v6) = body.get(57..).and_then(ext_udp6) {
            hand_off(e, v6, hash, crypt);
        }
    } else {
        n.send_failure(to, &e.user_hash.0, FAIL_LATER, crypt.then_some(&hash));
    }
    true
}

/// A firewalled source of ours (type 6) is asked for a NAT-T callback straight from
/// the requester's endpoint: punch it (no sweep: a forged request should cost little).
pub(crate) fn on_direct(e: &Engine, from: SocketAddrV4, hash: Md4Hash, options: u8) {
    let Some(n) = e.natt.get() else { return };
    if hash == Md4Hash::default() || !usable(e, *from.ip()) {
        return;
    }
    let crypt = options & 1 != 0;
    if !n.admit_info(&hash, false) {
        n.send_failure(from, &e.user_hash.0, FAIL_LATER, crypt.then_some(&hash));
        return;
    }
    tracing::debug!("NAT-T: direct callback request from {from}");
    n.expect(*from.ip(), hash);
    n.punch(from, hash, crypt, false);
}

/// A buddy's `OP_NATT_ENDPOINT_HINT`: `<version 1><target 16><buddy id 16><file 16>
/// <ip 4><udp port 2><options 1>`, where the source it serves is seen from.
pub fn on_hint(e: &Engine, from: SocketAddrV4, p: &[u8]) {
    let Some(n) = e.natt.get() else { return };
    if p.len() != 56 || p[0] != 1 {
        return;
    }
    let target = Md4Hash(p[1..17].try_into().expect("16 bytes"));
    let ip = Ipv4Addr::new(p[49], p[50], p[51], p[52]);
    let port = u16::from_le_bytes([p[53], p[54]]);
    if port == 0 || !usable(e, ip) {
        return;
    }
    let t = n.table();
    let Some(w) = t.waiting.get(&target) else {
        return;
    };
    let named = w
        .buddy
        .is_some_and(|(b, id, file)| b == from && id[..] == p[17..33] && file.0[..] == p[33..49]);
    if named {
        let _ = w.tx.send(Heard::Hint(SocketAddrV4::new(ip, port)));
    }
}

/// Punches a NAT callback's forwarded endpoint and dials it. A forward without the
/// peer's hash gets a plain uTP dial.
pub(crate) fn callback_dial(e: &Engine, to: SocketAddrV4, peer: Option<Md4Hash>, crypt: bool) {
    let Some(n) = e.natt.get() else { return };
    let Some(peer) = peer else {
        let none = Md4Hash::default();
        n.expect(*to.ip(), none);
        n.punch(to, none, false, true);
        let e = e.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            dial(e, to.into(), none).await;
        });
        return;
    };
    meet(e, to, &[], peer, crypt, None, Duration::from_millis(300));
}

/// Meets the peer at `to`: expect it, punch, and dial it when we asked for the punch.
pub(crate) fn rendezvous(e: &Engine, to: SocketAddrV4, peer: Md4Hash, crypt: bool, asked: bool) {
    let Some(n) = e.natt.get() else { return };
    tracing::debug!(
        "NAT-T: punching {to} ({})",
        if asked { "we dial" } else { "it dials" }
    );
    if asked {
        // Let our punches open our NAT before the first Initial leaves.
        meet(e, to, &[], peer, crypt, None, Duration::from_millis(300));
    } else {
        n.expect(*to.ip(), peer);
        n.punch(to, peer, crypt, true);
    }
}

/// The dialling side of a rendezvous: expects and punches `target`, sends the request in
/// `ask`, and dials the peer's first punch at once, wherever it comes from. Without one
/// after `wait`, it dials the hinted endpoint, then `target`, then the endpoints earlier
/// records named (`former`), 5 s apart. It ends on a session with the peer, a failure
/// frame, a punch, or after 45 s.
fn meet(
    e: &Engine,
    target: SocketAddrV4,
    former: &[SocketAddrV4],
    peer: Md4Hash,
    crypt: bool,
    ask: Option<Ask>,
    wait: Duration,
) {
    let Some(n) = e.natt.get() else { return };
    let (tx, mut rx) = mpsc::unbounded_channel();
    let former: Vec<SocketAddrV4> = former.iter().filter(|f| **f != target).copied().collect();
    let mut ips = vec![IpAddr::V4(*target.ip())];
    for f in &former {
        n.expect(*f.ip(), peer);
        ips.push((*f.ip()).into());
    }
    n.expect(*target.ip(), peer);
    let known: Vec<u16> = former
        .iter()
        .filter(|f| f.ip() == target.ip())
        .map(|f| f.port())
        .collect();
    {
        let mut t = n.table();
        t.waiting.insert(
            peer,
            Waiting {
                ips,
                buddy: ask.as_ref().and_then(|a| a.buddy),
                tx: tx.clone(),
            },
        );
        if !known.is_empty() {
            t.known.insert((*target.ip()).into(), known);
        }
    }
    n.punch(target, peer, crypt, true);
    // Former endpoints at another address get schedules of their own.
    for f in former.iter().filter(|f| f.ip() != target.ip()) {
        n.punch(*f, peer, crypt, false);
    }
    let e = e.clone();
    tokio::spawn(async move {
        use tokio::time::{Instant as At, sleep_until};
        let start = At::now();
        let send = |a: &Ask| {
            let _ = e
                .kad_tx
                .send(crate::kad::Cmd::SendUdp(a.to, a.bytes.clone()));
        };
        let mut sent = 0;
        if let Some(a) = &ask {
            send(a);
            sent = 1;
        }
        let mut next_ask = start + ask.as_ref().map_or(Duration::ZERO, |a| a.every);
        let mut fallback: Vec<SocketAddr> = std::iter::once(target)
            .chain(former.iter().copied())
            .map(SocketAddr::V4)
            .collect();
        let mut dialled: Vec<SocketAddr> = Vec::new();
        let mut next_dial = start + wait;
        let mut fell_back = false;
        let end = start + Duration::from_secs(45);
        let dial_at = |to: SocketAddr, dialled: &mut Vec<SocketAddr>| {
            if !dialled.contains(&to) {
                dialled.push(to);
                tokio::spawn(dial(e.clone(), to, peer));
            }
        };
        loop {
            let asking = ask.as_ref().filter(|a| sent < a.tries);
            let undialled = fallback.iter().find(|a| !dialled.contains(a)).copied();
            tokio::select! {
                h = rx.recv() => match h {
                    Some(Heard::Punch(from)) => {
                        tracing::debug!("NAT-T: {from} punched back");
                        dial_at(from, &mut dialled);
                        break;
                    }
                    Some(Heard::Hint(at)) if !fallback.contains(&at.into()) => {
                        tracing::debug!("NAT-T: the buddy says {peer} is at {at}");
                        if let Some(n) = e.natt.get() {
                            n.expect(*at.ip(), peer);
                            n.punch(at, peer, crypt, true);
                        }
                        fallback.insert(0, at.into());
                        if fell_back {
                            dial_at(at.into(), &mut dialled);
                        }
                    }
                    Some(Heard::Hint(_)) => {}
                    Some(Heard::Failed) | None => break,
                },
                _ = sleep_until(next_ask), if asking.is_some() => {
                    if let Some(a) = asking {
                        send(a);
                        // The peer punches again when the buddy forwards this: keep
                        // the record's port open for it.
                        if let Some(n) = e.natt.get() {
                            n.nudge(target, peer, crypt);
                        }
                    }
                    sent += 1;
                    next_ask += ask.as_ref().map_or(Duration::ZERO, |a| a.every);
                }
                _ = sleep_until(next_dial), if undialled.is_some() => {
                    if let Some(to) = undialled {
                        dial_at(to, &mut dialled);
                    }
                    fell_back = true;
                    next_dial += Duration::from_secs(5);
                }
                _ = sleep_until(end) => break,
                _ = tokio::time::sleep(Duration::from_millis(500)) => {
                    if e.state().sessions.values().any(|s| s.user_hash == Some(peer)) {
                        break;
                    }
                }
            }
        }
        if let Some(n) = e.natt.get() {
            let mut t = n.table();
            if t.waiting.get(&peer).is_some_and(|w| w.tx.same_channel(&tx)) {
                t.waiting.remove(&peer);
                t.known.remove(&IpAddr::V4(*target.ip()));
            }
        }
    });
}

/// Dials over the transport the peer's CAPS answer names, the other one if that fails.
/// A peer that does not answer gets uTP first, which every client with NAT-T but
/// emule-qt serves, and QUIC next.
/// IPv6 takes QUIC only.
async fn dial(e: Engine, to: SocketAddr, peer: Md4Hash) {
    let Some(n) = e.natt.get() else { return };
    // Without the peer's hash there is no QUIC proof to check and no key: uTP, plain.
    let order: &[u8] = match (to, peer == Md4Hash::default()) {
        (SocketAddr::V6(_), true) => return,
        (_, true) => &[UTP],
        _ => match (to, n.probe(to, peer).await) {
            (SocketAddr::V6(_), _) => &[QUIC],
            (_, Some(o)) if o & OPT_QUIC != 0 && o & OPT_UTP != 0 => &[QUIC, UTP],
            (_, Some(o)) if o & OPT_QUIC != 0 => &[QUIC],
            (_, Some(_)) => &[UTP],
            (_, None) => &[UTP, QUIC],
        },
    };
    for t in order {
        let res = match (*t, to) {
            (QUIC, _) => match n.connect(to, peer).await {
                Ok(link) => return run(e.clone(), link, true).await,
                Err(err) => err,
            },
            (_, SocketAddr::V4(v4)) => match n.connect_utp(v4, peer).await {
                Ok(s) => return run_utp(e.clone(), s, to, true).await,
                Err(err) => err,
            },
            _ => continue,
        };
        tracing::debug!("NAT-T dial to {to} ({}): {res}", name(*t));
    }
}

fn name(transport: u8) -> &'static str {
    if transport == QUIC { "QUIC" } else { "uTP" }
}

/// Takes QUIC connections from peers a rendezvous announced, after a Retry proves
/// their address, and the uTP streams they open.
pub async fn serve(e: Engine) {
    let Some(n) = e.natt.get() else { return };
    let Some(mut utp_rx) = n.utp_accept.lock().expect("utp accept").take() else {
        return;
    };
    let mut shutdown = e.shutdown.subscribe();
    loop {
        let inc = tokio::select! {
            i = n.endpoint.accept() => match i {
                Some(i) => i,
                None => return,
            },
            Some((from, s)) = utp_rx.recv() => {
                tokio::spawn(run_utp(e.clone(), s, from, false));
                continue;
            }
            _ = shutdown.changed() => {
                n.endpoint.close(0u32.into(), b"");
                return;
            }
        };
        let from = unmapped(inc.remote_address());
        let (admitted, peer) = {
            let t = n.table();
            (
                t.admitted(from.ip(), ADMITTED).is_some(),
                t.vouched(from.ip()),
            )
        };
        if !admitted
            || n.endpoint.open_connections() >= MAX_CONNECTIONS
            || e.state().blocked_addr(&from)
        {
            inc.ignore();
            continue;
        }
        if !inc.remote_address_validated() {
            let _ = inc.retry();
            continue;
        }
        let e = e.clone();
        tokio::spawn(async move {
            let Some(n) = e.natt.get() else { return };
            match n.accept(inc, peer).await {
                Ok(link) => run(e, link, false).await,
                Err(err) => tracing::debug!("NAT-T stream from {from}: {err}"),
            }
        });
    }
}

/// A uTP stream carries eD2K packets as TCP would. Its datagrams are obfuscated, so
/// we dial plain; an inbound one may still start the stream obfuscation handshake.
async fn run_utp(e: Engine, s: DuplexStream, addr: SocketAddr, outgoing: bool) {
    tracing::info!("NAT-T: uTP stream with {addr}");
    let (r, w) = tokio::io::split(s);
    let (rd, wr) = if outgoing {
        crate::conn::plain(r, w)
    } else {
        let plain_ok = !e.cfg().require_obfuscation;
        let own = e.user_hash;
        match timeout(
            Duration::from_secs(20),
            crate::conn::accept_io(r, w, &own, plain_ok),
        )
        .await
        {
            Ok(Ok(c)) => c,
            _ => return,
        }
    };
    crate::peer::natt_session(e, addr, rd, wr, outgoing).await;
}

async fn run(e: Engine, link: Link, outgoing: bool) {
    let Link { conn, send, recv } = link;
    let addr = unmapped(conn.remote_address());
    tracing::info!("NAT-T: QUIC stream with {addr}");
    let (rd, wr) = crate::conn::plain(recv, send);
    crate::peer::natt_session(e, addr, rd, wr, outgoing).await;
    // Our side is finished; let the peer read the rest, then close (some never answer).
    let _ = timeout(Duration::from_secs(10), conn.closed()).await;
    conn.close(0u32.into(), b"");
}

fn transport() -> Arc<quinn::TransportConfig> {
    let mut t = quinn::TransportConfig::default();
    t.max_idle_timeout(Some(Duration::from_secs(60).try_into().expect("small")))
        .keep_alive_interval(Some(Duration::from_secs(15)))
        .initial_mtu(1200)
        .min_mtu(1200)
        .mtu_discovery_config(None)
        // A short first RTT resends lost Initials sooner: the first one may hit the
        // peer's NAT before its punch opens it.
        .initial_rtt(Duration::from_millis(100))
        .max_concurrent_bidi_streams(4u32.into())
        .max_concurrent_uni_streams(0u32.into())
        .congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
    Arc::new(t)
}

// Same provider as `http`: ring, already in the build.
#[allow(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn client_config() -> io::Result<quinn::ClientConfig> {
    let p = provider();
    let mut c = rustls::ClientConfig::builder_with_provider(p.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCert(p)))
        .with_no_client_auth();
    c.alpn_protocols = vec![ALPN.to_vec()];
    let q = quinn::crypto::rustls::QuicClientConfig::try_from(c).map_err(io::Error::other)?;
    let mut cfg = quinn::ClientConfig::new(Arc::new(q));
    cfg.transport_config(transport());
    Ok(cfg)
}

fn server_config() -> io::Result<quinn::ServerConfig> {
    // Peers check no certificate: a fresh self-signed one per start will do.
    let ck =
        rcgen::generate_simple_self_signed(vec!["amule".to_owned()]).map_err(io::Error::other)?;
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(ck.signing_key.serialize_der());
    let mut c = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![ck.cert.der().clone()], key.into())
        .map_err(io::Error::other)?;
    c.alpn_protocols = vec![ALPN.to_vec()];
    let q = quinn::crypto::rustls::QuicServerConfig::try_from(c).map_err(io::Error::other)?;
    let mut cfg = quinn::ServerConfig::with_crypto(Arc::new(q));
    cfg.transport_config(transport())
        .retry_token_lifetime(Duration::from_secs(10));
    Ok(cfg)
}

/// NAT-T peers use throwaway certificates: take any, but still check the handshake
/// signature against it.
#[derive(Debug)]
struct AnyCert(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AnyCert {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::PeerIncompatible(
            rustls::PeerIncompatible::Tls12NotOffered,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// The client UDP socket as quinn sees it: QUIC packets go out framed (and obfuscated),
/// and come in through `rx` from the UDP loop that owns the socket's receive side.
struct Socket {
    sock: Arc<UdpSocket>,
    sock6: Option<Arc<UdpSocket>>,
    table: Arc<Mutex<Table>>,
    rx: Mutex<mpsc::Receiver<(SocketAddr, Vec<u8>)>>,
}

impl fmt::Debug for Socket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Socket").finish_non_exhaustive()
    }
}

#[derive(Debug)]
struct Writable(Arc<UdpSocket>);

impl quinn::UdpPoller for Writable {
    fn poll_writable(self: Pin<&mut Self>, cx: &mut Context) -> Poll<io::Result<()>> {
        self.0.poll_send_ready(cx)
    }
}

impl quinn::AsyncUdpSocket for Socket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn quinn::UdpPoller>> {
        Box::pin(Writable(self.sock.clone()))
    }

    fn try_send(&self, t: &Transmit) -> io::Result<()> {
        // With an IPv6 socket quinn speaks IPv6, IPv4 peers mapped.
        let to = unmapped(t.destination);
        let sock = match to {
            SocketAddr::V4(_) => &self.sock,
            SocketAddr::V6(_) => match &self.sock6 {
                Some(s) => s,
                None => return Ok(()),
            },
        };
        let mut frame = Vec::with_capacity(t.contents.len() + 2);
        frame.extend_from_slice(&[PROTO, QUIC]);
        frame.extend_from_slice(t.contents);
        let bytes = {
            let mut t = self.table.lock().expect("natt table");
            t.hold(to);
            t.wrap(frame, to, None)
        };
        // Only "try again" reaches quinn, which ends the connection on any other error:
        // Windows reports an earlier port-unreachable (a swept port) on the next send.
        match sock.try_send_to(&bytes, to) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Err(e),
            _ => Ok(()),
        }
    }

    fn poll_recv(
        &self,
        cx: &mut Context,
        bufs: &mut [io::IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        let mut rx = self.rx.lock().expect("natt inbox");
        match rx.poll_recv(cx) {
            Poll::Ready(Some((from, d))) => {
                let n = d.len().min(bufs[0].len());
                bufs[0][..n].copy_from_slice(&d[..n]);
                let addr = match (from, self.sock6.is_some()) {
                    (SocketAddr::V4(a), true) => {
                        SocketAddr::V6(SocketAddrV6::new(a.ip().to_ipv6_mapped(), a.port(), 0, 0))
                    }
                    _ => from,
                };
                meta[0] = RecvMeta {
                    addr,
                    len: n,
                    stride: n,
                    ..RecvMeta::default()
                };
                Poll::Ready(Ok(1))
            }
            Poll::Ready(None) => Poll::Ready(Err(io::ErrorKind::BrokenPipe.into())),
            Poll::Pending => Poll::Pending,
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        match &self.sock6 {
            Some(s) => s.local_addr(),
            None => self.sock.local_addr(),
        }
    }

    fn may_fragment(&self) -> bool {
        false
    }
}

/// An IPv4 peer as itself, not as the IPv4-mapped IPv6 address quinn may name it by.
fn unmapped(a: SocketAddr) -> SocketAddr {
    match a {
        SocketAddr::V6(v6) => match v6.ip().to_ipv4_mapped() {
            Some(ip) => SocketAddr::new(ip.into(), v6.port()),
            None => a,
        },
        v4 => v4,
    }
}

/// Unwraps what the UDP loop read: a NAT-T frame, plain or obfuscated to us.
pub fn frame(data: &[u8], own: &Md4Hash, from: IpAddr) -> Option<Vec<u8>> {
    if data.first() == Some(&PROTO) {
        return Some(data.to_vec());
    }
    crypt::decrypt_ed2k_udp(data, own, from).filter(|d| d.first() == Some(&PROTO))
}

/// NAT-T tests punch and sweep loopback ports, and every peer there shares one IP: they
/// run one at a time.
#[cfg(test)]
pub(crate) static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a socket the way the Kad loop does and hands NAT-T frames to `n`.
    fn pump(n: Arc<Natt>, sock: Arc<UdpSocket>) {
        tokio::spawn(async move {
            let mut buf = vec![0u8; 2048];
            while let Ok((len, from)) = sock.recv_from(&mut buf).await {
                if let Some(f) = frame(&buf[..len], &n.own, from.ip()) {
                    n.receive(from, &f);
                }
            }
        });
    }

    #[tokio::test]
    async fn quic_stream_between_two_peers() {
        let lo = Ipv4Addr::LOCALHOST;
        let (ha, hb) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        let sa = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let sb = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let a = Arc::new(Natt::new(sa.clone(), None, ha, true).unwrap());
        let b = Arc::new(Natt::new(sb.clone(), None, hb, true).unwrap());
        for n in [&a, &b] {
            n.set_our_ip(lo);
        }
        pump(a.clone(), sa.clone());
        pump(b.clone(), sb.clone());
        b.expect(lo, ha);
        let SocketAddr::V4(to) = sb.local_addr().unwrap() else {
            panic!()
        };
        // B answers a CAPS from an announced peer, obfuscated to A.
        let caps = Caps {
            options: 0x40,
            sender: ha,
            peer: hb,
            file: Md4Hash::default(),
        };
        let mut f = vec![PROTO, CAPS];
        f.extend_from_slice(&caps.encode());
        let raw = a.table().wrap(f, to.into(), Some(&hb));
        sa.send_to(&raw, to).await.unwrap();

        let server = {
            let b = b.clone();
            tokio::spawn(async move {
                loop {
                    let inc = b.endpoint.accept().await.unwrap();
                    if !inc.remote_address_validated() {
                        inc.retry().unwrap();
                        continue;
                    }
                    let mut link = b.accept(inc, Some(ha)).await.unwrap();
                    let mut buf = [0u8; 5];
                    link.recv.read_exact(&mut buf).await.unwrap();
                    link.send.write_all(&buf).await.unwrap();
                    link.send.finish().unwrap();
                    let _ = link.conn.closed().await;
                    return buf;
                }
            })
        };
        let mut link = a.connect(to.into(), hb).await.unwrap();
        link.send.write_all(b"hello").await.unwrap();
        let mut echo = [0u8; 5];
        link.recv.read_exact(&mut echo).await.unwrap();
        assert_eq!(&echo, b"hello");
        link.conn.close(0u32.into(), b"");
        assert_eq!(&server.await.unwrap(), b"hello");
        assert_eq!(b.table().acked.len(), 1);
    }

    #[tokio::test]
    async fn utp_stream_after_a_caps_probe() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let lo = Ipv4Addr::LOCALHOST;
        let (ha, hb) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        let sa = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let sb = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let a = Arc::new(Natt::new(sa.clone(), None, ha, true).unwrap());
        let b = Arc::new(Natt::new(sb.clone(), None, hb, true).unwrap());
        for n in [&a, &b] {
            n.set_our_ip(lo);
        }
        pump(a.clone(), sa.clone());
        pump(b.clone(), sb.clone());
        let SocketAddr::V4(to) = sb.local_addr().unwrap() else {
            panic!()
        };
        // Unannounced, B neither answers the probe nor takes the SYN.
        assert_eq!(a.probe(to.into(), hb).await, None);
        b.expect(lo, ha);
        assert_eq!(a.probe(to.into(), hb).await, Some(TRANSPORTS));
        let mut accept = b.utp_accept.lock().unwrap().take().unwrap();
        let server = tokio::spawn(async move {
            let (_, mut s) = accept.recv().await.unwrap();
            let mut buf = vec![0u8; 100_000];
            s.read_exact(&mut buf).await.unwrap();
            s.write_all(&buf[..5]).await.unwrap();
            buf
        });
        let mut s = a.connect_utp(to, hb).await.unwrap();
        let data: Vec<u8> = (0..100_000u32).map(|i| (i * 7) as u8).collect();
        s.write_all(&data).await.unwrap();
        let mut echo = [0u8; 5];
        s.read_exact(&mut echo).await.unwrap();
        assert_eq!(echo[..], data[..5]);
        assert!(server.await.unwrap() == data);
        // B's NAT remaps: A's stream follows packets from the new port, and sends there.
        a.expect(lo, hb);
        let (old, id) = *a.utp.lock().unwrap().keys().next().unwrap();
        let moved = SocketAddrV4::new(lo, old.port().wrapping_add(1).max(1));
        let state = utp::Header {
            ty: utp::ST_STATE,
            conn_id: id,
            ts: 0,
            ts_diff: 0,
            wnd: 0,
            seq: 0,
            ack: 0,
            sack: None,
        };
        a.utp_receive(moved, &state.encode(&[]));
        let conns = a.utp.lock().unwrap();
        assert!(!conns.contains_key(&(old, id)));
        assert_eq!(*conns[&(moved.into(), id)].to.lock().unwrap(), moved);
    }

    #[tokio::test]
    async fn quic_stream_over_ipv6() {
        use std::net::Ipv6Addr;
        let (ha, hb) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        let lo = Ipv4Addr::LOCALHOST;
        let lo6 = Ipv6Addr::LOCALHOST;
        let (Ok(a6), Ok(b6)) = (
            UdpSocket::bind((lo6, 0)).await,
            UdpSocket::bind((lo6, 0)).await,
        ) else {
            return; // no IPv6 here
        };
        let (a6, b6) = (Arc::new(a6), Arc::new(b6));
        let sa = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let sb = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let a = Arc::new(Natt::new(sa.clone(), Some(a6.clone()), ha, true).unwrap());
        let b = Arc::new(Natt::new(sb.clone(), Some(b6.clone()), hb, true).unwrap());
        for n in [&a, &b] {
            n.set_our_ip(lo);
            n.set_our_ip6(Some(lo6));
        }
        for (n, s) in [(&a, &sa), (&a, &a6), (&b, &sb), (&b, &b6)] {
            pump(n.clone(), s.clone());
        }
        b.expect(lo6, ha);
        b.expect(lo, ha);
        let server = {
            let b = b.clone();
            tokio::spawn(async move {
                let mut from = Vec::new();
                while from.len() < 2 {
                    let inc = b.endpoint.accept().await.unwrap();
                    if !inc.remote_address_validated() {
                        inc.retry().unwrap();
                        continue;
                    }
                    from.push(unmapped(inc.remote_address()).ip());
                    let mut link = b.accept(inc, Some(ha)).await.unwrap();
                    let mut buf = [0u8; 2];
                    link.recv.read_exact(&mut buf).await.unwrap();
                    link.send.write_all(&buf).await.unwrap();
                    link.send.finish().unwrap();
                    let _ = link.conn.closed().await;
                }
                from
            })
        };
        // Over IPv6, then over IPv4 through the same (now IPv6) endpoint.
        for to in [b6.local_addr().unwrap(), sb.local_addr().unwrap()] {
            let mut link = a.connect(to, hb).await.unwrap();
            link.send.write_all(b"hi").await.unwrap();
            let mut echo = [0u8; 2];
            link.recv.read_exact(&mut echo).await.unwrap();
            assert_eq!(&echo, b"hi");
            link.conn.close(0u32.into(), b"");
        }
        assert_eq!(server.await.unwrap(), [IpAddr::V6(lo6), IpAddr::V4(lo)]);
    }

    #[test]
    fn reads_the_requester_ipv6_extension() {
        let ip: Ipv6Addr = "2a01:4f8::1".parse().unwrap();
        let mut b = vec![9, 1, 0xAA]; // an unknown element first
        b.extend_from_slice(&[EXT_UDP6, 18]);
        b.extend_from_slice(&ip.octets());
        b.extend_from_slice(&4672u16.to_le_bytes());
        assert_eq!(ext_udp6(&b), Some(SocketAddrV6::new(ip, 4672, 0, 0)));
        // An element running past the end voids the block; a local address is no use.
        assert_eq!(ext_udp6(&b[..b.len() - 1]), None);
        let mut local = vec![EXT_UDP6, 18];
        local.extend_from_slice(&Ipv6Addr::LOCALHOST.octets());
        local.extend_from_slice(&[1, 0]);
        assert_eq!(ext_udp6(&local), None);
        assert_eq!(
            unmapped("[::ffff:1.2.3.4]:5".parse().unwrap()),
            "1.2.3.4:5".parse().unwrap()
        );
    }

    #[test]
    fn sweeps_nearest_ports_first() {
        assert_eq!(swept_ports(5000)[..4], [5001, 4999, 5002, 4998]);
        assert_eq!(swept_ports(5000).len(), 32);
        assert_eq!(swept_ports(1030), {
            let mut v: Vec<u16> = (1..=16).flat_map(|d| [1030 + d, 1030 - d]).collect();
            v.retain(|p| *p >= 1024);
            v
        });
        assert!(swept_ports(65530).iter().all(|p| *p > 1024));
    }

    #[tokio::test]
    async fn punches_sweep_to_a_nearby_port_and_stop_when_heard() {
        let _serial = SERIAL.lock().await;
        let lo = Ipv4Addr::LOCALHOST;
        let s = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let n = Natt::new(s, None, Md4Hash::digest(b"a"), false).unwrap();
        // The peer's NAT mapped it one port above the endpoint the rendezvous named.
        let real = UdpSocket::bind((lo, 0)).await.unwrap();
        let SocketAddr::V4(at) = real.local_addr().unwrap() else {
            panic!()
        };
        let named = SocketAddrV4::new(lo, at.port() - 1);
        n.punch(named, Md4Hash::digest(b"b"), false, true);
        let mut buf = [0u8; 64];
        let got = timeout(Duration::from_secs(2), real.recv_from(&mut buf)).await;
        assert!(got.is_ok(), "the sweep reached the nearby port");
        // Its punch back ends the schedule.
        n.punched(at.into());
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(n.table().schedules.is_empty());
        // One sweep per address in five minutes.
        assert!(!n.table().take_sweep(lo.into()));
    }

    #[tokio::test]
    async fn former_ports_go_first_and_a_dial_holds_the_sweep() {
        let _serial = SERIAL.lock().await;
        let lo = Ipv4Addr::LOCALHOST;
        let s = Arc::new(UdpSocket::bind((lo, 0)).await.unwrap());
        let n = Natt::new(s, None, Md4Hash::digest(b"a"), false).unwrap();
        // A port far from the named one, which only an earlier record knew.
        let old = UdpSocket::bind((lo, 0)).await.unwrap();
        let old_port = old.local_addr().unwrap().port();
        let named = SocketAddrV4::new(lo, if old_port > 30000 { 2000 } else { 60000 });
        n.table().known.insert(lo.into(), vec![old_port]);
        // No sweep budget asked: the known port is no scan.
        n.punch(named, Md4Hash::digest(b"b"), false, false);
        let mut buf = [0u8; 64];
        let got = timeout(Duration::from_secs(2), old.recv_from(&mut buf)).await;
        assert!(got.is_ok(), "the former port was punched");
        // A dial datagram to the schedule's endpoint holds its address there for 1 s.
        let mut t = n.table();
        t.schedules.insert(named.into(), 0);
        t.hold(named.into());
        assert!(!t.held_elsewhere(named.into()));
        assert!(t.held_elsewhere(SocketAddr::new(lo.into(), old_port)));
        // A port no schedule names holds nothing.
        t.hold(SocketAddr::new(lo.into(), 3));
        assert!(t.held_elsewhere(SocketAddr::new(lo.into(), old_port)));
    }

    #[test]
    fn proofs() {
        let (a, b) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        assert!(check_proof(&proof(&a, Some(&b)), &b, Some(&a)).is_ok());
        assert!(check_proof(&proof(&a, None), &b, None).is_ok());
        assert!(check_proof(&proof(&a, Some(&a)), &b, None).is_err());
        assert!(check_proof(&proof(&b, None), &b, Some(&a)).is_err());
    }
}
