//! The Kad node: UDP I/O, bootstrap, lookups for searches, sources and
//! publishing, and answering other nodes (routing, a small index, firewall checks).

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use openmule_kad::nodes_dat::{self, Contact};
use openmule_kad::packet::{self as kp, KadMsg, tags as kt};
use openmule_kad::routing::{Lookup, RoutingTable, close_enough};
use openmule_kad::{K, KadId};
use openmule_proto::crypt::{self, KadKey};
use openmule_proto::io::Writer;
use openmule_proto::msg::{self, FileEntry, SearchQuery};
use openmule_proto::packet::Packet;
use openmule_proto::tag::{Tag, TagValue};
use openmule_proto::{Md4Hash, OLD_MAX_FILE_SIZE};
use serde::Serialize;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

use crate::{Engine, Event, SearchResult, util};

const FIND_VALUE: u8 = 0x02;
const STORE: u8 = 0x04;
const FIND_NODE: u8 = 0x0B;
const LOOKUP_TIME: Duration = Duration::from_secs(45);
/// eMule republishes sources and keywords every 5 hours.
const REPUBLISH: Duration = Duration::from_secs(5 * 3600);
const INDEX_MAX_PER_KEY: usize = 200;
const INDEX_MAX_KEYS: usize = 5000;

#[derive(Debug, Clone, Default, Serialize)]
pub struct KadStatus {
    pub enabled: bool,
    pub connected: bool,
    pub firewalled: bool,
    /// Our UDP port is not (yet) confirmed reachable by other nodes.
    pub udp_firewalled: bool,
    pub contacts: usize,
    pub alive: usize,
    /// Whether other nodes reached our ports when last tested; `None` until it is known.
    #[serde(skip)]
    pub tcp_test: Option<bool>,
    #[serde(skip)]
    pub udp_test: Option<bool>,
}

#[derive(Debug)]
pub enum Cmd {
    Search(u32, SearchQuery),
    FindSources(Md4Hash, u64),
    /// Look up comments and ratings for a file (with its sources).
    FindNotes(Md4Hash, u64),
    /// Our comment/rating for a shared file changed: publish it again.
    NotesChanged(Md4Hash),
    Publish,
    Bootstrap(Vec<u8>),
    Save,
    /// Test both ports again now.
    TestPorts,
    /// A node we asked for a TCP firewall check reached us (`OP_KAD_FWTCPCHECK_ACK`).
    FwAck(Ipv4Addr),
    /// A client asked us over TCP to probe its UDP port (`OP_FWCHECKUDPREQ`).
    FirewallUdp {
        to: SocketAddrV4,
        error: u8,
        key: u32,
    },
    /// Our TCP check of a requester finished.
    FwChecked {
        udp: SocketAddrV4,
        ok: bool,
    },
    /// Repeat our `FINDBUDDY_REQ` to our buddy: it learns the port our NAT uses now.
    BuddyRefresh,
    /// Our buddy link is up / went down.
    BuddyUp,
    BuddyDown,
    /// Send a ready eD2K client datagram from our UDP socket.
    SendUdp(SocketAddr, Vec<u8>),
    /// Ask a firewalled source's buddy to make the source connect to us.
    Callback {
        addr: SocketAddrV4,
        buddy: [u8; 16],
        file: Md4Hash,
    },
}

/// Firewall checks eMule runs per recheck, and the successes needed to count as open.
const FW_CHECKS: usize = 4;
const FW_OPEN: usize = 2;
const FW_RECHECK: Duration = Duration::from_secs(3600);

enum Action {
    FindNode,
    Keyword {
        search: u32,
        expr: Vec<u8>,
    },
    /// `notes`: also ask for comments and ratings (they share the file's target).
    Sources {
        file: Md4Hash,
        size: u64,
        notes: bool,
    },
    /// `notes`: our comment/rating tags, published to the same nodes.
    PublishSource {
        size: u64,
        notes: Vec<Tag>,
    },
    PublishKeyword {
        entries: Vec<kp::Answer>,
    },
    FindBuddy,
}

/// Our own buddy, needed while our TCP port is firewalled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnBuddy {
    None,
    /// Connecting to the node at this Kad UDP address since then.
    Connecting(Instant, SocketAddrV4),
    Up(SocketAddrV4),
}

struct Job {
    lookup: Lookup,
    action: Action,
    answers: usize,
}

pub fn to_md4(id: &KadId) -> Md4Hash {
    Md4Hash(id.0.to_be_bytes())
}

fn wire(id: &KadId) -> [u8; 16] {
    let mut w = Writer::new();
    id.write(&mut w);
    w.into_inner().try_into().expect("16 bytes")
}

/// Words a file is published under: lower-case, at least 3 bytes, deduplicated.
pub fn keywords(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in name
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
    {
        if w.len() >= 3 && !out.contains(&w) {
            out.push(w);
        }
    }
    out.truncate(30);
    out
}

struct Node {
    e: Engine,
    sock: std::sync::Arc<UdpSocket>,
    /// eD2K client UDP over IPv6 (reasks); Kad itself is IPv4 only.
    sock6: Option<std::sync::Arc<UdpSocket>>,
    /// Our public IP as peers report it: the /24s that said so.
    ip_votes: HashMap<Ipv4Addr, HashSet<u32>>,
    me: KadId,
    secret: u32,
    table: RoutingTable,
    jobs: Vec<Job>,
    /// Who we sent a `KADEMLIA2_REQ` to, by address (answers carry no sender ID).
    asked: HashMap<SocketAddrV4, (KadId, Instant)>,
    hellos: HashMap<SocketAddrV4, (Option<KadId>, Instant)>,
    index: HashMap<KadId, Vec<(KadId, Vec<Tag>, Instant)>>,
    published: HashMap<KadId, Instant>,
    publish_queue: VecDeque<(KadId, Action)>,
    seeds: Vec<Contact>,
    /// Nodes asked to test our TCP port, and those that reached us.
    fw_asked: HashMap<Ipv4Addr, Instant>,
    fw_acks: HashSet<Ipv4Addr>,
    fw_started: Option<Instant>,
    /// Nodes asked to probe our UDP port, and those whose probe arrived.
    udp_asked: HashSet<Ipv4Addr>,
    udp_acks: HashSet<Ipv4Addr>,
    /// UDP checks still to ask for in the current round.
    udp_wanted: usize,
    /// Nodes pinged to learn the UDP port our NAT maps us to, and the ports they saw.
    pinged: HashSet<SocketAddrV4>,
    seen_ports: Vec<u16>,
    /// TCP checks we are running for others.
    fw_serving: usize,
    buddy: OwnBuddy,
    next_buddy_search: Instant,
    /// Our buddy as a contact keyed with the key its `FINDBUDDY_RES` carried, and when
    /// we last sent it a `FINDBUDDY_REQ`: refreshes go to it, 45 s apart at least.
    buddy_contact: Option<Contact>,
    last_find_buddy: Option<Instant>,
}

/// A hint to send again: to whom, its bytes with the new endpoint, and its key.
type Rehint = (SocketAddrV4, Vec<u8>, Option<Md4Hash>);

/// A `FINDBUDDY_REQ` repeated by the node we serve (same user hash and IP): its new
/// endpoint, and the last hint again when it moved within 3 s of it. `None` when it is
/// not from that node.
pub(crate) fn refresh_buddy_node(
    st: &mut crate::State,
    from: SocketAddrV4,
    user: Md4Hash,
    options: u8,
) -> Option<Option<Rehint>> {
    let ours = st
        .buddy_serving
        .and_then(|sid| st.sessions.get(&sid))
        .is_some_and(|s| {
            s.user_hash == Some(user) && s.addr.ip() == std::net::IpAddr::V4(*from.ip())
        });
    if !ours {
        return None;
    }
    let moved = st.buddy_node.is_some_and(|(at, _)| at != from);
    st.buddy_node = Some((from, options));
    Some(match st.buddy_hint.take() {
        Some((at, to, mut h, key)) if moved && at.elapsed() < Duration::from_secs(3) => {
            h[49..53].copy_from_slice(&from.ip().octets());
            h[53..55].copy_from_slice(&from.port().to_le_bytes());
            Some((to, h, key))
        }
        hint => {
            st.buddy_hint = hint;
            None
        }
    })
}

