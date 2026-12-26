//! Client↔client sessions. One TCP connection can carry both directions:
//! we download from the peer and/or the peer downloads from us.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr, SocketAddrV4};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::sui;
use openmule_proto::aich::{self, AichHash};
use openmule_proto::io::Reader;
use openmule_proto::msg::{self, PeerHello, RequestParts, SendingPart};
use openmule_proto::opcodes::{client as op, emule, proto};
use openmule_proto::packet::Packet;
use openmule_proto::{Md4Hash, PARTSIZE};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{sleep_until, timeout};

use crate::conn::{self, ConnReader, ConnWriter};
use crate::download::{SourceState, Status};
use crate::{Engine, SessionInfo};

#[derive(Debug)]
pub enum Cmd {
    /// An upload slot became free for this peer.
    Grant,
    /// Send this packet as is (buddy relays).
    Send(Packet),
    /// Send a chat message.
    Message(String),
    /// Ask for the peer's shared files, for this search.
    Browse(u32),
    /// Download this file from the peer too.
    Download(Md4Hash),
}

/// This connection is a Kad buddy link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Buddy {
    /// We are firewalled; the peer relays callbacks to us.
    Ours,
    /// The peer is firewalled; we relay callbacks to it.
    Serving,
}

/// Buddies ping each other every 10 minutes; a link idle much longer is dead.
const BUDDY_PING: Duration = Duration::from_secs(10 * 60);
const BUDDY_IDLE: Duration = Duration::from_secs(30 * 60);

const CHUNK: usize = 10 * 1024;
const IDLE: Duration = Duration::from_secs(120);
/// How long a downloader may stay silent after repeating a block we already sent.
const REPEAT_WAIT: Duration = Duration::from_secs(5);
/// How long to wait before asking a source again (eMule uses ~29 min for UDP reasks).
const REASK: Duration = Duration::from_secs(20 * 60);
/// eMule MIN_REQUESTTIME: the shortest interval between two asks for the same file.
const MIN_REQUEST_TIME: Duration = Duration::from_secs(590);

pub async fn listen(e: Engine, l: TcpListener) {
    let mut shutdown = e.shutdown.subscribe();
    loop {
        let (s, addr) = tokio::select! {
            r = l.accept() => match r {
                Ok(x) => x,
                Err(err) => {
                    tracing::warn!("accept: {err}");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
            },
            _ = shutdown.changed() => return,
        };
        let max = e.limits().max_connections;
        let (blocked, full) = {
            let mut st = e.state();
            if let (SocketAddr::V6(from), Ok(SocketAddr::V6(to))) = (addr, s.local_addr()) {
                st.ipv6.inbound(from.ip(), to.ip());
            }
            (st.blocked_addr(&addr), st.sessions.len() >= max + 20)
        };
        if blocked || full {
            continue;
        }
        let e = e.clone();
        tokio::spawn(async move {
            let own = e.user_hash;
            let plain_ok = !e.cfg().require_obfuscation;
            match timeout(Duration::from_secs(20), conn::accept(s, &own, plain_ok)).await {
                Ok(Ok((rd, wr))) => {
                    let _ = Session::new(e, addr, None, false).run(rd, wr).await;
                }
                _ => tracing::debug!("handshake with {addr} failed"),
            }
        });
    }
}

/// Outgoing connections without the crypt layer, refused when obfuscation is required.
fn plain_allowed(e: &Engine, crypt: Option<&Md4Hash>) -> io::Result<()> {
    if crypt.is_none() && e.cfg().require_obfuscation {
        return Err(io::Error::other(
            "obfuscation is required and this peer cannot",
        ));
    }
    Ok(())
}

/// Connects to a peer, optionally to download `file`.
pub async fn connect(e: Engine, addr: SocketAddr, file: Option<Md4Hash>, crypt: Option<Md4Hash>) {
    let mode = if crypt.is_some() {
        "obfuscated"
    } else {
        "plain"
    };
    tracing::debug!("connecting to {addr} ({mode})");
    let res = async {
        plain_allowed(&e, crypt.as_ref())?;
        let s = timeout(Duration::from_secs(15), e.dial(addr))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "connect timeout"))??;
        timeout(Duration::from_secs(20), conn::connect(s, crypt.as_ref()))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "handshake timeout"))?
    }
    .await;
    match res {
        Ok((rd, wr)) => {
            let _ = Session::new(e, addr, file, true).run(rd, wr).await;
        }
        Err(err) => {
            tracing::debug!("connect {addr}: {err}");
            if let Some(f) = file {
                e.set_source(&f, addr, crate::ipv6::peer_id(&addr), |s| {
                    s.state = SourceState::Failed;
                    s.failures += 1;
                    s.next_try =
                        Instant::now() + Duration::from_secs(60 * u64::from(s.failures.min(30)));
                });
            }
        }
    }
}

/// Firewall checks over TCP: connect, exchange hellos and send `req`. Answers a Kad TCP
/// check with `OP_KAD_FWTCPCHECK_ACK` (as eMule 0.49a+ expects), or asks a node to probe
/// our UDP port with `OP_FWCHECKUDPREQ`. Returns whether it worked.
pub async fn fw_check(e: Engine, addr: SocketAddrV4, crypt: Option<Md4Hash>, req: Packet) -> bool {
    let res = async {
        plain_allowed(&e, crypt.as_ref())?;
        let s = timeout(Duration::from_secs(15), e.dial(addr.into())).await??;
        let (mut rd, mut wr) =
            timeout(Duration::from_secs(20), conn::connect(s, crypt.as_ref())).await??;
        wr.send(&e.hello_info((*addr.ip()).into()).packet(false))
            .await?;
        loop {
            let p = timeout(Duration::from_secs(30), rd.recv()).await??;
            if (p.proto, p.opcode) == (proto::EDONKEY, op::HELLOANSWER) {
                break;
            }
        }
        wr.send(&req).await?;
        // Give the packet time to leave before the socket closes.
        tokio::time::sleep(Duration::from_secs(2)).await;
        io::Result::Ok(())
    }
    .await;
    tracing::debug!("Kad firewall check of {addr}: {res:?}");
    res.is_ok()
}

/// Connects to the node that agreed to be our Kad buddy and keeps the link up.
pub async fn connect_buddy(e: Engine, addr: SocketAddrV4, crypt: Option<Md4Hash>) {
    let res = async {
        plain_allowed(&e, crypt.as_ref())?;
        let s = timeout(Duration::from_secs(15), e.dial(addr.into())).await??;
        timeout(Duration::from_secs(20), conn::connect(s, crypt.as_ref())).await?
    }
    .await;
    match res {
        Ok((rd, wr)) => {
            let mut s = Session::new(e.clone(), addr.into(), None, true);
            s.buddy = Some(Buddy::Ours);
            let _ = s.run(rd, wr).await;
        }
        Err(err) => tracing::debug!("buddy {addr}: {err}"),
    }
    let _ = e.kad_tx.send(crate::kad::Cmd::BuddyDown);
}