pub(crate) fn load_identity(dir: &std::path::Path) -> (KadId, u32) {
    let p = dir.join("kad.dat");
    if let Ok(b) = std::fs::read(&p)
        && b.len() == 20
    {
        let id = u128::from_be_bytes(b[..16].try_into().expect("16"));
        return (
            KadId(id),
            u32::from_le_bytes(b[16..].try_into().expect("4")),
        );
    }
    let b: [u8; 20] = util::random_bytes();
    let _ = std::fs::write(&p, b);
    (
        KadId(u128::from_be_bytes(b[..16].try_into().expect("16"))),
        u32::from_le_bytes(b[16..].try_into().expect("4")),
    )
}

pub async fn run(
    e: Engine,
    sock: std::sync::Arc<UdpSocket>,
    sock6: Option<std::sync::Arc<UdpSocket>>,
    mut rx: mpsc::UnboundedReceiver<Cmd>,
) {
    let enabled = e.cfg().kad;
    e.state().kad.enabled = enabled;
    if !enabled {
        // Keep the channel drained so callers never block; searches finish at once.
        while let Some(c) = rx.recv().await {
            if let Cmd::Search(id, _) = c {
                e.add_results(id, [], true);
            }
        }
        return;
    }
    let dir = e.cfg().data_dir.clone();
    let (me, secret) = load_identity(&dir);
    let mut node = Node {
        e: e.clone(),
        sock,
        sock6,
        ip_votes: HashMap::new(),
        me,
        secret,
        table: RoutingTable::new(me),
        jobs: Vec::new(),
        asked: HashMap::new(),
        hellos: HashMap::new(),
        index: HashMap::new(),
        published: HashMap::new(),
        publish_queue: VecDeque::new(),
        seeds: Vec::new(),
        fw_asked: HashMap::new(),
        fw_acks: HashSet::new(),
        fw_started: None,
        udp_asked: HashSet::new(),
        udp_acks: HashSet::new(),
        udp_wanted: 0,
        pinged: HashSet::new(),
        seen_ports: Vec::new(),
        fw_serving: 0,
        buddy: OwnBuddy::None,
        // Give the firewall check time to settle first, as eMule does.
        next_buddy_search: Instant::now() + Duration::from_secs(5 * 60),
        buddy_contact: None,
        last_find_buddy: None,
    };
    let nodes = std::fs::read(dir.join("nodes.dat")).ok();
    let nodes = match nodes {
        Some(d) => Some(d),
        None => {
            let url = e.cfg().nodes_dat_url.clone();
            match e.fetch(&url).await {
                Ok(d) => Some(d),
                Err(err) => {
                    e.log("warn", format!("Kad: could not download nodes.dat: {err}"));
                    None
                }
            }
        }
    };
    if let Some(d) = nodes {
        node.load_nodes(&d);
    }
    let mut buf = vec![0u8; 8192];
    let mut buf6 = vec![0u8; 8192];
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let mut shutdown = e.shutdown.subscribe();
    let mut n: u64 = 0;
    loop {
        tokio::select! {
            r = node.sock.recv_from(&mut buf) => {
                if let Ok((len, SocketAddr::V4(from))) = r {
                    let data = buf[..len].to_vec();
                    node.receive(&data, from).await;
                }
            }
            r = async {
                match &node.sock6 {
                    Some(s) => s.recv_from(&mut buf6).await,
                    None => std::future::pending().await,
                }
            } => {
                if let Ok((len, from @ SocketAddr::V6(a))) = r
                    && openmule_proto::msg::is_global_v6(a.ip())
                    && !node.e.state().blocked_addr(&from)
                {
                    let data = buf6[..len].to_vec();
                    node.receive_ed2k(&data, from).await;
                }
            }
            c = rx.recv() => match c {
                Some(c) => node.command(c).await,
                None => return,
            },
            _ = tick.tick() => {
                n += 1;
                node.tick(n).await;
            }
            _ = shutdown.changed() => {
                node.save();
                return;
            }
        }
    }
}

impl Node {
    fn load_nodes(&mut self, data: &[u8]) {
        match nodes_dat::parse(data) {
            Ok(n) => {
                let count = n.contacts.len();
                if n.bootstrap {
                    self.seeds = n.contacts;
                } else {
                    for c in n.contacts {
                        self.table.add(c, false);
                    }
                }
                tracing::info!("Kad: loaded {count} contacts");
            }
            Err(err) => self.e.log("warn", format!("Kad: bad nodes.dat: {err}")),
        }
    }

    fn save(&self) {
        let alive: Vec<Contact> = self
            .table
            .entries()
            .filter(|e| e.alive())
            .map(|e| e.contact.clone())
            .collect();
        if alive.len() >= 10 {
            let _ = util::write_atomic(
                &self.e.cfg().data_dir.join("nodes.dat"),
                &nodes_dat::serialize(&alive),
            );
        }
    }

    fn verify_key(&self, ip: Ipv4Addr) -> u32 {
        crypt::udp_verify_key(self.secret, u32::from(ip))
    }

    /// Sends `msg`, obfuscated for contacts that support it (Kad v6+).
    async fn send(&self, to: SocketAddrV4, contact: Option<&Contact>, msg: &KadMsg) {
        let Ok(p) = msg.encode() else { return };
        let mut bytes = (if p.payload.len() > 200 { p.pack() } else { p }).encode_udp();
        if let Some(c) = contact.filter(|c| c.version >= 6) {
            let receiver = c.udp_key.map_or(0, |(k, _)| k);
            let [marker, r1, r2] = util::random_bytes();
            bytes = crypt::encrypt_kad(
                &bytes,
                &KadKey::NodeId(wire(&c.id)),
                receiver,
                self.verify_key(*to.ip()),
                marker,
                u16::from_le_bytes([r1, r2]),
            );
        }
        let _ = self.sock.send_to(&bytes, to).await;
    }

    /// A `FINDBUDDY_REQ` from the node we serve, by hash and IP: take its new port, and
    /// tell a requester we hinted in the last 3 s where it moved. True when it was one.
    async fn buddy_refresh(&self, from: SocketAddrV4, user: Md4Hash, options: u8) -> bool {
        let rehint = {
            let mut st = self.e.state();
            match refresh_buddy_node(&mut st, from, user, options) {
                None => return false,
                Some(r) => r,
            }
        };
        if let Some((to, h, key)) = rehint {
            tracing::debug!("Kad: the node we serve moved to {from}; hinting {to} again");
            let p = Packet::new(
                openmule_proto::opcodes::proto::EMULE,
                openmule_proto::opcodes::emule_udp::NATT_ENDPOINT_HINT,
                h,
            );
            let bytes = crate::reask::wrap(&self.e, &p, key.as_ref(), (*to.ip()).into());
            let _ = self.sock.send_to(&bytes, to).await;
        }
        true
    }

    fn contact_at(&self, addr: SocketAddrV4) -> Option<Contact> {
        self.table
            .by_addr(*addr.ip(), addr.port())
            .map(|e| e.contact.clone())
    }

    async fn hello(&mut self, to: SocketAddrV4, contact: Option<&Contact>) {
        let h = kp::my_hello(
            self.me,
            self.e.public_tcp_port(),
            self.e.udp_port,
            false,
            self.firewalled(),
            false,
        );
        self.hellos
            .insert(to, (contact.map(|c| c.id), Instant::now()));
        self.send(to, contact, &KadMsg::HelloReq(h)).await;
    }

    /// Open once enough nodes reached our TCP port; a High ID or a mapped port also
    /// counts while the check runs.
    fn firewalled(&self) -> bool {
        if self.fw_acks.len() >= FW_OPEN {
            return false;
        }
        let st = self.e.state();
        !(st.server.as_ref().is_some_and(|s| s.high_id) || st.port_mapped == Some(true))
    }

    /// The UDP port others reach us on, once two nodes reported the same one.
    fn extern_port(&self) -> u16 {
        self.seen_ports
            .iter()
            .find(|p| self.seen_ports.iter().filter(|q| q == p).count() >= 2)
            .copied()
            .unwrap_or(self.e.udp_port)
    }

    fn ask_udp_check(&self, c: &Contact) {
        let mut w = Writer::new();
        w.u16(self.e.udp_port);
        let ext = self.extern_port();
        w.u16(if ext == self.e.udp_port { 0 } else { ext });
        w.u32(self.verify_key(c.ip));
        let req = Packet::new(
            openmule_proto::opcodes::proto::EMULE,
            openmule_proto::opcodes::emule::FWCHECKUDPREQ,
            w.into_inner(),
        );
        let (e, addr) = (self.e.clone(), SocketAddrV4::new(c.ip, c.tcp_port));
        tokio::spawn(async move { crate::peer::fw_check(e, addr, None, req).await });
    }

    /// Enough nodes reached our UDP port: firewalled sources can then be called back
    /// directly over UDP (source type 6) instead of through a buddy.
    fn udp_open(&self) -> bool {
        self.udp_acks.len() >= FW_OPEN
    }

    /// Asks a few nodes to connect to our TCP port (KADEMLIA2_FIREWALLED2_REQ), and a
    /// few others, over TCP, to send a datagram to our UDP port (OP_FWCHECKUDPREQ).
    async fn check_firewall(&mut self) {
        // Our UDP port as the outside sees it: two nodes must agree (eMule's rule).
        self.pinged.clear();
        self.seen_ports.clear();
        for c in self.table.closest(&self.me, 20).into_iter().take(3) {
            let to = SocketAddrV4::new(c.ip, c.udp_port);
            self.pinged.insert(to);
            self.send(to, Some(&c), &KadMsg::Ping).await;
        }
        // UDP: a lookup towards a random ID brings in new nodes to ask (see on_res).
        self.udp_asked.clear();
        self.udp_acks.clear();
        // Many nodes skip the probe or flag it as biased: ask more than we need.
        self.udp_wanted = 2 * FW_CHECKS;
        let random = KadId(u128::from(util::random_u32()) << 96 | u128::from(util::random_u32()));
        self.start(random, FIND_NODE, Action::FindNode);
        self.fw_started = Some(Instant::now());
        self.fw_asked.clear();
        self.fw_acks.clear();
        self.ip_votes.clear();
        let probe = KadId(u128::from(util::random_u32()) << 96 | u128::from(util::random_u32()));
        let picks: Vec<Contact> = self
            .table
            .closest(&probe, 50)
            .into_iter()
            .filter(|c| c.version >= 7)
            .take(FW_CHECKS)
            .collect();
        let msg = KadMsg::Firewalled2Req {
            tcp_port: self.e.public_tcp_port(),
            user_hash: KadId::from_md4(&self.e.user_hash),
            // Crypt layer supported and requested.
            options: 0b011,
        };
        for c in picks {
            self.fw_asked.insert(c.ip, Instant::now());
            self.send(SocketAddrV4::new(c.ip, c.udp_port), Some(&c), &msg)
                .await;
        }
    }

    /// Handles `data` if it is an eD2K client datagram, plain or obfuscated.
    async fn receive_ed2k(&self, data: &[u8], from: SocketAddr) -> bool {
        let ed2k = if matches!(
            data.first(),
            Some(&openmule_proto::opcodes::proto::EMULE | &crate::natt::PROTO)
        ) {
            Some(data.to_vec())
        } else if data.first().is_some_and(|m| m & 1 == 1) {
            crypt::decrypt_ed2k_udp(data, &self.e.user_hash, from.ip())
        } else {
            None
        };
        if let Some(raw) = ed2k
            .as_ref()
            .filter(|r| r.first() == Some(&crate::natt::PROTO))
        {
            if let Some(n) = self.e.natt.get() {
                n.receive(from, raw);
            }
            return true;
        }
        let Some(p) = ed2k
            .and_then(|raw| Packet::decode_udp(&raw).ok())
            .filter(|p| p.proto == openmule_proto::opcodes::proto::EMULE)
        else {
            return false;
        };
        if let Some((answer, user)) = crate::reask::on_packet(&self.e, from, &p) {
            let bytes = crate::reask::wrap(&self.e, &answer, user.as_ref(), from.ip());
            self.send_raw(&bytes, from).await;
        }
        true
    }

    async fn send_raw(&self, bytes: &[u8], to: SocketAddr) {
        let sock = match to {
            SocketAddr::V4(_) => Some(&*self.sock),
            SocketAddr::V6(_) => self.sock6.as_deref(),
        };
        if let Some(sock) = sock {
            let _ = sock.send_to(bytes, to).await;
        }
    }