/// Runs a session over a NAT-T stream. The dialler speaks first, as over TCP.
pub(crate) async fn natt_session(
    e: Engine,
    addr: SocketAddr,
    rd: conn::ConnReader,
    wr: conn::ConnWriter,
    outgoing: bool,
) {
    let mut s = Session::new(e, addr, None, outgoing);
    s.natt = true;
    let _ = s.run(rd, wr).await;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dl {
    None,
    Asking,
    Hashset,
    Queued,
    Downloading,
}

struct Session {
    e: Engine,
    sid: u64,
    /// The peer's listening address.
    addr: SocketAddr,
    outgoing: bool,
    /// Over a NAT-T stream: the peer is a LowID we matched by its ID, either way.
    natt: bool,
    peer: PeerHello,
    /// Source key: the peer's client ID as servers report it.
    src_id: u32,
    dl_file: Option<Md4Hash>,
    dl: Dl,
    avail: Option<Vec<bool>>,
    requested: Vec<Range<u64>>,
    asked_sources: bool,
    /// Queued at the peer and kept there with UDP reasks.
    udp_reask: bool,
    /// Set once our download role ended: close as soon as the peer needs nothing either.
    auto_close: bool,
    up_file: Option<Md4Hash>,
    up_pending: VecDeque<Range<u64>>,
    /// Blocks already queued in this session; downloaders may repeat them.
    up_seen: VecDeque<(u64, u64)>,
    /// A repeated block was ignored since `up_seen` was last cleared.
    up_repeat: bool,
    /// Last time we sent a block or ignored one.
    up_last: tokio::time::Instant,
    up_handle: Option<(PathBuf, File)>,
    deadline: tokio::time::Instant,
    buddy: Option<Buddy>,
    /// Secure identification: the challenge we sent, the one we must sign, what the
    /// peer asked for, and its public key.
    sui_sent: u32,
    sui_recv: u32,
    sui_want: u8,
    peer_key: Vec<u8>,
    /// The AICH master hash the peer has for `dl_file`, and the part whose
    /// recovery data we asked it for.
    peer_aich: Option<AichHash>,
    aich_req: Option<(Md4Hash, u64)>,
    /// The search the peer's shared files go to, and the answers still to come.
    browse: Option<(u32, usize)>,
    /// Questions about our shared files: how many, and those from a friend who has yet to
    /// prove who they are.
    shares_asked: u32,
    shares_held: Vec<Packet>,
}

/// Waits for the upload limiter, except for LAN peers, which do not use the internet link.
async fn up_turn(e: &Engine, addr: SocketAddr) {
    if !e.state().is_lan_addr(&addr) {
        e.up_limit.acquire(CHUNK).await;
    }
}

impl Session {
    fn new(e: Engine, addr: SocketAddr, dl_file: Option<Md4Hash>, outgoing: bool) -> Self {
        Self {
            sid: e.new_sid(),
            e,
            addr,
            outgoing,
            natt: false,
            peer: PeerHello::default(),
            src_id: crate::ipv6::peer_id(&addr),
            dl_file,
            dl: Dl::None,
            avail: None,
            requested: Vec::new(),
            asked_sources: false,
            udp_reask: false,
            auto_close: false,
            up_file: None,
            up_pending: VecDeque::new(),
            up_seen: VecDeque::new(),
            up_repeat: false,
            up_last: tokio::time::Instant::now(),
            up_handle: None,
            deadline: tokio::time::Instant::now() + IDLE,
            buddy: None,
            sui_sent: 0,
            sui_recv: 0,
            sui_want: 0,
            peer_key: Vec::new(),
            peer_aich: None,
            aich_req: None,
            browse: None,
            shares_asked: 0,
            shares_held: Vec::new(),
        }
    }

    async fn run(mut self, mut rd: ConnReader, mut wr: ConnWriter) -> io::Result<()> {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let res = self.handshake(&mut rd, &mut wr).await;
        if let Err(err) = res {
            tracing::debug!("handshake with {} failed: {err}", self.addr);
            self.give_up_source(SourceState::Failed);
            self.cleanup();
            return Err(err);
        }
        let mut elsewhere = Vec::new();
        {
            let mut st = self.e.state();
            for cmd in st.outbox.remove(&self.peer.user_hash).unwrap_or_default() {
                let _ = tx.send(cmd);
            }
            // Whoever else we looked for at this address is not here any more.
            if self.outgoing {
                let users: Vec<_> = (st.outbox.keys())
                    .filter(|u| st.address_of(u) == Some(self.addr))
                    .copied()
                    .collect();
                for u in users {
                    elsewhere.push((u, st.outbox.remove(&u).unwrap_or_default()));
                }
            }
            st.sessions.insert(
                self.sid,
                SessionInfo {
                    addr: self.addr,
                    user_hash: Some(self.peer.user_hash),
                    nick: self.peer.nick.clone(),
                    software: self.peer.software(),
                    tx,
                    outgoing: self.outgoing,
                },
            );
        }
        for (user, cmds) in elsewhere {
            self.e.undelivered(user, cmds);
        }
        if self.buddy == Some(Buddy::Ours) {
            let _ = self.e.kad_tx.send(crate::kad::Cmd::BuddyUp);
        }
        // A queued client reconnecting (or called back by us) can now get its slot here.
        let crypt = self.peer.supports_crypt();
        self.e
            .state()
            .uploads
            .attach(&self.peer.user_hash, self.sid, crypt);
        let res = match self.sui_start(&mut wr).await {
            Ok(()) => self.main(&mut rd, &mut wr, &mut rx).await,
            err => err,
        };
        tracing::debug!(
            "session with {} ({}) ended: {res:?}",
            self.addr,
            self.peer.nick
        );
        self.cleanup();
        let left = std::iter::from_fn(|| rx.try_recv().ok());
        self.e.undelivered(self.peer.user_hash, left);
        res
    }

    async fn handshake(&mut self, rd: &mut ConnReader, wr: &mut ConnWriter) -> io::Result<()> {
        let hello = self.e.hello_info(self.addr.ip());
        if self.outgoing {
            wr.send(&hello.packet(false)).await?;
        }
        loop {
            let p = timeout(Duration::from_secs(30), rd.recv())
                .await
                .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "no hello"))??;
            match (p.proto, p.opcode, self.outgoing) {
                (proto::EDONKEY, op::HELLOANSWER, true) => {
                    self.peer = PeerHello::decode(&p.payload, true).map_err(invalid)?;
                    break;
                }
                (proto::EDONKEY, op::HELLO, false) => {
                    self.peer = PeerHello::decode(&p.payload, false).map_err(invalid)?;
                    wr.send(&hello.packet(true)).await?;
                    break;
                }
                _ => {}
            }
        }
        if self.peer.user_hash == self.e.user_hash {
            return Err(io::Error::other("connected to ourselves"));
        }
        let software = format!("{} {}", self.peer.software(), self.peer.mod_name);
        if self.e.judge(
            self.addr.ip(),
            self.peer.user_hash,
            &self.peer.nick,
            &software,
        ) {
            return Err(io::Error::other("banned by protection rules"));
        }
        if !self.outgoing || self.natt {
            self.addr.set_port(self.peer.tcp_port);
            self.src_id = crate::ipv6::peer_id(&self.addr);
            // A low-ID source calling us back after our server callback request.
            let cb = self.e.state().callbacks.remove(&self.peer.client_id);
            if let Some((file, _)) = cb {
                self.src_id = self.peer.client_id;
                self.dl_file = Some(file);
            }
            // A firewalled Kad source calling us back after a request through its buddy.
            let cb = self.e.state().kad_callbacks.remove(&self.peer.user_hash);
            if let Some((file, id, _)) = cb {
                self.src_id = id;
                self.dl_file = Some(file);
            }
            // The firewalled node we agreed to be a buddy for.
            let serving = {
                let mut st = self.e.state();
                let ok = st.buddy_serving.is_none()
                    && st
                        .buddy_pending
                        .take_if(|(ip, user, t)| {
                            IpAddr::V4(*ip) == self.addr.ip()
                                && *user == self.peer.user_hash
                                && t.elapsed() < Duration::from_secs(120)
                        })
                        .is_some();
                if ok {
                    st.buddy_serving = Some(self.sid);
                }
                ok
            };
            if serving {
                self.buddy = Some(Buddy::Serving);
                tracing::info!("now the Kad buddy of {}", self.addr);
            }
        }
        self.start_download(wr).await
    }

    /// Asks for `dl_file`, if any, now that we know who the peer is.
    async fn start_download(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        let (software, user, crypt) = (
            self.peer.software(),
            self.peer.user_hash,
            self.peer.supports_crypt(),
        );
        if let Some(f) = self.dl_file {
            let (udp_port, udp_version) = (self.peer.udp_port, self.peer.udp_version());
            self.e.set_source(&f, self.addr, self.src_id, |s| {
                s.software = software;
                s.user_hash = Some(user);
                s.obfuscation = crypt;
                s.state = SourceState::Asking;
                s.udp_port = udp_port;
                s.udp_version = udp_version;
                s.reask_sent = None;
            });
            self.ask_file(wr).await?;
        }
        Ok(())
    }

    async fn main(
        &mut self,
        rd: &mut ConnReader,
        wr: &mut ConnWriter,
        rx: &mut mpsc::UnboundedReceiver<Cmd>,
    ) -> io::Result<()> {
        let mut shutdown = self.e.shutdown.subscribe();
        let mut ping = tokio::time::interval(BUDDY_PING);
        ping.tick().await;
        if self.buddy.is_some() {
            self.touch();
        }
        loop {
            if self.buddy.is_none()
                && self.auto_close
                && self.dl_file.is_none()
                && !self.uploading()
                && self.done_with_peer()
            {
                return Ok(());
            }
            tokio::select! {
                p = rd.recv() => {
                    let p = p?;
                    self.touch();
                    self.handle(wr, p).await?;
                }
                c = rx.recv() => match c {
                    Some(Cmd::Grant) => {
                        wr.send(&Packet::new(proto::EDONKEY, op::ACCEPTUPLOADREQ, Vec::new())).await?;
                        self.touch();
                    }
                    Some(Cmd::Send(p)) => wr.send(&p).await?,
                    Some(Cmd::Message(text)) => {
                        wr.send(&msg::message(&text)).await?;
                        self.touch();
                    }
                    // Busy with another file: this one waits like any other source.
                    Some(Cmd::Download(f)) => if self.dl_file.is_none() {
                        self.dl_file = Some(f);
                        self.start_download(wr).await?;
                        self.touch();
                    },
                    Some(Cmd::Browse(id)) => {
                        self.browse_done();
                        self.browse = Some((id, 1));
                        // Clients older than eMule's extensions have one flat list.
                        let ask = if self.peer.emule_version != 0 {
                            op::ASKSHAREDDIRS
                        } else {
                            op::ASKSHAREDFILES
                        };
                        wr.send(&Packet::new(proto::EDONKEY, ask, Vec::new())).await?;
                        self.touch();
                    }
                    None => return Ok(()),
                },
                _ = up_turn(&self.e, self.addr), if !self.up_pending.is_empty() => {
                    self.pump(wr).await?;
                    self.touch();
                }
                _ = sleep_until(self.up_last + REPEAT_WAIT), if self.up_repeat && self.up_pending.is_empty() => {
                    self.restart_upload(wr).await?;
                }
                _ = ping.tick(), if self.buddy == Some(Buddy::Ours) => {
                    wr.send(&Packet::new(proto::EMULE, emule::BUDDYPING, Vec::new())).await?;
                    let _ = self.e.kad_tx.send(crate::kad::Cmd::BuddyRefresh);
                }
                _ = sleep_until(self.deadline) => return Err(io::Error::new(io::ErrorKind::TimedOut, "idle")),
                _ = shutdown.changed() => return Ok(()),
            }
        }
    }

    fn touch(&mut self) {
        // While queued at the peer we wait for its slot on this connection, unless UDP
        // reasks keep our place.
        let wait = if self.buddy.is_some() {
            BUDDY_IDLE
        } else if self.dl == Dl::Queued && !self.udp_reask {
            REASK
        } else {
            IDLE
        };
        self.deadline = tokio::time::Instant::now() + wait;
    }

    /// No reason to keep an idle connection: nothing to download, and the
    /// peer is neither uploading from us nor waiting in our queue.
    fn done_with_peer(&self) -> bool {
        let st = self.e.state();
        !st.uploads.is_active(self.sid)
            && !st.uploads.waiting.iter().any(|w| w.sid == Some(self.sid))
            && self.up_file.is_none()
            && self.browse.is_none()
            && !st.chatting(&self.peer.user_hash)
    }

    /// Asks the peer to prove its identity once both hellos are through.
    async fn sui_start(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        // Credits unused for months are dropped: this client is still around.
        if let Some(c) = self.e.state().credits.get_mut(&self.peer.user_hash) {
            c.last_seen = crate::util::unix_now();
        }
        if self.e.sui.is_none() || self.peer.secure_ident() == 0 {
            self.friend_seen();
            return Ok(());
        }
        let user = self.peer.user_hash;
        let want = {
            let mut st = self.e.state();
            let key = st
                .credits
                .get(&user)
                .map(|c| c.public_key.clone())
                .unwrap_or_default();
            st.ident.entry(user).or_insert(false);
            if key.is_empty() {
                sui::KEY_AND_SIGNATURE_NEEDED
            } else {
                self.peer_key = key;
                sui::SIGNATURE_NEEDED
            }
        };
        self.sui_sent = crate::util::random_u32() | 1;
        let mut b = vec![want];
        b.extend_from_slice(&self.sui_sent.to_le_bytes());
        wr.send(&Packet::new(proto::EMULE, emule::SECIDENTSTATE, b))
            .await
    }

    /// Sends our signature once we have both the peer's challenge and its key.
    async fn sui_sign(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        let Some(id) = &self.e.sui else { return Ok(()) };
        if self.sui_want == 0 || self.sui_recv == 0 || self.peer_key.is_empty() {
            return Ok(());
        }
        // eMule signs v1 unless the peer only supports v2.
        let ip = (self.peer.secure_ident() & 1 == 0).then(|| {
            let ours = self.e.state().our_id();
            if ours != 0 && !msg::is_low_id(ours) {
                (ours, sui::CIP_LOCAL)
            } else {
                (crate::ipv6::peer_id(&self.addr), sui::CIP_REMOTE)
            }
        });
        let sig = id.sign(&self.peer_key, self.sui_recv, ip);
        self.sui_want = 0;
        let mut b = vec![sig.len() as u8];
        b.extend_from_slice(&sig);
        if let Some((_, kind)) = ip {
            b.push(kind);
        }
        wr.send(&Packet::new(proto::EMULE, emule::SIGNATURE, b))
            .await
    }

    fn uploading(&self) -> bool {
        !self.up_pending.is_empty()
    }

    // ------------------------------------------------------------ dispatch

    async fn handle(&mut self, wr: &mut ConnWriter, p: Packet) -> io::Result<()> {
        tracing::trace!(
            "{} <- {}: {:#x}/{:#x} ({} bytes)",
            self.e.cfg().nick,
            self.peer.nick,
            p.proto,
            p.opcode,
            p.payload.len()
        );
        match (p.proto, p.opcode) {
            (proto::EDONKEY, op::HELLO) => {
                wr.send(&self.e.hello_info(self.addr.ip()).packet(true))
                    .await?;
            }
            // ----- the peer downloads from us
            (proto::EDONKEY, op::REQUESTFILENAME) => {
                let hash = read_hash(&p.payload)?;
                let pkt = match self.upload_info(&hash) {
                    Some(u) => msg::filename_answer(&hash, &u.name),
                    None => msg::hash_packet(proto::EDONKEY, op::FILEREQANSNOFIL, &hash, &[]),
                };
                wr.send(&pkt).await?;
                // Our comment and rating for the file, as eMule sends them (OP_FILEDESC).
                let note = (pkt.opcode == op::REQFILENAMEANSWER)
                    .then(|| self.e.state().my_notes.get(&hash).cloned())
                    .flatten();
                if let Some(n) = note {
                    let mut b = vec![n.rating];
                    b.extend_from_slice(&(n.comment.len() as u32).to_le_bytes());
                    b.extend_from_slice(n.comment.as_bytes());
                    wr.send(&Packet::new(proto::EMULE, emule::FILEDESC, b))
                        .await?;
                }
            }
            (proto::EMULE, emule::FILEDESC) => {
                let Some(file) = self.dl_file else {
                    return Ok(());
                };
                let mut r = Reader::new(&p.payload);
                let rating = r.u8().map_err(invalid)?.min(5);
                let len = (r.u32().map_err(invalid)? as usize).min(r.remaining());
                let raw = r.bytes(len).map_err(invalid)?;
                let comment: String = openmule_proto::tag::decode_str(raw)
                    .chars()
                    .take(crate::MAX_COMMENT)
                    .collect();
                let note = crate::Note {
                    by: self.peer.nick.clone(),
                    name: String::new(),
                    rating,
                    comment,
                };
                self.e.add_notes(&file, vec![note]);
            }
            (proto::EDONKEY, op::SETREQFILEID) => {
                let hash = read_hash(&p.payload)?;
                match self.upload_info(&hash) {
                    Some(u) => {
                        self.up_file = Some(hash);
                        let status = msg::encode_part_status(u.parts.as_deref());
                        wr.send(&msg::hash_packet(
                            proto::EDONKEY,
                            op::FILESTATUS,
                            &hash,
                            &status,
                        ))
                        .await?;
                    }
                    None => {
                        wr.send(&msg::hash_packet(
                            proto::EDONKEY,
                            op::FILEREQANSNOFIL,
                            &hash,
                            &[],
                        ))
                        .await?
                    }
                }
            }
            (proto::EDONKEY, op::HASHSETREQUEST) => {
                let hash = read_hash(&p.payload)?;
                if let Some(u) = self.upload_info(&hash)
                    && !u.part_hashes.is_empty()
                {
                    wr.send(&msg::hashset_answer(&hash, &u.part_hashes)).await?;
                }
            }
            (proto::EDONKEY, op::STARTUPLOADREQ) => {
                let hash = if p.payload.len() >= 16 {
                    Some(read_hash(&p.payload)?)
                } else {
                    self.up_file
                };
                let Some(hash) = hash.filter(|h| self.upload_info(h).is_some()) else {
                    return Ok(());
                };
                self.up_file = Some(hash);
                if self.e.refuse_upload(self.addr.ip(), self.peer.user_hash) {
                    return Err(io::Error::other("refused by protection rules"));
                }
                let slots = self.e.limits().upload_slots;
                let res = {
                    let mut st = self.e.state();
                    if let Some(f) = st.shared.get_mut(&hash) {
                        f.requests += 1;
                    }
                    let user = self.peer.user_hash;
                    let mut weights = st.queue_weights();
                    let own = st.ratio(&user) * st.upload_priority(&hash).upload_weight();
                    weights.insert(user, own);
                    let ratios = move |u: &Md4Hash| weights.get(u).copied().unwrap_or(1.0);
                    let lan = st.is_lan_addr(&self.addr);
                    let res = st.uploads.request(
                        self.sid,
                        self.peer.user_hash,
                        &self.peer.nick,
                        &self.peer.software(),
                        self.addr,
                        hash,
                        slots,
                        lan,
                        &ratios,
                    );
                    st.uploads
                        .attach(&user, self.sid, self.peer.supports_crypt());
                    if res.is_ok()
                        && let Some(f) = st.shared.get_mut(&hash)
                    {
                        f.accepted += 1;
                    }
                    res
                };
                match res {
                    Ok(()) => {
                        wr.send(&Packet::new(
                            proto::EDONKEY,
                            op::ACCEPTUPLOADREQ,
                            Vec::new(),
                        ))
                        .await?
                    }
                    Err(rank) if self.peer.emule_version != 0 => {
                        wr.send(&msg::queue_ranking(rank)).await?
                    }
                    Err(rank) => {
                        wr.send(&Packet::new(
                            proto::EDONKEY,
                            op::QUEUERANK,
                            u32::from(rank).to_le_bytes().to_vec(),
                        ))
                        .await?
                    }
                }
            }
            (proto::EDONKEY, op::REQUESTPARTS) | (proto::EMULE, emule::REQUESTPARTS_I64) => {
                let req = RequestParts::decode(&p).map_err(invalid)?;
                if !self.e.state().uploads.is_active(self.sid) {
                    return Ok(());
                }
                let Some(u) = self.upload_info(&req.hash) else {
                    return Ok(());
                };
                self.up_file = Some(req.hash);
                for (s, end) in req.ranges {
                    let ok = s < end && end <= u.size && end - s <= PARTSIZE && !u.missing(s..end);
                    if ok && self.up_seen.contains(&(s, end)) {
                        self.up_repeat = true;
                        self.up_last = tokio::time::Instant::now();
                    } else if ok {
                        self.up_seen.push_back((s, end));
                        if self.up_seen.len() > 64 {
                            self.up_seen.pop_front();
                        }
                        self.up_pending.push_back(s..end);
                    }
                }
            }
            (proto::EDONKEY, op::CANCELTRANSFER) | (proto::EDONKEY, op::END_OF_DOWNLOAD) => {
                self.up_pending.clear();
                self.e.state().uploads.cancel(&self.peer.user_hash);
                self.up_file = None;
            }
            (proto::EMULE, emule::REQUESTSOURCES2) => {
                let mut r = Reader::new(&p.payload);
                r.skip(3).map_err(invalid)?;
                let hash = Md4Hash(r.array().map_err(invalid)?);
                // A peer that declares NAT-T reaches LowIDs through their server.
                let lowids = self.peer.declares_natt();
                let list: Vec<_> = {
                    let st = self.e.state();
                    st.downloads
                        .get(&hash)
                        .map(|d| {
                            d.sources
                                .values()
                                .filter(|s| {
                                    let low = msg::is_low_id(s.client_id);
                                    (!low || (lowids && s.server.is_some() && s.ipv6.is_none()))
                                        && s.client_id != self.src_id
                                })
                                .filter(|s| {
                                    matches!(
                                        s.state,
                                        SourceState::Downloading | SourceState::Queued
                                    )
                                })
                                .take(50)
                                .map(|s| {
                                    let server = s.server.filter(|_| msg::is_low_id(s.client_id));
                                    (s.client_id, s.port, s.user_hash.unwrap_or_default(), server)
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                };
                wr.send(&msg::answer_sources2(&hash, &list)).await?;
            }
            (proto::EDONKEY, op::ASKSHAREDFILES | op::ASKSHAREDDIRS | op::ASKSHAREDFILESDIR) => {
                // Lists are long: nobody needs them this many times.
                self.shares_asked += 1;
                if self.shares_asked > 1000 {
                    return Err(io::Error::other("asks for our shared files too often"));
                }
                if self.sui_sent != 0 && self.e.must_prove(&self.peer.user_hash) {
                    if self.shares_held.len() < 4 {
                        self.shares_held.push(p);
                    }
                } else {
                    self.answer_shares(wr, &p).await?;
                }
            }
            (proto::EDONKEY, op::ASKSHAREDDIRSANS) => {
                let Some((id, _)) = self.browse else {
                    return Ok(());
                };
                let mut dirs = msg::decode_shared_dirs(&p.payload).map_err(invalid)?;
                dirs.truncate(1000);
                for d in &dirs {
                    wr.send(&msg::ask_shared_dir(d)).await?;
                }
                self.browse = Some((id, dirs.len()));
                if dirs.is_empty() {
                    self.browse_done();
                }
            }
            (proto::EDONKEY, op::ASKSHAREDFILESANSWER | op::ASKSHAREDFILESDIRANS) => {
                let Some((id, left)) = &mut self.browse else {
                    return Ok(());
                };
                let files = msg::decode_shared_files(&p).map_err(invalid)?;
                *left = left.saturating_sub(1);
                let done = *left == 0;
                self.e.files_received(*id, files, done);
                if done {
                    self.browse = None;
                }
            }
            (proto::EDONKEY, op::ASKSHAREDDENIEDANS) => {
                if self.browse.is_some() {
                    let nick = &self.peer.nick;
                    self.e.log(
                        "warn",
                        format!("{nick} does not let you see their shared files"),
                    );
                    self.browse_done();
                }
            }
            (proto::EMULE, emule::BUDDYPING) if self.buddy == Some(Buddy::Serving) => {
                wr.send(&Packet::new(proto::EMULE, emule::BUDDYPONG, Vec::new()))
                    .await?;
            }
            (proto::EMULE, emule::REASKCALLBACKTCP) if self.buddy == Some(Buddy::Ours) => {
                // Only NAT-T rendezvous; classic reasks through a buddy are not served.
                crate::natt::on_forwarded(&self.e, &p.payload);
            }
            (proto::EMULE, emule::CALLBACK) if self.buddy == Some(Buddy::Ours) => {
                // Check (our ID, inverted), file ID, requester IP and TCP port.
                let mut r = Reader::new(&p.payload);
                let check = openmule_kad::KadId::read(&mut r).map_err(invalid)?;
                let file = openmule_kad::KadId::read(&mut r).map_err(invalid)?.to_md4();
                let ip = std::net::Ipv4Addr::from(r.u32().map_err(invalid)?);
                let port = r.u16().map_err(invalid)?;
                let known = {
                    let st = self.e.state();
                    st.shared.contains_key(&file) || st.downloads.contains_key(&file)
                };
                if check == self.e.kad_buddy_id() && known {
                    tracing::debug!("buddy callback: connecting to {ip}:{port}");
                    self.e.connect_to(SocketAddrV4::new(ip, port).into());
                }
            }
            (proto::EMULE, emule::SECIDENTSTATE) if p.payload.len() == 5 => {
                self.sui_want = p.payload[0];
                self.sui_recv = u32::from_le_bytes(p.payload[1..5].try_into().unwrap());
                if self.sui_want == sui::KEY_AND_SIGNATURE_NEEDED
                    && let Some(id) = &self.e.sui
                {
                    let mut b = vec![id.public.len() as u8];
                    b.extend_from_slice(&id.public);
                    wr.send(&Packet::new(proto::EMULE, emule::PUBLICKEY, b))
                        .await?;
                }
                self.sui_sign(wr).await?;
            }
            (proto::EMULE, emule::PUBLICKEY) => {
                let n = p.payload.first().copied().unwrap_or(0) as usize;
                if n + 1 != p.payload.len() || !(9..=sui::MAX_KEY_LEN).contains(&n) {
                    return Ok(());
                }
                let key = p.payload[1..].to_vec();
                let user = self.peer.user_hash;
                let ok = {
                    let mut st = self.e.state();
                    let c = st.credit(user);
                    if c.public_key.is_empty() {
                        c.public_key = key.clone();
                    }
                    c.public_key == key
                };
                if ok {
                    self.peer_key = key;
                    self.sui_sign(wr).await?;
                } else {
                    // Someone else's user hash: never trust it with credits.
                    tracing::debug!(
                        "{} sent a public key that does not match its hash",
                        self.addr
                    );
                    self.e.state().ident.insert(user, false);
                }
            }
            (proto::EMULE, emule::SIGNATURE) => {
                let n = p.payload.first().copied().unwrap_or(0) as usize;
                let v2 = self.peer.secure_ident() & 2 != 0;
                let kind = if n + 1 == p.payload.len() {
                    None
                } else if n + 2 == p.payload.len() && v2 {
                    p.payload.last().copied()
                } else {
                    return Ok(());
                };
                let (Some(id), false, true) =
                    (&self.e.sui, self.peer_key.is_empty(), self.sui_sent != 0)
                else {
                    return Ok(());
                };
                let ip = match kind {
                    Some(sui::CIP_LOCAL) => {
                        Some((crate::ipv6::peer_id(&self.addr), sui::CIP_LOCAL))
                    }
                    Some(k) => {
                        let ours = self.e.state().public_ip().map_or(0, msg::ip_to_id);
                        Some((ours, k))
                    }
                    None => None,
                };
                let ok = sui::verify(
                    &self.peer_key,
                    &p.payload[1..=n],
                    &id.public,
                    self.sui_sent,
                    ip,
                );
                self.sui_sent = 0; // one signature per challenge
                tracing::debug!(
                    "secure identification of {}: {}",
                    self.peer.nick,
                    if ok { "ok" } else { "failed" }
                );
                self.e.state().ident.insert(self.peer.user_hash, ok);
                self.friend_seen();
                for q in std::mem::take(&mut self.shares_held) {
                    self.answer_shares(wr, &q).await?;
                }
            }
            (proto::EMULE, emule::FWCHECKUDPREQ) => {
                // Probe the peer's Kad UDP port(s) from ours; flag it if we already know
                // the peer, as that may have opened its NAT for us.
                let mut r = Reader::new(&p.payload);
                let (intern, extern_, key) = (
                    r.u16().map_err(invalid)?,
                    r.u16().map_err(invalid)?,
                    r.u32().map_err(invalid)?,
                );
                let error = u8::from(self.dl_file.is_some() || self.up_file.is_some());
                let ports = [intern, if extern_ == intern { 0 } else { extern_ }];
                for port in ports.into_iter().filter(|&p| p != 0) {
                    let IpAddr::V4(ip) = self.addr.ip() else {
                        break;
                    };
                    let to = SocketAddrV4::new(ip, port);
                    let _ = self
                        .e
                        .kad_tx
                        .send(crate::kad::Cmd::FirewallUdp { to, error, key });
                }
            }
            (proto::EMULE, emule::KAD_FWTCPCHECK_ACK) => {
                if let IpAddr::V4(ip) = self.addr.ip() {
                    let _ = self.e.kad_tx.send(crate::kad::Cmd::FwAck(ip));
                }
            }
            (proto::EMULE, emule::PUBLICIP_REQ) => {
                // Tell the peer which address it connects from (eMule uses it behind NAT).
                if let IpAddr::V4(ip) = self.addr.ip() {
                    let ip = ip.octets().to_vec();
                    wr.send(&Packet::new(proto::EMULE, emule::PUBLICIP_ANSWER, ip))
                        .await?;
                }
            }
            (proto::EDONKEY, op::MESSAGE) => {
                let mut r = Reader::new(&p.payload);
                let text = openmule_proto::tag::decode_str(r.str16().map_err(invalid)?);
                let user = self.peer.user_hash;
                self.e
                    .message_received(user, &self.peer.nick, self.addr, &text);
            }
            (proto::EMULE, emule::CHATCAPTCHAREQ) => {
                let image = msg::decode_captcha(&p.payload).map_err(invalid)?;
                self.e.captcha_received(self.peer.user_hash, image);
            }
            (proto::EMULE, emule::CHATCAPTCHARES) if !p.payload.is_empty() => {
                self.e
                    .captcha_result(self.peer.user_hash, p.payload[0] == 0);
            }
            // ----- we download from the peer
            (proto::EDONKEY, op::REQFILENAMEANSWER) => {}
            (proto::EMULE, emule::AICHFILEHASHREQ) => {
                let h = read_hash(&p.payload)?;
                let aich = self.e.state().shared.get(&h).and_then(|f| f.aich);
                if let Some(a) = aich {
                    wr.send(&msg::hash_packet(
                        proto::EMULE,
                        emule::AICHFILEHASHANS,
                        &h,
                        &a.0,
                    ))
                    .await?;
                }
            }
            (proto::EMULE, emule::AICHFILEHASHANS) => {
                let mut r = Reader::new(&p.payload);
                let h = Md4Hash(r.array().map_err(invalid)?);
                let a = AichHash(r.array().map_err(invalid)?);
                if self.dl_file == Some(h) {
                    self.peer_aich = Some(a);
                    let trusted = self
                        .e
                        .state()
                        .downloads
                        .get_mut(&h)
                        .is_some_and(|d| d.aich_vote(self.addr.ip(), a));
                    if trusted {
                        tracing::debug!("AICH master hash of {h} trusted: {a}");
                    }
                    self.maybe_ask_aich(wr).await?;
                }
            }
            (proto::EMULE, emule::AICHREQUEST) if p.payload.len() == 16 + 2 + 20 => {
                let mut r = Reader::new(&p.payload);
                let h = Md4Hash(r.array().map_err(invalid)?);
                let part = r.u16().map_err(invalid)?;
                let root = AichHash(r.array().map_err(invalid)?);
                let data = {
                    let st = self.e.state();
                    st.shared
                        .get(&h)
                        .filter(|f| f.aich == Some(root))
                        .and_then(|f| Some((f.size, *st.aich_sets.get(&root)?)))
                };
                let path = self.e.cfg().data_dir.join(crate::persist::AICH_SETS);
                // Built off the lock: a big file's tree takes a moment to read and walk.
                let rec = match data {
                    Some((size, at)) => tokio::task::spawn_blocking(move || {
                        let leaves = std::fs::File::open(path)
                            .and_then(|f| openmule_storage::known2_met::read(f, at, &root))
                            .inspect_err(|e| tracing::warn!("reading AICH hash set: {e}"))
                            .ok()?;
                        aich::recovery_data(size, &leaves, part.into())
                    })
                    .await
                    .map_err(io::Error::other)?,
                    None => None,
                };
                let mut extra = Vec::new();
                if let Some(rec) = rec {
                    extra.extend_from_slice(&part.to_le_bytes());
                    extra.extend_from_slice(&root.0);
                    extra.extend(rec);
                }
                wr.send(&msg::hash_packet(
                    proto::EMULE,
                    emule::AICHANSWER,
                    &h,
                    &extra,
                ))
                .await?;
            }
            (proto::EMULE, emule::AICHANSWER) => {
                let Some((f, part)) = self.aich_req.take() else {
                    return Ok(());
                };
                let mut r = Reader::new(&p.payload);
                let h = Md4Hash(r.array().map_err(invalid)?);
                let answered = r.remaining() > 22
                    && r.u16().map_err(invalid)? == part as u16
                    && h == f
                    && Some(AichHash(r.array().map_err(invalid)?))
                        == self.e.state().downloads.get(&f).and_then(|d| d.aich);
                if answered {
                    self.aich_recover(f, part, r.rest()).await?;
                } else {
                    self.release_aich(&f, part, false);
                }
            }
            (proto::EDONKEY, op::FILEREQANSNOFIL) => {
                if self.dl_file == Some(read_hash(&p.payload)?) {
                    let (file, addr, id) = (self.dl_file.take(), self.addr, self.src_id);
                    if let Some(f) = file
                        && let Some(d) = self.e.state().downloads.get_mut(&f)
                    {
                        d.sources
                            .retain(|&(cid, port), _| !(cid == id && port == addr.port()));
                    }
                    self.dl = Dl::None;
                }
            }
            (proto::EDONKEY, op::FILESTATUS) => {
                let mut r = Reader::new(&p.payload);
                let hash = Md4Hash(r.array().map_err(invalid)?);
                if Some(hash) != self.dl_file {
                    return Ok(());
                }
                self.avail = msg::decode_part_status(&mut r).map_err(invalid)?;
                let (needs_hashset, wanted) = {
                    let st = self.e.state();
                    let Some(d) = st.downloads.get(&hash) else {
                        return Ok(());
                    };
                    let ps = d.part_status();
                    let wanted = (0..ps.len()).any(|i| {
                        !ps[i]
                            && self
                                .avail
                                .as_ref()
                                .is_none_or(|a| a.get(i).copied().unwrap_or(false))
                    });
                    (d.needs_hashset(), wanted)
                };
                let avail = self.avail.clone();
                self.e
                    .set_source(&hash, self.addr, self.src_id, |s| s.parts = avail);
                self.maybe_ask_sources(wr, &hash).await?;
                if needs_hashset {
                    self.dl = Dl::Hashset;
                    self.ask_hashset(wr, &hash).await?;
                } else if !wanted {
                    self.end_download(SourceState::NoNeededParts, Duration::from_secs(600));
                } else {
                    self.start_upload_req(wr, &hash).await?;
                }
            }
            (proto::EDONKEY, op::HASHSETANSWER) => {
                let (hash, parts) = msg::decode_hashset_answer(&p.payload).map_err(invalid)?;
                if Some(hash) != self.dl_file || !matches!(self.dl, Dl::Hashset | Dl::Downloading) {
                    return Ok(());
                }
                if self.e.set_hashset(&hash, parts) {
                    if self.dl == Dl::Hashset {
                        self.start_upload_req(wr, &hash).await?;
                    } else {
                        self.request_blocks(wr).await?;
                    }
                } else {
                    self.end_download(SourceState::Failed, Duration::from_secs(3600));
                }
            }
            (proto::EDONKEY, op::ACCEPTUPLOADREQ) => {
                if self.dl_file.is_none() {
                    self.adopt_queued_download();
                }
                if let Some(f) = self.dl_file {
                    self.dl = Dl::Downloading;
                    self.e.set_source(&f, self.addr, self.src_id, |s| {
                        s.state = SourceState::Downloading
                    });
                    self.request_blocks(wr).await?;
                }
            }
            (proto::EMULE, emule::QUEUERANKING) | (proto::EDONKEY, op::QUEUERANK) => {
                let mut r = Reader::new(&p.payload);
                let rank = if p.proto == proto::EMULE {
                    r.u16().map_err(invalid)?
                } else {
                    r.u32().map_err(invalid)?.min(65535) as u16
                };
                if let Some(f) = self.dl_file {
                    self.dl = Dl::Queued;
                    // With UDP reasks the connection can close; the uploader calls back.
                    self.udp_reask = self.peer.udp_port != 0
                        && self.peer.udp_version() >= 3
                        && self.e.cfg().kad
                        && self.e.state().reachable();
                    let retry = if self.udp_reask {
                        crate::reask::REASK
                    } else {
                        REASK
                    };
                    self.e.set_source(&f, self.addr, self.src_id, |s| {
                        s.state = SourceState::Queued;
                        s.queue_rank = rank;
                        s.next_try = Instant::now() + retry;
                    });
                    self.touch();
                }
            }
            (proto::EDONKEY, op::SENDINGPART) | (proto::EMULE, emule::SENDINGPART_I64) => {
                let part = SendingPart::decode(&p).map_err(invalid)?;
                self.receive(wr, part).await?;
            }
            (proto::EDONKEY, op::OUTOFPARTREQS) => {
                // Our slot session ended; we stay in the uploader's queue on this connection.
                if self.dl == Dl::Downloading
                    && let Some(f) = self.dl_file
                {
                    self.dl = Dl::Queued;
                    let reqs = std::mem::take(&mut self.requested);
                    if let Some(d) = self.e.state().downloads.get_mut(&f) {
                        reqs.iter().for_each(|r| d.unreserve(r));
                    }
                    self.e.set_source(&f, self.addr, self.src_id, |s| {
                        s.state = SourceState::Queued;
                        s.next_try = Instant::now() + REASK;
                    });
                    self.touch();
                }
            }
            (proto::EMULE, emule::ANSWERSOURCES2) => {
                if let Ok((hash, list)) = msg::decode_answer_sources2(&p.payload) {
                    let n = list
                        .iter()
                        .filter(|s| self.e.add_source(&hash, s, None))
                        .count();
                    tracing::debug!("{} gave {n} new sources", self.addr);
                }
            }
            _ => tracing::trace!(
                "unhandled {:#x}/{:#x} from {}",
                p.proto,
                p.opcode,
                self.addr
            ),
        }
        Ok(())
    }

    // ------------------------------------------------------------ people

    fn friend_seen(&self) {
        self.e
            .friend_seen(&self.peer.user_hash, &self.peer.nick, self.addr);
    }

    async fn answer_shares(&self, wr: &mut ConnWriter, q: &Packet) -> io::Result<()> {
        let peer = &self.peer;
        let large = peer.supports_large_files();
        let answer = self
            .e
            .shares_answer(&peer.user_hash, &peer.nick, large, q)
            .map_err(invalid)?;
        wr.send(&answer).await
    }

    /// No more of the peer's shared files will come.
    fn browse_done(&mut self) {
        if let Some((id, _)) = self.browse.take() {
            self.e.files_received(id, Vec::new(), true);
        }
    }

    // ------------------------------------------------------------ download side

    async fn ask_file(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        let Some(f) = self.dl_file else { return Ok(()) };
        self.dl = Dl::Asking;
        wr.send(&msg::hash_packet(
            proto::EDONKEY,
            op::REQUESTFILENAME,
            &f,
            &[],
        ))
        .await?;
        wr.send(&msg::hash_packet(proto::EDONKEY, op::SETREQFILEID, &f, &[]))
            .await?;
        self.peer_aich = None;
        if self.peer.supports_aich() {
            wr.send(&msg::hash_packet(
                proto::EMULE,
                emule::AICHFILEHASHREQ,
                &f,
                &[],
            ))
            .await?;
        }
        Ok(())
    }

    /// Asks a peer that has the whole file, under the trusted AICH hash, for
    /// the recovery data of one of our corrupt parts.
    async fn maybe_ask_aich(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        let Some(f) = self.dl_file else { return Ok(()) };
        if self.aich_req.is_some() || self.avail.as_ref().is_some_and(|a| a.contains(&false)) {
            return Ok(());
        }
        let ask = {
            let mut st = self.e.state();
            let Some(d) = st.downloads.get_mut(&f) else {
                return Ok(());
            };
            match (d.aich, self.peer_aich) {
                (Some(root), Some(theirs)) if root == theirs => d
                    .aich_pending
                    .iter_mut()
                    .find(|(_, asked)| !**asked)
                    .map(|(&part, asked)| {
                        *asked = true;
                        (part, root)
                    }),
                _ => None,
            }
        };
        if let Some((part, root)) = ask {
            self.aich_req = Some((f, part));
            let mut extra = (part as u16).to_le_bytes().to_vec();
            extra.extend_from_slice(&root.0);
            wr.send(&msg::hash_packet(
                proto::EMULE,
                emule::AICHREQUEST,
                &f,
                &extra,
            ))
            .await?;
        }
        Ok(())
    }

    /// Applies verified recovery data: keeps the intact blocks of a corrupt
    /// part, so only the damaged ones are downloaded again.
    async fn aich_recover(&mut self, f: Md4Hash, part: u64, data: &[u8]) -> io::Result<()> {
        let job = {
            let st = self.e.state();
            st.downloads.get(&f).and_then(|d| {
                let blocks = aich::read_recovery(d.size, d.aich.as_ref()?, part, data)?;
                Some((
                    d.data_path.clone(),
                    d.part_range(part),
                    blocks,
                    d.expected_hash(part),
                ))
            })
        };
        let Some((path, range, blocks, md4)) = job else {
            self.release_aich(&f, part, false);
            tracing::debug!(
                "{}: AICH recovery data for part {part} did not verify",
                self.addr
            );
            return Ok(());
        };
        let (r, n) = (range.clone(), blocks.len());
        let good =
            tokio::task::spawn_blocking(move || crate::download::good_blocks(&path, r, &blocks))
                .await
                .map_err(io::Error::other)
                .and_then(|r| r);
        let good = match good {
            Ok(g) => g,
            Err(err) => {
                self.release_aich(&f, part, false);
                return Err(err);
            }
        };
        let (complete, banned) = {
            let mut st = self.e.state();
            let Some(d) = st.downloads.get_mut(&f) else {
                return Ok(());
            };
            d.aich_pending.remove(&part);
            let blame = d.blame(part, &good);
            let banned = st.judge_corruption(blame);
            let mut complete = false;
            if let Some(d) = st.downloads.get_mut(&f) {
                for b in &good {
                    if !d.fill(b.start, b.end).is_empty() {
                        complete = true;
                        d.verifying.push(part);
                    }
                }
            }
            (complete, banned)
        };
        // Logged after the state lock is released: `log` takes it too.
        for ip in banned {
            self.e.log(
                "warn",
                format!("Banned {ip} for two hours: it sent corrupt data"),
            );
        }
        self.e.log(
            "info",
            format!(
                "AICH repaired part {part}: {} of {n} blocks were intact",
                good.len()
            ),
        );
        if complete
            && let (Some(h), Some(path)) = (md4, self.data_path(&f))
            && self.e.verify_part(&f, path, part, range, h).await?
        {
            self.finish_file(f);
        }
        Ok(())
    }

    fn data_path(&self, f: &Md4Hash) -> Option<PathBuf> {
        self.e.state().downloads.get(f).map(|d| d.data_path.clone())
    }

    /// A recovery request ended without data: another source may try.
    fn release_aich(&mut self, f: &Md4Hash, part: u64, keep: bool) {
        if let Some(d) = self.e.state().downloads.get_mut(f)
            && let Some(asked) = d.aich_pending.get_mut(&part)
        {
            *asked = keep;
        }
    }

    async fn maybe_ask_sources(&mut self, wr: &mut ConnWriter, hash: &Md4Hash) -> io::Result<()> {
        let few = self
            .e
            .state()
            .downloads
            .get(hash)
            .is_some_and(|d| d.sources.len() < 100);
        // Only peers still downloading the file (partial status) keep a source list worth asking
        // for; aMule 2.3.x and 3.2.0 drop the connection on SX2 requests for files they share complete.
        if few && self.avail.is_some() && !self.asked_sources && self.peer.supports_sx2() {
            self.asked_sources = true;
            wr.send(&msg::request_sources2(hash)).await?;
        }
        Ok(())
    }

    async fn ask_hashset(&self, wr: &mut ConnWriter, hash: &Md4Hash) -> io::Result<()> {
        wr.send(&msg::hash_packet(
            proto::EDONKEY,
            op::HASHSETREQUEST,
            hash,
            &[],
        ))
        .await
    }

    async fn start_upload_req(&mut self, wr: &mut ConnWriter, hash: &Md4Hash) -> io::Result<()> {
        self.dl = Dl::Asking;
        wr.send(&msg::hash_packet(
            proto::EDONKEY,
            op::STARTUPLOADREQ,
            hash,
            &[],
        ))
        .await
    }

    /// The peer granted us a slot on a new connection: find the file we queued for.
    fn adopt_queued_download(&mut self) {
        let st = self.e.state();
        let user = self.peer.user_hash;
        for d in st
            .downloads
            .values()
            .filter(|d| d.status == Status::Downloading)
        {
            if let Some(s) = d
                .sources
                .values()
                .find(|s| s.user_hash == Some(user) && s.state == SourceState::Queued)
            {
                self.dl_file = Some(d.hash);
                self.src_id = s.client_id;
                self.avail = s.parts.clone();
                return;
            }
        }
    }

    async fn request_blocks(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        let Some(f) = self.dl_file else { return Ok(()) };
        let mode = self.e.cfg().chunk_selection;
        let needs_hashset = (self.e.state().downloads.get(&f)).is_some_and(|d| d.needs_hashset());
        if needs_hashset {
            // It gave us a slot before the part hashes: without them nothing we receive
            // could be checked. The answer brings us back here.
            return self.ask_hashset(wr, &f).await;
        }
        let new = {
            let mut st = self.e.state();
            let Some(d) = st.downloads.get_mut(&f) else {
                return Ok(());
            };
            if d.status != Status::Downloading {
                Vec::new()
            } else {
                let n = 3 - self.requested.len().min(3);
                d.pick_blocks(self.avail.as_deref(), &self.requested, n, mode)
            }
        };
        self.requested.extend(new.iter().cloned());
        if self.requested.is_empty() {
            let complete = self
                .e
                .state()
                .downloads
                .get(&f)
                .is_some_and(|d| d.is_done());
            self.end_download(SourceState::NoNeededParts, Duration::from_secs(600));
            wr.send(&msg::hash_packet(
                proto::EDONKEY,
                op::CANCELTRANSFER,
                &f,
                &[],
            ))
            .await
            .ok();
            if complete {
                self.finish_file(f);
            }
            return Ok(());
        }
        if new.is_empty() {
            return Ok(());
        }
        // Only the new blocks: uploaders queue every range they are sent.
        let mut ranges = [(0, 0); 3];
        for (slot, r) in ranges.iter_mut().zip(&new) {
            *slot = (r.start, r.end);
        }
        wr.send(&RequestParts { hash: f, ranges }.packet()).await
    }

    async fn receive(&mut self, wr: &mut ConnWriter, part: SendingPart) -> io::Result<()> {
        if Some(part.hash) != self.dl_file || self.dl != Dl::Downloading {
            return Ok(());
        }
        if self.e.state().blocked_addr(&self.addr) {
            return Err(io::Error::other("banned: sent corrupt data"));
        }
        let n = part.data.len() as u64;
        // LAN peers do not use the internet link: no limit for them.
        if !self.e.state().is_lan_addr(&self.addr) {
            self.e.down_limit.acquire(part.data.len()).await;
        }
        let end = part.start + n;
        let path = {
            let mut st = self.e.state();
            st.count(self.addr.ip(), &self.peer.software(), n, 0);
            st.credit(self.peer.user_hash).downloaded += n;
            let Some(d) = st.downloads.get_mut(&part.hash) else {
                return Ok(());
            };
            if d.needs_hashset() {
                return Ok(()); // not asked for, and there is no way to check it
            }
            d.rate_bytes += n;
            if end > d.size {
                return Err(invalid("block beyond end of file"));
            }
            d.gaps
                .intersects(&(part.start..end))
                .then(|| d.data_path.clone())
        };
        // Disk I/O and part hashing run off the engine lock.
        let mut checks = Vec::new();
        // Blocks this packet completed. Noted before the check: a corrupt part is missing
        // again after it, and its last block would seem to be still on its way.
        let mut arrived = Vec::new();
        if let Some(path) = path {
            let data = part.data;
            let start = part.start;
            let p = path.clone();
            let res =
                tokio::task::spawn_blocking(move || crate::download::write_block(&p, start, &data))
                    .await
                    .map_err(io::Error::other)?;
            {
                let mut st = self.e.state();
                let Some(d) = st.downloads.get_mut(&part.hash) else {
                    return Ok(());
                };
                if let Err(err) = res {
                    d.status = Status::Error;
                    d.error = Some(format!("write failed: {err}"));
                    return Err(err);
                }
                d.record_sender(start..end, self.addr.ip());
                for i in d.fill(start, end) {
                    if let Some(h) = d.expected_hash(i) {
                        d.verifying.push(i);
                        checks.push((i, d.part_range(i), h));
                    }
                }
                arrived.extend(
                    self.requested
                        .iter()
                        .filter(|r| !d.gaps.intersects(r))
                        .cloned(),
                );
            }
            // Every part gets its result before any error ends the session.
            let (mut corrupt, mut failed) = (false, None);
            for (i, r, h) in checks {
                match self.e.verify_part(&part.hash, path.clone(), i, r, h).await {
                    Ok(true) => {}
                    Ok(false) => {
                        corrupt = true;
                        self.e.log(
                            "warn",
                            format!(
                                "Part {i} of a download was corrupt and will be downloaded again"
                            ),
                        );
                    }
                    Err(err) => failed = Some(err),
                }
            }
            if let Some(err) = failed {
                return Err(err);
            }
            if corrupt {
                self.maybe_ask_aich(wr).await?;
            }
        }
        let (done_blocks, finished) = {
            let mut st = self.e.state();
            let Some(d) = st.downloads.get_mut(&part.hash) else {
                return Ok(());
            };
            let done: Vec<Range<u64>> = self
                .requested
                .iter()
                .filter(|r| arrived.contains(r) || !d.gaps.intersects(r))
                .cloned()
                .collect();
            for r in &done {
                d.unreserve(r);
            }
            (done, d.is_done())
        };
        self.requested.retain(|r| !done_blocks.contains(r));
        if finished {
            let f = part.hash;
            self.end_download(SourceState::NoNeededParts, Duration::from_secs(600));
            self.finish_file(f);
            return Ok(());
        }
        if !done_blocks.is_empty() {
            self.request_blocks(wr).await?;
        }
        Ok(())
    }

    fn finish_file(&self, f: Md4Hash) {
        let e = self.e.clone();
        let complete = e
            .state()
            .downloads
            .get(&f)
            .is_some_and(|d| d.status == Status::Downloading && d.is_done());
        if complete {
            tokio::task::spawn_blocking(move || e.complete(&f));
        }
    }

    /// Stops downloading from this peer for now.
    fn end_download(&mut self, state: SourceState, retry: Duration) {
        let Some(f) = self.dl_file.take() else { return };
        self.dl = Dl::None;
        self.auto_close = true;
        let reqs = std::mem::take(&mut self.requested);
        if let Some(d) = self.e.state().downloads.get_mut(&f) {
            for r in &reqs {
                d.unreserve(r);
            }
        }
        self.e.set_source(&f, self.addr, self.src_id, |s| {
            s.state = state;
            s.next_try = Instant::now() + retry;
            if state != SourceState::Failed {
                s.failures = 0;
            }
        });
    }

    fn give_up_source(&mut self, state: SourceState) {
        self.end_download(state, Duration::from_secs(300));
    }

    // ------------------------------------------------------------ upload side

    fn upload_info(&self, hash: &Md4Hash) -> Option<UploadInfo> {
        let st = self.e.state();
        if let Some(f) = st.shared.get(hash) {
            return Some(UploadInfo {
                name: f.name.clone(),
                size: f.size,
                parts: None,
                part_hashes: f.part_hashes.clone(),
                gaps: Vec::new(),
            });
        }
        let d = st
            .downloads
            .get(hash)
            .filter(|d| matches!(d.status, Status::Downloading | Status::Paused))?;
        let parts = d.part_status();
        if !parts.iter().any(|x| *x) || d.part_hashes.is_empty() && d.part_count() > 1 {
            return None;
        }
        Some(UploadInfo {
            name: d.name.clone(),
            size: d.size,
            parts: Some(parts),
            part_hashes: d.part_hashes.clone(),
            gaps: d.gaps.0.clone(),
        })
    }

    /// Where to read `range` of a file whose request was already checked against
    /// [`Session::upload_info`], which is too heavy for every packet. With it, a shared
    /// file's size and modification time when hashed.
    fn upload_path(
        &self,
        hash: &Md4Hash,
        range: &Range<u64>,
    ) -> Option<(PathBuf, Option<(u64, u32)>)> {
        let st = self.e.state();
        if let Some(f) = st.shared.get(hash) {
            return Some((f.path.clone(), Some((f.size, f.mtime))));
        }
        st.downloads
            .get(hash)
            .filter(|d| matches!(d.status, Status::Downloading | Status::Paused))
            .filter(|d| !d.gaps.intersects(range))
            .map(|d| (d.data_path.clone(), None))
    }

    async fn pump(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        let Some(hash) = self.up_file else {
            self.up_pending.clear();
            return Ok(());
        };
        let Some(r) = self.up_pending.front_mut() else {
            return Ok(());
        };
        let start = r.start;
        let len = ((r.end - r.start) as usize).min(CHUNK);
        r.start += len as u64;
        let sent = start..r.start;
        let block_done = r.start >= r.end;
        if block_done {
            self.up_pending.pop_front();
        }
        let Some((path, stamp)) = self.upload_path(&hash, &sent) else {
            self.up_pending.clear();
            return Ok(());
        };
        let mut data = vec![0; len];
        if let Err(err) = self.read_block(&path, stamp, start, &mut data) {
            return self
                .upload_failed(wr, hash, &path, stamp.is_some(), err)
                .await;
        }
        wr.send(&SendingPart { hash, start, data }.packet()).await?;
        let n = len as u64;
        self.up_last = tokio::time::Instant::now();
        let turn_over = {
            let mut st = self.e.state();
            st.count(self.addr.ip(), &self.peer.software(), 0, n);
            st.credit(self.peer.user_hash).uploaded += n;
            if let Some(f) = st.shared.get_mut(&hash) {
                f.uploaded += n;
            }
            st.uploads.add_sent(self.sid, n);
            block_done && st.uploads.turn_over(self.sid)
        };
        if turn_over {
            // Slot session finished: back to the queue, the slot goes to the next in line.
            // Clients always have more blocks requested, so those are dropped; they ask
            // for them again in their next turn.
            {
                let mut st = self.e.state();
                st.uploads.requeue(self.sid);
                let crypt = self.peer.supports_crypt();
                st.uploads.attach(&self.peer.user_hash, self.sid, crypt);
            }
            self.e.grant_slots();
            self.up_pending.clear();
            self.up_seen.clear();
            self.up_repeat = false;
            wr.send(&Packet::new(proto::EDONKEY, op::OUTOFPARTREQS, Vec::new()))
                .await?;
        }
        Ok(())
    }

    /// The client asks for nothing new after repeating a block we ignored: it was not a
    /// mere repetition but a block that arrived damaged. Ending its slot session and
    /// starting another makes it ask again for all it lacks.
    async fn restart_upload(&mut self, wr: &mut ConnWriter) -> io::Result<()> {
        self.up_repeat = false;
        self.up_seen.clear();
        if self.e.state().uploads.is_active(self.sid) {
            for op in [op::OUTOFPARTREQS, op::ACCEPTUPLOADREQ] {
                wr.send(&Packet::new(proto::EDONKEY, op, Vec::new()))
                    .await?;
            }
        }
        Ok(())
    }

    fn read_block(
        &mut self,
        path: &Path,
        stamp: Option<(u64, u32)>,
        start: u64,
        data: &mut [u8],
    ) -> io::Result<()> {
        if self.up_handle.as_ref().is_none_or(|(p, _)| p != path) {
            self.up_handle = Some((path.to_path_buf(), File::open(path)?));
        }
        let (_, file) = self.up_handle.as_mut().expect("opened above");
        // A file rewritten since it was hashed would be sent under its old hash.
        if let Some(stamp) = stamp {
            let m = file.metadata()?;
            if (m.len(), crate::library::mtime_of(&m)) != stamp {
                return Err(io::Error::other("changed since it was hashed"));
            }
        }
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(data)
    }

    /// The file can't be read (changed, moved or gone): end its upload but keep the
    /// session, tell the peer we no longer have it, and share it again once rehashed.
    async fn upload_failed(
        &mut self,
        wr: &mut ConnWriter,
        hash: Md4Hash,
        path: &Path,
        shared: bool,
        err: io::Error,
    ) -> io::Result<()> {
        self.e
            .log("warn", format!("Cannot upload {}: {err}", path.display()));
        self.up_handle = None;
        self.up_pending.clear();
        self.up_seen.clear();
        self.up_file = None;
        let unshared = {
            let mut st = self.e.state();
            st.uploads.release(self.sid);
            shared && st.shared.remove(&hash).is_some()
        };
        if unshared {
            // Hashing waits for the file to stay unchanged for 2 s; one rewritten after that
            // is caught by the next read or rescan.
            let e = self.e.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(10)).await;
                e.rescan().await;
            });
        }
        wr.send(&msg::hash_packet(
            proto::EDONKEY,
            op::FILEREQANSNOFIL,
            &hash,
            &[],
        ))
        .await
    }

    fn cleanup(&mut self) {
        self.browse_done();
        if self.buddy == Some(Buddy::Serving) {
            let mut st = self.e.state();
            if st.buddy_serving == Some(self.sid) {
                st.buddy_serving = None;
            }
        }
        let state = if self.dl == Dl::Queued {
            SourceState::Queued
        } else {
            SourceState::Idle
        };
        // eMule/aMule count a file asked again within ~10 minutes as a bad request and ban
        // after a few, so never come back sooner than that.
        let retry = if self.dl == Dl::Queued && self.udp_reask {
            crate::reask::REASK
        } else if self.dl == Dl::Queued {
            REASK
        } else {
            MIN_REQUEST_TIME
        };
        self.end_download(state, retry);
        let mut st = self.e.state();
        st.sessions.remove(&self.sid);
        st.uploads.detach(self.sid);
    }
}

struct UploadInfo {
    name: String,
    size: u64,
    /// Complete parts, for partial files.
    parts: Option<Vec<bool>>,
    part_hashes: Vec<Md4Hash>,
    gaps: Vec<Range<u64>>,
}

impl UploadInfo {
    fn missing(&self, r: Range<u64>) -> bool {
        // Only whole, complete parts of a partial file are shared.
        let Some(parts) = &self.parts else {
            return false;
        };
        let first = r.start / PARTSIZE;
        let last = (r.end - 1) / PARTSIZE;
        (first..=last).any(|i| !parts.get(i as usize).copied().unwrap_or(false))
            || self.gaps.iter().any(|g| g.start < r.end && g.end > r.start)
    }
}

fn read_hash(b: &[u8]) -> io::Result<Md4Hash> {
    b.get(..16)
        .map(|h| Md4Hash(h.try_into().expect("16 bytes")))
        .ok_or_else(|| invalid("short packet"))
}

fn invalid(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}