    async fn receive(&mut self, data: &[u8], from: SocketAddrV4) {
        if self.e.state().ip_filter.lookup(*from.ip()).is_some() {
            return;
        }
        // NAT callback forwards from servers come server-way obfuscated.
        if crate::natcb::receive(&self.e, data, from) {
            return;
        }
        // eD2K client datagrams (reasks) share this socket, plain or obfuscated.
        if self.receive_ed2k(data, from.into()).await {
            return;
        }
        let Some(d) = crypt::decrypt_kad(data, wire(&self.me), self.verify_key(*from.ip())) else {
            return;
        };
        let Ok(p) = Packet::decode_udp(&d.packet).and_then(Packet::unpack) else {
            return;
        };
        let msg = match KadMsg::decode(&p) {
            Ok(m) => m,
            Err(_) => return,
        };
        let valid_receiver = d.key.is_some() && d.receiver_key == self.verify_key(*from.ip());
        let sender_key = (d.sender_key != 0).then_some((d.sender_key, Ipv4Addr::UNSPECIFIED));
        let known = self.contact_at(from);
        if let Some(c) = &known {
            self.table.seen(&c.id);
            if let (Some(k), Some(entry)) = (sender_key, self.table.get_mut(&c.id)) {
                entry.contact.udp_key = Some(k);
            }
        }
        match msg {
            KadMsg::BootstrapReq => {
                let contacts = self.table.closest(
                    &KadId(util::random_u32() as u128 * 0x1_0000_0001_0000_0001),
                    20,
                );
                let res = KadMsg::BootstrapRes {
                    id: self.me,
                    tcp_port: self.e.public_tcp_port(),
                    version: openmule_kad::KADEMLIA_VERSION,
                    contacts,
                };
                self.send(from, known.as_ref(), &res).await;
            }
            KadMsg::BootstrapRes {
                id,
                tcp_port,
                version,
                contacts,
            } => {
                self.add(
                    Contact {
                        id,
                        ip: *from.ip(),
                        udp_port: from.port(),
                        tcp_port,
                        version,
                        udp_key: sender_key,
                        verified: valid_receiver,
                    },
                    true,
                );
                for c in contacts {
                    self.table.add(c, false);
                }
            }
            KadMsg::HelloReq(h) => {
                let c = Contact {
                    id: h.id,
                    ip: *from.ip(),
                    udp_port: from.port(),
                    tcp_port: h.tcp_port,
                    version: h.version,
                    udp_key: sender_key,
                    verified: valid_receiver,
                };
                if !h.udp_firewalled() {
                    self.add(c.clone(), true);
                }
                let me = kp::my_hello(
                    self.me,
                    self.e.public_tcp_port(),
                    self.e.udp_port,
                    false,
                    self.firewalled(),
                    false,
                );
                self.send(from, Some(&c), &KadMsg::HelloRes(me)).await;
            }
            KadMsg::HelloRes(h) => {
                self.hellos.remove(&from);
                let c = Contact {
                    id: h.id,
                    ip: *from.ip(),
                    udp_port: from.port(),
                    tcp_port: h.tcp_port,
                    version: h.version,
                    udp_key: sender_key,
                    verified: valid_receiver,
                };
                if !h.udp_firewalled() {
                    self.add(c.clone(), true);
                }
                if h.wants_ack() {
                    self.send(from, Some(&c), &KadMsg::HelloResAck { id: self.me })
                        .await;
                }
            }
            KadMsg::Req {
                kind,
                target,
                receiver,
            } => {
                if receiver == self.me {
                    let contacts = self.table.closest(&target, usize::from(kind).min(K * 2));
                    self.send(from, known.as_ref(), &KadMsg::Res { target, contacts })
                        .await;
                }
            }
            KadMsg::Res { target, contacts } => self.on_res(from, target, contacts).await,
            KadMsg::SearchRes {
                target, answers, ..
            } => self.on_search_res(target, answers),
            KadMsg::PublishRes { target, .. } => {
                if let Some(j) = self.jobs.iter_mut().find(|j| j.lookup.target == target) {
                    j.answers += 1;
                }
            }
            KadMsg::Pong { udp_port } => {
                if self.pinged.remove(&from) && udp_port != 0 {
                    self.seen_ports.push(udp_port);
                    if self.extern_port() != self.e.udp_port {
                        tracing::debug!("Kad: our UDP port is seen as {}", self.extern_port());
                    }
                }
            }
            KadMsg::Ping => {
                self.send(
                    from,
                    known.as_ref(),
                    &KadMsg::Pong {
                        udp_port: from.port(),
                    },
                )
                .await
            }
            KadMsg::PublishSourceReq {
                target,
                source,
                tags,
            } => {
                if !self.keeps(&target, from) {
                    return;
                }
                let mut tags = tags;
                // Store the publisher's real address, as eMule does.
                tags.retain(|t| t.id_of() != Some(kt::SOURCEIP));
                tags.push(Tag::id(kt::SOURCEIP, TagValue::U32(u32::from(*from.ip()))));
                if kp::tag_u64(&tags, kt::SOURCEUPORT).is_none_or(|p| p == 0) {
                    tags.retain(|t| t.id_of() != Some(kt::SOURCEUPORT));
                    tags.push(Tag::id(kt::SOURCEUPORT, TagValue::U16(from.port())));
                }
                let load = self.store(target, source, tags);
                self.send(from, known.as_ref(), &KadMsg::PublishRes { target, load })
                    .await;
            }
            KadMsg::PublishNotesReq {
                target,
                source,
                tags,
            } => {
                if !self.keeps(&target, from) {
                    return;
                }
                let load = self.store(notes_key(target), source, tags);
                self.send(from, known.as_ref(), &KadMsg::PublishRes { target, load })
                    .await;
            }
            KadMsg::PublishKeyReq { target, entries } => {
                if !self.keeps(&target, from) {
                    return;
                }
                let mut load = 0;
                for (file, tags) in entries.into_iter().take(150) {
                    load = self.store(target, file, tags);
                }
                self.send(from, known.as_ref(), &KadMsg::PublishRes { target, load })
                    .await;
            }
            KadMsg::SearchKeyReq { target, .. }
            | KadMsg::SearchSourceReq { target, .. }
            | KadMsg::SearchNotesReq { target, .. } => {
                let key = if matches!(msg, KadMsg::SearchNotesReq { .. }) {
                    notes_key(target)
                } else {
                    target
                };
                // shortcut: keyword expressions are not evaluated; all entries for the
                // keyword are returned and the searcher filters them (as it does anyway).
                let answers: Vec<kp::Answer> = self
                    .index
                    .get(&key)
                    .map(|v| {
                        v.iter()
                            .take(50)
                            .map(|(id, t, _)| (*id, t.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                for answers in split(answers, 1300) {
                    self.send(
                        from,
                        known.as_ref(),
                        &KadMsg::SearchRes {
                            sender: self.me,
                            target,
                            answers,
                        },
                    )
                    .await;
                }
            }
            KadMsg::Firewalled2Req {
                tcp_port,
                user_hash,
                options,
            } => {
                // Test the requester's TCP port in the background; FwChecked answers.
                if self.fw_serving < 8 {
                    self.fw_serving += 1;
                    let (e, addr) = (self.e.clone(), SocketAddrV4::new(*from.ip(), tcp_port));
                    let crypt = (options & 1 != 0).then(|| user_hash.to_md4());
                    tokio::spawn(async move {
                        let ack = Packet::new(
                            openmule_proto::opcodes::proto::EMULE,
                            openmule_proto::opcodes::emule::KAD_FWTCPCHECK_ACK,
                            Vec::new(),
                        );
                        let ok = crate::peer::fw_check(e.clone(), addr, crypt, ack).await;
                        let _ = e.kad_tx.send(Cmd::FwChecked { udp: from, ok });
                    });
                }
            }
            KadMsg::FirewallUdp { error, port } => {
                if self.udp_asked.contains(from.ip())
                    && error == 0
                    && (port == self.e.udp_port || port == self.extern_port())
                    && self.udp_acks.insert(*from.ip())
                {
                    tracing::debug!(
                        "Kad: UDP firewall check passed via {} ({}/{FW_OPEN} needed)",
                        from.ip(),
                        self.udp_acks.len()
                    );
                    self.update_status();
                }
            }
            KadMsg::FirewalledRes { ip } => {
                // Adopt our public IP only once two peers from other /24s agree on it.
                if self.fw_asked.contains_key(from.ip()) {
                    let net = u32::from(*from.ip()) >> 8;
                    let votes = self.ip_votes.entry(ip).or_default();
                    votes.insert(net);
                    if votes.len() >= 2 {
                        self.e.state().kad_ip = Some(ip);
                    }
                }
            }
            // Pre-0.49a nodes acknowledge the TCP check over UDP.
            KadMsg::FirewalledAckRes => self.fw_ack(*from.ip()),
            KadMsg::FindBuddyReq {
                target,
                user,
                tcp_port,
                options,
            } => {
                // The node we serve repeats its request: its NAT port may have moved.
                if valid_receiver && self.buddy_refresh(from, user.to_md4(), options).await {
                    return;
                }
                // Offer to relay for a firewalled node, if we are reachable and free.
                let free = {
                    let st = self.e.state();
                    st.buddy_serving.is_none()
                        && st
                            .buddy_pending
                            .is_none_or(|(_, _, t)| t.elapsed() > Duration::from_secs(120))
                };
                if !self.firewalled() && free && tcp_port != 0 {
                    {
                        let mut st = self.e.state();
                        st.buddy_pending = Some((*from.ip(), user.to_md4(), Instant::now()));
                        st.buddy_node = Some((from, options));
                    }
                    let res = KadMsg::FindBuddyRes {
                        target,
                        user: KadId::from_md4(&self.e.user_hash),
                        tcp_port: self.e.public_tcp_port(),
                        options: 0b011,
                    };
                    self.send(from, known.as_ref(), &res).await;
                }
            }
            KadMsg::FindBuddyRes {
                target,
                user,
                tcp_port,
                options,
            } => {
                if target.0 == !self.me.0 && self.buddy == OwnBuddy::None && self.firewalled() {
                    self.buddy = OwnBuddy::Connecting(Instant::now(), from);
                    self.last_find_buddy = Some(Instant::now());
                    // Refreshes need the key this answer carried; none go without it.
                    self.buddy_contact = known.clone().zip(sender_key).map(|(mut c, k)| {
                        c.udp_key = Some(k);
                        c
                    });
                    let addr = SocketAddrV4::new(*from.ip(), tcp_port);
                    let crypt = (options & 1 != 0).then(|| user.to_md4());
                    tracing::debug!("Kad: {addr} offers to be our buddy");
                    tokio::spawn(crate::peer::connect_buddy(self.e.clone(), addr, crypt));
                }
            }
            KadMsg::CallbackReq {
                buddy,
                file,
                tcp_port,
            } => {
                // Someone wants the firewalled node we serve to connect to them.
                let tx = {
                    let st = self.e.state();
                    st.buddy_serving
                        .and_then(|sid| st.sessions.get(&sid))
                        .map(|s| s.tx.clone())
                };
                if let Some(tx) = tx {
                    let mut w = Writer::new();
                    buddy.write(&mut w);
                    file.write(&mut w);
                    w.u32(u32::from(*from.ip())).u16(tcp_port);
                    let p = Packet::new(
                        openmule_proto::opcodes::proto::EMULE,
                        openmule_proto::opcodes::emule::CALLBACK,
                        w.into_inner(),
                    );
                    let _ = tx.send(crate::peer::Cmd::Send(p));
                }
            }
            _ => {}
        }
    }

    fn add(&mut self, c: Contact, seen: bool) {
        let fresh = self.table.add(c, seen);
        if fresh {
            self.update_status();
        }
    }

    /// Whether a publish is for us to keep: only the nodes nearest a key hold it, and
    /// nobody would look for it here otherwise (local networks are small: any will do).
    fn keeps(&self, target: &KadId, from: SocketAddrV4) -> bool {
        close_enough(target, &self.me) || from.ip().is_private() || from.ip().is_loopback()
    }

    fn store(&mut self, key: KadId, id: KadId, tags: Vec<Tag>) -> u8 {
        if !self.index.contains_key(&key) && self.index.len() >= INDEX_MAX_KEYS {
            return 100;
        }
        let v = self.index.entry(key).or_default();
        v.retain(|(x, _, _)| *x != id);
        if v.len() >= INDEX_MAX_PER_KEY {
            v.remove(0);
        }
        v.push((id, tags, Instant::now()));
        ((v.len() * 100) / INDEX_MAX_PER_KEY).min(100) as u8
    }

    async fn on_res(&mut self, from: SocketAddrV4, target: KadId, contacts: Vec<Contact>) {
        let Some(id) = self.asked.remove(&from).map(|a| a.0) else {
            return;
        };
        let fresh: Vec<Contact> = contacts
            .into_iter()
            .filter(|c| c.version >= 2 && !c.ip.is_unspecified())
            .collect();
        for c in &fresh {
            // A node we never sent UDP to yet can tell whether our UDP port is open:
            // its probe cannot ride on a NAT mapping we made for it.
            if self.table.add(c.clone(), false)
                && self.udp_wanted > 0
                && c.version >= 6
                && c.tcp_port != 0
                && self.udp_asked.insert(c.ip)
            {
                self.udp_wanted -= 1;
                self.ask_udp_check(c);
            }
        }
        // Behind a TCP firewall our sources go out as direct-callback sources when our
        // UDP port is open, else with the buddy's address.
        let direct = self.firewalled() && self.udp_open();
        let uport = self.extern_port();
        let via = match self.buddy {
            OwnBuddy::Up(b) if self.firewalled() && !direct => Some(b),
            _ => None,
        };
        let natt_bits = if self.firewalled() && self.e.natt.get().is_some() {
            crate::natt::TRANSPORTS
        } else {
            0
        };
        let Some(j) = self.jobs.iter_mut().find(|j| j.lookup.target == target) else {
            return;
        };
        if !j.lookup.on_response(&id, fresh) {
            return;
        }
        let mut more = Vec::new();
        let msg = match &j.action {
            Action::FindNode => return,
            Action::Keyword { expr, .. } => KadMsg::SearchKeyReq {
                target,
                start: 0,
                expr: Some(expr.clone()),
            },
            Action::Sources { size, .. } => KadMsg::SearchSourceReq {
                target,
                start: 0,
                size: *size,
            },
            Action::PublishSource { size, .. } => {
                let large = *size > OLD_MAX_FILE_SIZE;
                // Behind a firewall we are a "buddy" source (3, or 5 for large files):
                // downloaders reach us through our buddy's UDP address.
                let ty = match (via.is_some(), large) {
                    _ if direct => 6,
                    (false, false) => 1,
                    (false, true) => 4,
                    (true, false) => 3,
                    (true, true) => 5,
                };
                let enc = 0b011 | natt_bits;
                let mut tags = vec![
                    Tag::id(kt::SOURCETYPE, TagValue::U8(ty)),
                    Tag::id(kt::SOURCEPORT, TagValue::U16(self.e.public_tcp_port())),
                    Tag::id(kt::SOURCEUPORT, TagValue::U16(uport)),
                    size_tag(*size),
                    // Crypt layer supported + requested; behind a firewall, the NAT-T
                    // transports we take (0x80 uTP, 0x40 QUIC).
                    Tag::id(kt::ENCRYPTION, TagValue::U8(enc)),
                ];
                // eMuleAI's "ip6": peers firewalled on IPv4 may reach us there.
                let ipv6 = {
                    let mode = self.e.cfg().ipv6_advertise;
                    self.e.state().ipv6.advertised(mode)
                };
                if let Some(ip) = ipv6 {
                    tags.push(Tag::new(
                        openmule_proto::tag::TagName::Str(b"ip6".to_vec()),
                        TagValue::Str(crate::ipv6::to_hex(&ip)),
                    ));
                }
                if let Some(b) = via {
                    tags.push(Tag::id(kt::SERVERIP, TagValue::U32(msg::ip_to_id(*b.ip()))));
                    tags.push(Tag::id(kt::SERVERPORT, TagValue::U16(b.port())));
                    let id: String = wire(&KadId(!self.me.0))
                        .iter()
                        .map(|b| format!("{b:02X}"))
                        .collect();
                    tags.push(Tag::id(kt::BUDDYHASH, TagValue::Str(id)));
                }
                KadMsg::PublishSourceReq {
                    target,
                    source: KadId::from_md4(&self.e.user_hash),
                    tags,
                }
            }
            Action::PublishKeyword { entries } => {
                // eMule reads datagrams of 5000 bytes at most and takes three of these a
                // minute. shortcut: a word shared by more files than fit goes out with
                // other files each time it is published.
                let mut packets = split(entries.clone(), 4000)
                    .into_iter()
                    .take(3)
                    .map(|entries| KadMsg::PublishKeyReq { target, entries });
                let Some(first) = packets.next() else { return };
                more.extend(packets);
                first
            }
            Action::FindBuddy => {
                tracing::debug!("Kad: asking {from} to be our buddy");
                let natt = self.e.natt.get().map_or(0, |_| crate::natt::TRANSPORTS);
                KadMsg::FindBuddyReq {
                    target,
                    user: KadId::from_md4(&self.e.user_hash),
                    tcp_port: self.e.public_tcp_port(),
                    options: 0b011 | natt,
                }
            }
        };
        more.extend(match &j.action {
            Action::Sources {
                size, notes: true, ..
            } => Some(KadMsg::SearchNotesReq {
                target,
                size: *size,
            }),
            Action::PublishSource { notes, .. } if !notes.is_empty() => {
                Some(KadMsg::PublishNotesReq {
                    target,
                    source: self.me,
                    tags: notes.clone(),
                })
            }
            _ => None,
        });
        let c = self.table.get_mut(&id).map(|e| e.contact.clone());
        self.send(from, c.as_ref(), &msg).await;
        for m in more {
            self.send(from, c.as_ref(), &m).await;
        }
    }

    fn on_search_res(&mut self, target: KadId, answers: Vec<kp::Answer>) {
        let Some(j) = self.jobs.iter_mut().find(|j| j.lookup.target == target) else {
            return;
        };
        j.answers += answers.len();
        match &j.action {
            Action::Keyword { search, .. } => {
                let results: Vec<SearchResult> = answers
                    .into_iter()
                    .filter_map(|(id, tags)| {
                        SearchResult::from_entry(&FileEntry {
                            hash: to_md4(&id),
                            client_id: 0,
                            port: 0,
                            tags,
                        })
                    })
                    .collect();
                self.e.add_results(*search, results, false);
            }
            Action::Sources { file, .. } => {
                let file = *file;
                let mut n = 0;
                // Notes answers carry a rating or comment instead of a source type.
                let (sources, notes): (Vec<_>, Vec<_>) = answers
                    .into_iter()
                    .partition(|(_, t)| kp::tag_u64(t, kt::SOURCETYPE).is_some());
                let notes: Vec<crate::Note> = notes
                    .into_iter()
                    .map(|(_, t)| crate::Note {
                        by: "Kad".into(),
                        name: kp::tag_str(&t, kt::FILENAME).unwrap_or_default().into(),
                        rating: kp::tag_u64(&t, kt::FILERATING).unwrap_or(0).min(5) as u8,
                        comment: kp::tag_str(&t, kt::DESCRIPTION).unwrap_or_default().into(),
                    })
                    .collect();
                if !notes.is_empty() {
                    self.e.add_notes(&file, notes);
                }
                for (id, tags) in sources {
                    let ty = kp::tag_u64(&tags, kt::SOURCETYPE).unwrap_or(0);
                    // eMuleAI: a firewalled source can publish an IPv6 ("ip6") we may dial.
                    let ip6 = tags
                        .iter()
                        .find(|t| t.name == openmule_proto::tag::TagName::Str(b"ip6".to_vec()))
                        .and_then(|t| t.as_str())
                        .and_then(crate::ipv6::from_hex);
                    if let (true, Some(v6), Some(port)) = (
                        matches!(ty, 3 | 5 | 6),
                        ip6,
                        kp::tag_u64(&tags, kt::SOURCEPORT),
                    ) {
                        let src = msg::SourceAddr {
                            client_id: msg::IPV6_SENTINEL,
                            port: port as u16,
                            user_hash: Some(id.to_md4()),
                            crypt: kp::tag_u64(&tags, kt::ENCRYPTION).unwrap_or(0) as u8 & 0x07,
                            ipv6: Some(v6),
                            server: None,
                        };
                        n += usize::from(self.e.add_source(&file, &src, None));
                    }
                    let ip = kp::tag_u64(&tags, kt::SOURCEIP).map(|v| Ipv4Addr::from(v as u32));
                    let port = kp::tag_u64(&tags, kt::SOURCEPORT).map(|v| v as u16);
                    // Types 1 and 4 are directly reachable; 3 and 5 are firewalled behind
                    // a buddy that relays our callback request.
                    // Type 6 is firewalled too, but takes a direct UDP callback request.
                    if let (6, Some(ip), Some(port), Some(uport)) =
                        (ty, ip, port, kp::tag_u64(&tags, kt::SOURCEUPORT))
                    {
                        let user = id.to_md4();
                        let key = 1 + u32::from_le_bytes(user.0[..4].try_into().expect("4"))
                            % 0x00FF_FFFE;
                        let src = msg::SourceAddr {
                            client_id: key,
                            port,
                            user_hash: Some(user),
                            crypt: kp::tag_u64(&tags, kt::ENCRYPTION).unwrap_or(0) as u8 & 0x07,
                            ipv6: None,
                            server: None,
                        };
                        let natt = kp::tag_u64(&tags, kt::ENCRYPTION).unwrap_or(0) & 0xC0 != 0
                            && uport != 0;
                        n += usize::from(self.e.add_source(&file, &src, None));
                        self.e
                            .set_source(&file, SocketAddrV4::new(ip, port).into(), key, |s| {
                                s.direct = Some(ip);
                                s.udp_port = uport as u16;
                                // NAT-T capable: a firewalled requester meets it there.
                                s.set_kad_addr(natt.then(|| SocketAddrV4::new(ip, uport as u16)));
                            });
                        continue;
                    }
                    if let (true, Some(port)) = (ty == 3 || ty == 5, port) {
                        let buddy_ip =
                            kp::tag_u64(&tags, kt::SERVERIP).map(|v| msg::id_to_ip(v as u32));
                        let buddy_port = kp::tag_u64(&tags, kt::SERVERPORT).map(|v| v as u16);
                        let buddy_id = kp::tag_str(&tags, kt::BUDDYHASH)
                            .and_then(|s| s.parse::<Md4Hash>().ok());
                        let (Some(bip), Some(bport), Some(bid)) = (buddy_ip, buddy_port, buddy_id)
                        else {
                            continue;
                        };
                        let user = id.to_md4();
                        // A stand-in low ID keys the source; the callback matches it by user hash.
                        let key = 1 + u32::from_le_bytes(user.0[..4].try_into().expect("4"))
                            % 0x00FF_FFFE;
                        let src = msg::SourceAddr {
                            client_id: key,
                            port,
                            user_hash: Some(user),
                            crypt: kp::tag_u64(&tags, kt::ENCRYPTION).unwrap_or(0) as u8 & 0x07,
                            ipv6: None,
                            server: None,
                        };
                        let fresh = self.e.add_source(&file, &src, None);
                        // NAT-T capable (0x80 uTP, 0x40 QUIC): met at its Kad endpoint.
                        let natt = kp::tag_u64(&tags, kt::ENCRYPTION).unwrap_or(0) & 0xC0 != 0;
                        let kad = match (natt, ip, kp::tag_u64(&tags, kt::SOURCEUPORT)) {
                            (true, Some(ip), Some(up)) if up != 0 => {
                                Some(SocketAddrV4::new(ip, up as u16))
                            }
                            _ => None,
                        };
                        self.e.set_buddy(
                            &file,
                            (key, port),
                            (SocketAddrV4::new(bip, bport), bid.0),
                            kad,
                        );
                        n += usize::from(fresh);
                        continue;
                    }
                    if let (true, Some(ip), Some(port)) = (ty == 1 || ty == 4, ip, port) {
                        // A source's Kad answer ID is its user hash.
                        let src = msg::SourceAddr {
                            client_id: msg::ip_to_id(ip),
                            port,
                            user_hash: Some(id.to_md4()),
                            crypt: kp::tag_u64(&tags, kt::ENCRYPTION).unwrap_or(0) as u8 & 0x07,
                            ipv6: None,
                            server: None,
                        };
                        if !self.e.add_source(&file, &src, None) {
                            continue;
                        }
                        n += 1;
                    }
                }
                if n > 0 {
                    tracing::debug!("Kad: {n} new sources for {file}");
                }
            }
            _ => {}
        }
    }

    fn start(&mut self, target: KadId, kind: u8, action: Action) {
        if self.jobs.iter().any(|j| j.lookup.target == target) {
            return;
        }
        let seeds = self.table.closest(&target, 50);
        self.jobs.push(Job {
            lookup: Lookup::new(target, kind, seeds),
            action,
            answers: 0,
        });
    }

    async fn command(&mut self, c: Cmd) {
        match c {
            Cmd::Search(id, q) => {
                let words = q.keywords();
                let Some(word) = words
                    .iter()
                    .filter(|w| w.len() >= 3)
                    .max_by_key(|w| w.len())
                    .or(words.first())
                else {
                    self.e.add_results(id, [], true);
                    return;
                };
                let target = KadId::from_keyword(word);
                // A newer search for the same keyword replaces the old one.
                if let Some(j) = self.jobs.iter().position(|j| j.lookup.target == target) {
                    if let Action::Keyword { search, .. } = self.jobs[j].action {
                        self.e.add_results(search, [], true);
                    }
                    self.jobs.remove(j);
                }
                self.start(
                    target,
                    FIND_VALUE,
                    Action::Keyword {
                        search: id,
                        expr: q.encode_expr(true),
                    },
                );
            }
            Cmd::FindSources(file, size) => self.start(
                KadId::from_md4(&file),
                FIND_VALUE,
                Action::Sources {
                    file,
                    size,
                    notes: false,
                },
            ),
            Cmd::FindNotes(file, size) => {
                let target = KadId::from_md4(&file);
                match self.jobs.iter_mut().find(|j| j.lookup.target == target) {
                    Some(Job {
                        action: Action::Sources { notes, .. },
                        ..
                    }) => *notes = true,
                    Some(_) => {}
                    None => self.start(
                        target,
                        FIND_VALUE,
                        Action::Sources {
                            file,
                            size,
                            notes: true,
                        },
                    ),
                }
            }
            Cmd::NotesChanged(file) => {
                self.published.remove(&KadId::from_md4(&file));
                self.queue_publish();
            }
            Cmd::Publish => self.queue_publish(),
            Cmd::Bootstrap(data) => {
                self.load_nodes(&data);
                self.bootstrap().await;
            }
            Cmd::Save => self.save(),
            Cmd::TestPorts => {
                if self.table.alive() >= 3 {
                    self.check_firewall().await;
                    self.update_status();
                }
            }
            Cmd::FwAck(ip) => self.fw_ack(ip),
            Cmd::BuddyUp => {
                if let OwnBuddy::Connecting(_, udp) = self.buddy {
                    self.buddy = OwnBuddy::Up(udp);
                    self.e.state().buddy = Some(udp);
                    self.e.log(
                        "info",
                        "Kad: found a buddy; other users can now reach you through it".into(),
                    );
                    // Republish our sources with the buddy's address.
                    self.published.clear();
                    self.queue_publish();
                }
            }
            Cmd::BuddyDown => {
                if self.buddy != OwnBuddy::None {
                    tracing::debug!("Kad: buddy link closed");
                }
                self.buddy = OwnBuddy::None;
                self.buddy_contact = None;
                self.e.state().buddy = None;
                self.next_buddy_search = Instant::now() + Duration::from_secs(60);
            }
            Cmd::BuddyRefresh => {
                let due = self
                    .last_find_buddy
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(45));
                if let (OwnBuddy::Up(udp), Some(c), true) =
                    (self.buddy, self.buddy_contact.clone(), due)
                {
                    self.last_find_buddy = Some(Instant::now());
                    let req = KadMsg::FindBuddyReq {
                        target: KadId(!self.me.0),
                        user: KadId::from_md4(&self.e.user_hash),
                        tcp_port: self.e.public_tcp_port(),
                        options: 0b011 | self.e.natt.get().map_or(0, |_| crate::natt::TRANSPORTS),
                    };
                    self.send(udp, Some(&c), &req).await;
                }
            }
            Cmd::FirewallUdp { to, error, key } => {
                let p = KadMsg::FirewallUdp {
                    error,
                    port: to.port(),
                }
                .encode();
                let Ok(p) = p else { return };
                let mut bytes = p.encode_udp();
                if key != 0 {
                    let [marker, r1, r2] = util::random_bytes();
                    bytes = crypt::encrypt_kad(
                        &bytes,
                        &KadKey::Receiver(key),
                        key,
                        self.verify_key(*to.ip()),
                        marker,
                        u16::from_le_bytes([r1, r2]),
                    );
                }
                let _ = self.sock.send_to(&bytes, to).await;
            }
            Cmd::SendUdp(to, bytes) => self.send_raw(&bytes, to).await,
            Cmd::FwChecked { udp, ok } => {
                self.fw_serving = self.fw_serving.saturating_sub(1);
                if ok {
                    let c = self.contact_at(udp);
                    self.send(udp, c.as_ref(), &KadMsg::FirewalledRes { ip: *udp.ip() })
                        .await;
                }
            }
            Cmd::Callback { addr, buddy, file } => {
                let mut w = Writer::new();
                w.bytes(&buddy);
                KadId::from_md4(&file).write(&mut w);
                w.u16(self.e.public_tcp_port());
                let p = Packet::new(
                    openmule_proto::opcodes::proto::KADEMLIA,
                    openmule_proto::opcodes::kad::CALLBACK_REQ,
                    w.into_inner(),
                );
                // eMule sends these plain: the buddy's Kad version is unknown.
                let _ = self.sock.send_to(&p.encode_udp(), addr).await;
                tracing::debug!("Kad: asked buddy {addr} for a callback for {file}");
            }
        }
    }

    /// Queues source + keyword publishing for files not published recently.
    fn queue_publish(&mut self) {
        if self.firewalled() && !self.udp_open() && !matches!(self.buddy, OwnBuddy::Up(_)) {
            return; // nobody could connect to the sources we would publish
        }
        let now = Instant::now();
        let (files, my_notes) = {
            let st = self.e.state();
            let files: Vec<(Md4Hash, String, u64)> = st
                .shared
                .values()
                .map(|f| (f.hash, f.name.clone(), f.size))
                .collect();
            (files, st.my_notes.clone())
        };
        let mut by_word: HashMap<String, Vec<kp::Answer>> = HashMap::new();
        for (hash, name, size) in &files {
            let id = KadId::from_md4(hash);
            if self
                .published
                .get(&id)
                .is_none_or(|t| now.duration_since(*t) > REPUBLISH)
            {
                self.published.insert(id, now);
                let notes = my_notes.get(hash).map_or_else(Vec::new, |n| {
                    let mut t = vec![Tag::id(kt::FILENAME, TagValue::Str(name.clone()))];
                    if n.rating > 0 {
                        t.push(Tag::id(kt::FILERATING, TagValue::U8(n.rating)));
                    }
                    if !n.comment.is_empty() {
                        t.push(Tag::id(kt::DESCRIPTION, TagValue::Str(n.comment.clone())));
                    }
                    t.push(size_tag(*size));
                    t
                });
                self.publish_queue
                    .push_back((id, Action::PublishSource { size: *size, notes }));
            }
            for w in keywords(name) {
                let mut tags = vec![
                    Tag::id(kt::FILENAME, TagValue::Str(name.clone())),
                    size_tag(*size),
                    Tag::id(kt::SOURCES, TagValue::U32(1)),
                ];
                let ty = msg::file_type(name);
                if !ty.is_empty() {
                    tags.push(Tag::id(kt::FILETYPE, TagValue::Str(ty.into())));
                }
                by_word.entry(w).or_default().push((id, tags));
            }
        }
        for (w, mut entries) in by_word {
            // Which files fit when there are too many: others each time.
            let n = util::random_u32() as usize % entries.len();
            entries.rotate_left(n);
            let key = KadId::from_keyword(&w);
            if self
                .published
                .get(&key)
                .is_none_or(|t| now.duration_since(*t) > REPUBLISH)
            {
                self.published.insert(key, now);
                self.publish_queue
                    .push_back((key, Action::PublishKeyword { entries }));
            }
        }
    }

    fn fw_ack(&mut self, ip: Ipv4Addr) {
        if self.fw_asked.contains_key(&ip) && self.fw_acks.insert(ip) {
            tracing::debug!(
                "Kad: TCP firewall check passed via {ip} ({}/{FW_CHECKS})",
                self.fw_acks.len()
            );
            self.update_status();
        }
    }

    async fn bootstrap(&mut self) {
        let mut targets: Vec<Contact> = self.table.closest(&self.me, 30);
        if targets.len() < 10 {
            targets.extend(self.seeds.iter().take(40).cloned());
        }
        for c in targets {
            let addr = SocketAddrV4::new(c.ip, c.udp_port);
            self.hello(addr, Some(&c)).await;
        }
        for c in self.seeds.iter().take(3).cloned().collect::<Vec<_>>() {
            self.send(
                SocketAddrV4::new(c.ip, c.udp_port),
                Some(&c),
                &KadMsg::BootstrapReq,
            )
            .await;
        }
    }

    fn update_status(&mut self) {
        let (contacts, alive) = (self.table.len(), self.table.alive());
        let firewalled = self.firewalled();
        // Without enough answers, a test has failed only once it had its time.
        let over = self
            .fw_started
            .is_some_and(|t| t.elapsed() > crate::diagnosis::TEST_TIME);
        let test = |acks| (acks >= FW_OPEN || over).then_some(acks >= FW_OPEN);
        let changed = {
            let mut st = self.e.state();
            let was = st.kad.connected;
            st.kad = KadStatus {
                enabled: true,
                connected: alive >= 3,
                firewalled,
                udp_firewalled: !self.udp_open(),
                contacts,
                alive,
                tcp_test: test(self.fw_acks.len()),
                udp_test: test(self.udp_acks.len()),
            };
            was != (alive >= 3)
        };
        if changed {
            self.e.emit(Event::Kad {
                connected: alive >= 3,
                contacts,
                firewalled,
            });
            if alive >= 3 {
                self.e
                    .log("info", format!("Kad connected ({alive} live contacts)"));
                self.start(self.me, FIND_NODE, Action::FindNode);
                self.fw_started = None; // check soon
            }
        }
    }

    async fn tick(&mut self, n: u64) {
        if n == 1 || (self.table.alive() < 3 && n.is_multiple_of(60)) {
            self.bootstrap().await;
        }
        // Lost hellos count as failures.
        let now = Instant::now();
        let lost: Vec<(SocketAddrV4, Option<KadId>)> = self
            .hellos
            .iter()
            .filter(|(_, (_, t))| now.duration_since(*t) > Duration::from_secs(10))
            .map(|(a, (id, _))| (*a, *id))
            .collect();
        for (a, id) in lost {
            self.hellos.remove(&a);
            if let Some(id) = id {
                self.table.failed(&id);
            }
        }
        // Drive lookups.
        let mut sends = Vec::new();
        let mut finished = Vec::new();
        for (i, j) in self.jobs.iter_mut().enumerate() {
            let (next, lost) = j.lookup.step();
            for id in lost {
                self.table.failed(&id);
            }
            for c in next {
                sends.push((c, j.lookup.kind, j.lookup.target));
            }
            let enough = match j.action {
                Action::Keyword { .. } => j.answers >= 300,
                Action::Sources { .. } => j.answers >= 100,
                Action::PublishSource { .. } | Action::PublishKeyword { .. } => {
                    j.lookup.acted.len() >= K
                }
                Action::FindBuddy => self.buddy != OwnBuddy::None || j.lookup.acted.len() >= 10,
                Action::FindNode => false,
            };
            if enough
                || j.lookup.started.elapsed() > LOOKUP_TIME
                || (j.lookup.exhausted() && j.lookup.started.elapsed() > Duration::from_secs(5))
            {
                finished.push(i);
            }
        }
        for (c, kind, target) in sends {
            let addr = SocketAddrV4::new(c.ip, c.udp_port);
            self.asked.insert(addr, (c.id, Instant::now()));
            self.send(
                addr,
                Some(&c),
                &KadMsg::Req {
                    kind,
                    target,
                    receiver: c.id,
                },
            )
            .await;
        }
        for i in finished.into_iter().rev() {
            let j = self.jobs.remove(i);
            if let Action::Keyword { search, .. } = j.action {
                self.e.add_results(search, [], true);
            }
        }
        // Publishing: one new store lookup per second, a few at a time.
        if n.is_multiple_of(2) && self.table.alive() >= 3 {
            let active = self
                .jobs
                .iter()
                .filter(|j| {
                    matches!(
                        j.action,
                        Action::PublishSource { .. } | Action::PublishKeyword { .. }
                    )
                })
                .count();
            if active < 5
                && let Some((target, action)) = self.publish_queue.pop_front()
            {
                self.start(target, STORE, action);
            }
        }
        if n.is_multiple_of(120) {
            // Keep the table fresh: ping some quiet contacts, refresh a random region.
            for c in self.table.stale(Duration::from_secs(15 * 60), 10) {
                self.hello(SocketAddrV4::new(c.ip, c.udp_port), Some(&c))
                    .await;
            }
            self.start(
                KadId(u128::from(util::random_u32()) << 96 | u128::from(util::random_u32())),
                FIND_NODE,
                Action::FindNode,
            );
            self.asked.retain(|_, (_, t)| t.elapsed() < LOOKUP_TIME);
            // Not `now - REPUBLISH`: that panics on Windows soon after boot.
            self.index.retain(|_, v| {
                v.retain(|(_, _, t)| t.elapsed() < REPUBLISH);
                !v.is_empty()
            });
        }
        if n.is_multiple_of(1200) {
            self.save();
            self.queue_publish();
        }
        if n.is_multiple_of(10) {
            self.update_status();
        }
        // Firewalled with no buddy: look for one every 20 minutes.
        if self.table.alive() >= 3 && n.is_multiple_of(20) {
            if let OwnBuddy::Connecting(t, _) = self.buddy
                && t.elapsed() > Duration::from_secs(60)
            {
                self.buddy = OwnBuddy::None;
            }
            if self.buddy == OwnBuddy::None
                && self.firewalled()
                && !self.udp_open()
                && Instant::now() >= self.next_buddy_search
            {
                self.next_buddy_search = Instant::now() + Duration::from_secs(20 * 60);
                tracing::debug!("Kad: firewalled, looking for a buddy");
                self.start(KadId(!self.me.0), FIND_VALUE, Action::FindBuddy);
            }
        }
        // First check 10 s after connecting (the table needs live v7+ contacts), then hourly.
        if self.table.alive() >= 3
            && n.is_multiple_of(20)
            && self.fw_started.is_none_or(|t| t.elapsed() > FW_RECHECK)
        {
            self.check_firewall().await;
        }
    }
}

/// Entries grouped to fit in datagrams of about `max` bytes, 50 at most in each.
fn split(entries: Vec<kp::Answer>, max: usize) -> Vec<Vec<kp::Answer>> {
    let mut out: Vec<Vec<kp::Answer>> = Vec::new();
    let mut size = 0;
    for e in entries {
        let n = 17
            + e.1
                .iter()
                .map(|t| {
                    let name = match &t.name {
                        openmule_proto::tag::TagName::Id(_) => 1,
                        openmule_proto::tag::TagName::Str(s) => s.len(),
                    };
                    let value = match &t.value {
                        TagValue::Str(s) => 2 + s.len(),
                        TagValue::Blob(b) | TagValue::Bsob(b) => 4 + b.len(),
                        _ => 16,
                    };
                    3 + name + value
                })
                .sum::<usize>();
        match out.last_mut() {
            Some(v) if size + n <= max && v.len() < 50 => {
                size += n;
                v.push(e);
            }
            _ => {
                size = n;
                out.push(vec![e]);
            }
        }
    }
    out
}

/// Notes for a file live under its ID too; keep them apart from its sources in our index.
fn notes_key(target: KadId) -> KadId {
    KadId(target.0 ^ 0x4e4f_5445_5300_0000_0000_0000_0000_0000)
}

fn size_tag(size: u64) -> Tag {
    Tag::id(
        kt::FILESIZE,
        if size > u64::from(u32::MAX) {
            TagValue::U64(size)
        } else {
            TagValue::U32(size as u32)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_split() {
        assert_eq!(
            keywords("The.Big-File (2024) v1.mp4"),
            ["the", "big", "file", "2024", "mp4"]
        );
    }

    #[test]
    fn publishes_are_split_to_fit_datagrams() {
        let entries: Vec<kp::Answer> = (0..500u128)
            .map(|i| {
                let name = TagValue::Str(format!("a rather long file name, number {i}.mkv"));
                (
                    KadId(i),
                    vec![Tag::id(kt::FILENAME, name), size_tag(i as u64)],
                )
            })
            .collect();
        let parts = split(entries.clone(), 4000);
        assert!(parts.len() > 1);
        for p in &parts {
            let msg = KadMsg::PublishKeyReq {
                target: KadId(1),
                entries: p.clone(),
            };
            assert!(p.len() <= 50 && msg.encode().unwrap().encode_udp().len() < 5000);
        }
        assert_eq!(parts.concat(), entries, "nothing lost or reordered");
    }
}
