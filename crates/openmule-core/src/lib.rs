//! The openmule engine: owns all state and runs the network tasks.
//!
//! Front-ends (the REST/SSE API, MCP, the desktop app) call the task-level
//! methods on [`Engine`] and subscribe to [`Event`]s; they never touch sockets.

pub mod backup;
pub mod config;
pub mod conn;
pub mod diagnosis;
pub mod download;
pub mod geo;
pub mod http;
pub mod ipv6;
pub mod kad;
pub mod lan;
pub mod library;
pub mod limiter;
pub mod migrate;
pub mod nat;
pub mod natcb;
pub mod natt;
pub mod notify;
pub mod pcp;
pub mod peer;
pub mod people;
pub mod persist;
pub mod priority;
pub mod protect;
pub mod proxy;
pub mod reask;
pub mod schedule;
mod sense;
pub mod server;
pub mod server_udp;
pub mod stats;
pub mod stun;
pub mod sui;
pub mod trust;
pub mod update;
pub mod upload;
pub mod util;
pub mod utp;

pub use priority::Priority;

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use openmule_proto::aich::AichHash;
use openmule_proto::link::Ed2kLink;
use openmule_proto::msg::{self, FileEntry, HelloInfo, SearchQuery};
use openmule_proto::opcodes::ft;
use openmule_proto::tag::{Tag, TagValue};
use openmule_proto::{MAX_FILE_SIZE, Md4Hash};
use openmule_storage::credits::Credit;
use openmule_storage::ipfilter::IpFilter;
use openmule_storage::known_met::KnownFile;
use openmule_storage::server_met::{self, ServerEntry};
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc, watch};

pub use config::Config;
use download::{Download, Source, SourceState, Status};
use library::SharedFile;
use limiter::Limiter;
use upload::{UploadQueue, UploadView};
use util::ser_hash;

/// This build's version, from Cargo.toml: what other clients are told.
pub const VERSION: (u32, u32, u32) = (
    number(env!("CARGO_PKG_VERSION_MAJOR")),
    number(env!("CARGO_PKG_VERSION_MINOR")),
    number(env!("CARGO_PKG_VERSION_PATCH")),
);
const fn number(s: &str) -> u32 {
    match u32::from_str_radix(s, 10) {
        Ok(n) => n,
        Err(_) => panic!("not a version number"),
    }
}

/// Something front-ends may want to react to.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// The download and upload lists, every 2 s while they change and someone listens.
    Transfers {
        downloads: Vec<DownloadView>,
        uploads: UploadsView,
    },
    Log {
        level: &'static str,
        message: String,
    },
    Server {
        connected: bool,
        name: String,
        high_id: bool,
    },
    Kad {
        connected: bool,
        contacts: usize,
        firewalled: bool,
    },
    Search {
        id: u32,
        results: usize,
        running: bool,
    },
    /// A search was started; other windows open a tab for it.
    SearchOpened {
        id: u32,
    },
    /// A search was closed; other windows drop its tab.
    SearchClosed {
        id: u32,
    },
    /// A saved search found files it had not seen before.
    SavedSearch {
        id: u32,
        text: String,
        new: usize,
    },
    DownloadAdded {
        #[serde(serialize_with = "ser_hash")]
        hash: Md4Hash,
        name: String,
    },
    DownloadCompleted {
        #[serde(serialize_with = "ser_hash")]
        hash: Md4Hash,
        name: String,
    },
    DownloadRemoved {
        #[serde(serialize_with = "ser_hash")]
        hash: Md4Hash,
    },
    Library {
        files: usize,
    },
    Stats {
        download_rate: u64,
        upload_rate: u64,
    },
    /// Somebody wrote to us; the text is in [`Engine::people`].
    Message {
        #[serde(serialize_with = "ser_hash")]
        user: Md4Hash,
        from: String,
    },
    /// The friends or the conversations changed.
    People,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    Server,
    Kad,
    #[default]
    All,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    #[serde(serialize_with = "ser_hash")]
    pub hash: Md4Hash,
    pub name: String,
    pub size: u64,
    pub sources: u64,
    pub complete_sources: u64,
    pub file_type: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub title: Option<String>,
    pub length: Option<u64>,
    pub bitrate: Option<u64>,
    pub codec: Option<String>,
    /// Already downloading or shared.
    pub known: bool,
    /// Whether this looks like a fake, and why (see [`trust`]).
    pub trust: trust::Verdict,
    pub trust_reasons: Vec<trust::Reason>,
    /// New since the last run of the saved search this search belongs to.
    pub new: bool,
    /// Other names the same file was published under.
    #[serde(skip)]
    pub names: Vec<String>,
}

impl SearchResult {
    fn from_entry(e: &FileEntry) -> Option<Self> {
        let size = e.size()?;
        let name = e.name()?.to_owned();
        if size == 0 || size > MAX_FILE_SIZE || name.is_empty() {
            return None;
        }
        Some(Self {
            hash: e.hash,
            file_type: e
                .tag_str(ft::FILETYPE)
                .map(str::to_owned)
                .unwrap_or_else(|| msg::file_type(&name).to_owned()),
            name,
            size,
            sources: e.sources(),
            complete_sources: e.complete_sources(),
            artist: e.tag_str(ft::MEDIA_ARTIST).map(str::to_owned),
            album: e.tag_str(ft::MEDIA_ALBUM).map(str::to_owned),
            title: e.tag_str(ft::MEDIA_TITLE).map(str::to_owned),
            length: e.tag_u64(ft::MEDIA_LENGTH),
            bitrate: e.tag_u64(ft::MEDIA_BITRATE),
            codec: e.tag_str(ft::MEDIA_CODEC).map(str::to_owned),
            known: false,
            trust: trust::Verdict::Ok,
            trust_reasons: Vec::new(),
            new: false,
            names: Vec::new(),
        })
    }
}

pub struct Search {
    pub query: SearchQuery,
    pub network: Network,
    pub results: Vec<SearchResult>,
    pub running: bool,
    /// Networks still searching (server and/or Kad).
    pub pending: u8,
    pub more: bool,
    pub started: Instant,
    /// Results a saved search had not seen before.
    pub new: std::collections::HashSet<Md4Hash>,
    /// Asked by another program: not shown among the user's searches.
    pub hidden: bool,
    /// Not a search but the shared files of this user.
    pub owner: Option<Md4Hash>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchView {
    pub id: u32,
    pub text: String,
    pub running: bool,
    pub more: bool,
    /// What was asked, in the form that saves it.
    pub asked: config::SavedSearch,
    /// These are a user's shared files, and `text` is their name.
    pub user: bool,
    pub results: Vec<SearchResult>,
}

#[derive(Debug, Clone)]
pub struct ServerInfo {
    pub entry: ServerEntry,
    pub failures: u32,
    pub users: u32,
    pub files: u32,
    /// Pending UDP status ping, and when we last sent one.
    pub challenge: u32,
    pub last_ping: Option<Instant>,
    /// The obfuscated status ping waits for its answer since then (20 s, then plain).
    pub crypt_ping: Option<Instant>,
    /// Set when a status answer of this run gave the UDP key: our public IP then (`None`
    /// if unknown). The key is for that IP only.
    pub udp_key_for: Option<Option<Ipv4Addr>>,
    /// A NAT callback needs the key: ping early, at this time.
    pub recover_at: Option<Instant>,
}

impl ServerInfo {
    pub fn addr(&self) -> SocketAddrV4 {
        SocketAddrV4::new(self.entry.ip, self.entry.port)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerView {
    pub address: String,
    pub name: String,
    pub description: String,
    pub users: u32,
    pub files: u32,
    pub failures: u32,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectedServer {
    pub address: String,
    pub name: String,
    pub client_id: u32,
    pub high_id: bool,
    pub flags: u32,
    pub users: u32,
    pub files: u32,
    /// The server relays NAT callbacks to us (`OP_NAT_CALLBACKREQUEST`).
    pub nat_callback: bool,
    /// It wakes us first and waits for our fresh keepalive (ed2k-server 0.9.85).
    pub wake: bool,
}

/// A live peer connection, as seen by the engine.
pub struct SessionInfo {
    pub addr: SocketAddr,
    pub user_hash: Option<Md4Hash>,
    pub nick: String,
    pub software: String,
    pub tx: mpsc::UnboundedSender<peer::Cmd>,
    pub outgoing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub time: u32,
    pub level: &'static str,
    pub message: String,
}

/// A user-facing problem plus what to do about it.
#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub message: String,
    pub fix: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusView {
    pub version: String,
    pub nick: String,
    #[serde(serialize_with = "ser_hash")]
    pub user_hash: Md4Hash,
    pub tcp_port: u16,
    pub udp_port: u16,
    pub server: Option<ConnectedServer>,
    pub server_connecting: bool,
    pub kad: kad::KadStatus,
    pub download_rate: u64,
    pub upload_rate: u64,
    pub downloaded_total: u64,
    pub uploaded_total: u64,
    pub shared_files: usize,
    pub downloads: usize,
    pub connections: usize,
    /// Chat messages not read yet.
    pub unread: usize,
    pub issues: Vec<Issue>,
    pub update: Option<update::UpdateInfo>,
    /// Bytes left where downloads go: the fuller of the temp and finished folders' disks.
    pub disk_free: Option<u64>,
    pub ipv6: Ipv6Status,
    /// The profile the schedule has in force now.
    pub scheduled: Option<String>,
    /// The time the schedule goes by, "HH:MM".
    pub clock: String,
}

/// IPv6 as shown in the UI.
#[derive(Debug, Clone, Serialize)]
pub struct Ipv6Status {
    /// Our global IPv6 address, when we have one.
    pub address: Option<Ipv6Addr>,
    /// Whether peers are told it.
    pub advertised: bool,
    /// See `ipv6::V6::state`: off, no_address, never, always, unreachable,
    /// verified_by_server, verified_by_peer, waiting, unverified.
    pub state: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceView {
    /// The user hash, once known.
    pub user: Option<String>,
    pub address: String,
    /// Two-letter country code, "" if unknown.
    pub country: String,
    pub state: SourceState,
    pub software: String,
    pub queue_rank: u16,
    pub available_parts: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadView {
    #[serde(serialize_with = "ser_hash")]
    pub hash: Md4Hash,
    pub name: String,
    pub size: u64,
    pub completed: u64,
    pub progress: f64,
    pub status: Status,
    pub rate: u64,
    pub eta_secs: Option<u64>,
    pub sources: usize,
    pub active_sources: usize,
    pub queued_sources: usize,
    /// One char per part: '#' complete, '-' partial, ' ' missing.
    pub parts: String,
    pub corrupted_parts: u32,
    pub error: Option<String>,
    pub link: String,
    /// Plain-language reason the download is not progressing, if any.
    pub hint: Option<String>,
    /// The setting (may be `auto`) and what it resolves to right now.
    pub priority: Priority,
    pub priority_now: Priority,
    /// Downloading in order for preview.
    pub preview: bool,
    pub category: String,
    /// Where the finished file is, once complete.
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SharedView {
    #[serde(flatten)]
    pub file: SharedFile,
    pub link: String,
    /// Our own rating (0-5) and comment for the file.
    #[serde(flatten)]
    pub note: MyNote,
    /// What the upload priority setting resolves to right now.
    pub priority_now: Priority,
    /// Where the file is on disk.
    pub path: String,
}

/// A file's data on disk, for playing or saving it.
pub struct Media {
    pub path: PathBuf,
    pub name: String,
    /// The whole file's; an unfinished one may be shorter on disk.
    pub size: u64,
    /// What is still missing, for a download that has not finished.
    pub gaps: util::Gaps,
}

/// Longest comment eMule accepts (`MAXFILECOMMENTLEN`).
pub const MAX_COMMENT: usize = 128;

/// Our rating (0 = none, 1-5) and comment for a file; peers and Kad get them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct MyNote {
    pub rating: u8,
    pub comment: String,
}

/// A comment/rating someone else gave a file: from a source (`by` = its nick) or Kad.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    pub by: String,
    /// The name the commenter has the file under (Kad notes only).
    pub name: String,
    pub rating: u8,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UploadsView {
    pub active: Vec<UploadView>,
    pub waiting: Vec<UploadView>,
}

/// How long a client that sent corrupt data stays banned.
pub const BAN_TIME: Duration = Duration::from_secs(2 * 3600);

/// Credits of a client not seen for this long are dropped, in seconds (eMule's 150 days).
const CREDIT_AGE: u32 = 150 * 24 * 3600;

pub struct State {
    /// Digest of the transfer lists last sent with [`Event::Transfers`].
    pub transfers_sent: u64,
    pub servers: Vec<ServerInfo>,
    pub server: Option<ConnectedServer>,
    pub server_connecting: bool,
    pub shared: HashMap<Md4Hash, SharedFile>,
    pub hashing: usize,
    pub known: Vec<KnownFile>,
    /// Where the AICH block hashes of each master hash are in known2_64.met.
    pub aich_sets: HashMap<AichHash, u64>,
    pub downloads: HashMap<Md4Hash, Download>,
    pub searches: HashMap<u32, Search>,
    pub next_search: u32,
    pub uploads: UploadQueue,
    /// Country list, once loaded (`countries` setting).
    pub countries: Option<Arc<geo::Countries>>,
    /// Downloads the user cancelled (for the download validator).
    pub cancelled: HashSet<Md4Hash>,
    /// Anti-leecher and spam state.
    pub guard: protect::Guard,
    /// Complete sources a requester last said it knows for each shared file.
    pub complete_reports: HashMap<Md4Hash, (u16, Instant)>,
    pub credits: HashMap<Md4Hash, Credit>,
    pub friends: HashMap<Md4Hash, openmule_storage::friends_met::Friend>,
    pub chats: HashMap<Md4Hash, people::Chat>,
    /// What waits for a connection to a user.
    pub outbox: HashMap<Md4Hash, Vec<peer::Cmd>>,
    /// Our notes for files, and those others gave, by file hash.
    pub my_notes: HashMap<Md4Hash, MyNote>,
    pub notes: HashMap<Md4Hash, Vec<Note>>,
    pub sessions: HashMap<u64, SessionInfo>,
    /// Low-ID sources we asked the server to make call us: id -> file.
    pub callbacks: HashMap<u32, (Md4Hash, Instant)>,
    /// Firewalled Kad sources asked to call us through their buddy:
    /// user hash -> (file, source key ID).
    pub kad_callbacks: HashMap<Md4Hash, (Md4Hash, u32, Instant)>,
    pub totals: stats::Totals,
    /// The profile the schedule asked for last, and the one in force: a profile picked by
    /// hand puts it aside until the schedule changes again.
    pub schedule_due: Option<config::Profile>,
    pub scheduled: Option<config::Profile>,
    pub ip_filter: IpFilter,
    pub log: VecDeque<LogEntry>,
    pub kad: kad::KadStatus,
    pub port_mapped: Option<bool>,
    /// The address our router says it has on the Internet side.
    pub router_ip: Option<Ipv4Addr>,
    /// Secure identification results by user hash: `false` = pending or failed.
    pub ident: HashMap<Md4Hash, bool>,
    /// Our public IP as Kad nodes report it.
    pub kad_ip: Option<Ipv4Addr>,
    /// A firewalled node we offered to be a buddy for: (IP, user hash, when).
    pub buddy_pending: Option<(Ipv4Addr, Md4Hash, Instant)>,
    /// The node we offered to serve: the UDP endpoint its buddy request came from (its
    /// NAT keeps that port), and the connect options it declared. Endpoint hints name it.
    pub buddy_node: Option<(SocketAddrV4, u8)>,
    /// The session with the firewalled node we are the buddy of.
    pub buddy_serving: Option<u64>,
    /// Our own buddy's Kad UDP address, while we are firewalled and have one.
    pub buddy: Option<SocketAddrV4>,
    /// Direct UDP callback requests we followed, by requester IP (flood guard).
    pub direct_callbacks: HashMap<Ipv4Addr, Instant>,
    /// Reasks we relayed to the node we serve as buddy, by requester IP (flood guard).
    pub buddy_relays: HashMap<Ipv4Addr, Instant>,
    /// NAT callbacks through servers.
    pub natcb: natcb::Book,
    /// The last endpoint hint we sent as a buddy: when, to whom, its bytes and key.
    pub buddy_hint: Option<(Instant, SocketAddrV4, Vec<u8>, Option<Md4Hash>)>,
    /// LowIDs we asked our server to hole-punch to (NAT-T), and when.
    pub punches: HashMap<u32, Instant>,
    /// Our public IPv4 as a hole-punching server saw our UDP.
    pub natt_ip: Option<Ipv4Addr>,
    /// Clients that sent corrupt data, until when (the corruption black box).
    pub banned: HashMap<IpAddr, Instant>,
    /// A newer release, if the last update check found one.
    pub update: Option<update::UpdateInfo>,
    /// Saved searches by [`config::SavedSearch::key`]: their runs, and the results
    /// each has seen (loaded on first use).
    pub watch_runs: HashMap<String, WatchRun>,
    pub watch_seen: Option<HashMap<String, std::collections::HashSet<Md4Hash>>>,
    /// The configured `bind_address` (a VPN's, say) is gone: all traffic is stopped.
    pub vpn_down: bool,
    /// Our IPv6 address and whether to advertise it.
    pub ipv6: ipv6::V6,
    /// openmule instances found on the local network, by user hash.
    pub lan_peers: HashMap<Md4Hash, lan::LanPeer>,
    /// When each LAN peer was last offered as a source for each download (file, peer).
    lan_asked: HashMap<(Md4Hash, Md4Hash), Instant>,
}

#[derive(Debug, Default)]
pub struct WatchRun {
    pub last_run: Option<Instant>,
    /// The search of the run in progress.
    pub running: Option<u32>,
    /// The search the latest finished run left for people to look at.
    pub shown: Option<u32>,
    /// New results the latest run found.
    pub new: usize,
}

/// A saved search and how its runs went.
#[derive(Debug, Clone, Serialize)]
pub struct SavedSearchView {
    #[serde(flatten)]
    pub search: config::SavedSearch,
    /// Its latest results, if still open.
    pub search_id: Option<u32>,
    pub running: bool,
    pub new: usize,
    pub last_run_secs: Option<u64>,
}

impl State {
    /// Credit score ratio; clients that support secure identification only get
    /// their credits once they proved their identity. A friend slot beats any wait.
    pub fn ratio(&self, user: &Md4Hash) -> f32 {
        if self.has_friend_slot(user) {
            return 1e6;
        }
        if self.ident.get(user).is_some_and(|ok| !ok) {
            return 1.0;
        }
        self.credits.get(user).map_or(1.0, Credit::score_ratio)
    }

    /// IP filter or a corruption ban. The filter skips LAN peers: block lists often
    /// cover private ranges.
    pub fn blocked(&self, ip: Ipv4Addr) -> bool {
        (self.ip_filter.lookup(ip).is_some() && !self.is_lan(ip)) || self.is_banned(&ip.into())
    }

    fn is_banned(&self, ip: &IpAddr) -> bool {
        self.banned.get(ip).is_some_and(|&t| t > Instant::now())
    }

    /// [`State::blocked`] for any peer address.
    pub fn blocked_addr(&self, addr: &SocketAddr) -> bool {
        match addr.ip() {
            IpAddr::V4(ip) => self.blocked(ip),
            ip => self.ip_filter.lookup(ip).is_some() || self.is_banned(&ip),
        }
    }

    /// An openmule instance found on the local network.
    pub fn is_lan(&self, ip: Ipv4Addr) -> bool {
        self.lan_peers.values().any(|p| p.ip == ip)
    }

    pub fn is_lan_addr(&self, addr: &SocketAddr) -> bool {
        matches!(addr.ip(), IpAddr::V4(ip) if self.is_lan(ip))
    }

    /// Bans `ip` for two hours (eMule's ban time) and drops it as a source.
    /// Returns false if it was already banned.
    pub fn ban(&mut self, ip: IpAddr) -> bool {
        let fresh = !self.is_banned(&ip);
        self.banned.insert(ip, Instant::now() + BAN_TIME);
        let id = ipv6::peer_id(&SocketAddr::new(ip, 0));
        for d in self.downloads.values_mut() {
            d.sources.retain(|&(cid, _), _| cid != id);
        }
        fresh
    }

    /// The black box verdict on a repaired part: like eMule, a client is
    /// banned when more than 32% of what it sent for the part was corrupt.
    /// `bytes` is (good, corrupt) per sender. Returns the newly banned IPs.
    pub fn judge_corruption(&mut self, bytes: HashMap<IpAddr, (u64, u64)>) -> Vec<IpAddr> {
        bytes
            .into_iter()
            .filter(|&(_, (good, bad))| bad * 100 > (good + bad) * 32)
            .filter_map(|(ip, _)| self.ban(ip).then_some(ip))
            .collect()
    }

    /// Clients waiting for each file.
    fn queued(&self) -> HashMap<Md4Hash, usize> {
        let mut n = HashMap::new();
        for w in &self.uploads.waiting {
            *n.entry(w.file).or_default() += 1;
        }
        n
    }

    /// Upload priority of a shared file, resolved against its queue.
    pub fn upload_priority(&self, file: &Md4Hash) -> Priority {
        let queued = self
            .uploads
            .waiting
            .iter()
            .filter(|w| w.file == *file)
            .count();
        self.priority_for(file, queued)
    }

    fn priority_for(&self, file: &Md4Hash, queued: usize) -> Priority {
        let p = self.shared.get(file).map_or(Priority::Auto, |f| f.priority);
        p.upload(queued)
    }

    /// PowerShare files: those set to Release, and with `auto` those requesters report
    /// at most two complete sources for.
    pub fn power_files(&self, auto: bool) -> HashSet<Md4Hash> {
        let hour = Duration::from_secs(3600);
        self.shared
            .values()
            .filter(|f| {
                f.priority == Priority::VeryHigh
                    || auto
                        && self
                            .complete_reports
                            .get(&f.hash)
                            .is_some_and(|(n, t)| *n <= 2 && t.elapsed() < hour)
            })
            .map(|f| f.hash)
            .collect()
    }

    /// Upload queue score factor of each waiting client: credits × file priority.
    pub fn queue_weights(&self) -> HashMap<Md4Hash, f32> {
        let prio: HashMap<Md4Hash, f32> = self
            .queued()
            .into_iter()
            .map(|(f, n)| (f, self.priority_for(&f, n).upload_weight()))
            .collect();
        self.uploads
            .waiting
            .iter()
            .map(|w| {
                let f = prio[&w.file];
                let low =
                    self.guard.punishment(&w.user_hash) == Some(protect::Punishment::LowScore);
                (
                    w.user_hash,
                    self.ratio(&w.user_hash) * f * if low { 0.1 } else { 1.0 },
                )
            })
            .collect()
    }

    pub fn credit(&mut self, user: Md4Hash) -> &mut Credit {
        let c = self.credits.entry(user).or_insert_with(|| Credit {
            user_hash: user,
            uploaded: 0,
            downloaded: 0,
            last_seen: 0,
            public_key: Vec::new(),
        });
        c.last_seen = util::unix_now();
        c
    }

    /// Forgets what is too old to matter, so weeks of peers don't pile up in memory.
    fn prune(&mut self) {
        let now = Instant::now();
        self.guard.prune();
        self.banned.retain(|_, until| *until > now);
        self.complete_reports
            .retain(|_, (_, t)| t.elapsed() < Duration::from_secs(3600));
        let today = util::unix_now();
        self.credits
            .retain(|_, c| today.saturating_sub(c.last_seen) < CREDIT_AGE);
        // Identified again on their next connection.
        let here: HashSet<Md4Hash> = (self.sessions.values().filter_map(|s| s.user_hash))
            .chain(self.uploads.waiting.iter().map(|w| w.user_hash))
            .chain(self.uploads.active.iter().map(|s| s.user_hash))
            .collect();
        self.ident.retain(|u, _| here.contains(u));
    }

    pub fn our_id(&self) -> u32 {
        self.server.as_ref().map_or(0, |s| s.client_id)
    }

    /// Adds traffic with a peer to the statistics.
    pub fn count(&mut self, peer: IpAddr, software: &str, down: u64, up: u64) {
        let country = self.countries.as_ref().and_then(|c| c.lookup(peer));
        self.totals.count(software, country.as_deref(), down, up);
    }

    /// Our public IPv4 address, if a server (high ID) or Kad told us.
    pub fn public_ip(&self) -> Option<Ipv4Addr> {
        let id = self.our_id();
        if id != 0 && !msg::is_low_id(id) {
            return Some(msg::id_to_ip(id));
        }
        self.kad_ip.or(self.natt_ip)
    }

    /// Other clients can open TCP connections to us.
    pub fn reachable(&self) -> bool {
        let id = self.our_id();
        (id != 0 && !msg::is_low_id(id)) || (self.kad.connected && !self.kad.firewalled)
    }
}

pub struct Inner {
    pub cfg: Mutex<Config>,
    pub user_hash: Md4Hash,
    pub st: Mutex<State>,
    /// Held while part.met files or known.met are written or removed, so a save prepared earlier never
    /// lands on a newer one or on another download's. Lock it before `st`.
    disk: Mutex<()>,
    /// Held by the library scan in progress; another one waits for it...
    scan: tokio::sync::Mutex<()>,
    /// ...with this set, and the one in progress leaves the rest to it.
    scan_waiting: AtomicBool,
    /// The setting for opening ports on the router changed.
    upnp_changed: tokio::sync::Notify,
    /// The user asked to test the connection again.
    stun_retry: tokio::sync::Notify,
    /// Our TCP port as others see it, while [`stun`] holds one; 0 otherwise.
    stun_port: std::sync::atomic::AtomicU16,
    pub events: broadcast::Sender<Event>,
    pub server_tx: mpsc::UnboundedSender<server::Cmd>,
    pub server_udp_tx: mpsc::UnboundedSender<server_udp::Cmd>,
    pub kad_tx: mpsc::UnboundedSender<kad::Cmd>,
    pub up_limit: Limiter,
    pub down_limit: Limiter,
    pub shutdown: watch::Sender<bool>,
    pub tcp_port: u16,
    pub udp_port: u16,
    /// Our RSA identity for Secure User Identification (`None` if it could not load).
    pub sui: Option<sui::Identity>,
    /// QUIC NAT traversal on the client UDP socket, when enabled.
    pub natt: std::sync::OnceLock<natt::Natt>,
    next_sid: AtomicU64,
}

/// Cheap to clone handle to the running engine.
#[derive(Clone)]
pub struct Engine(pub Arc<Inner>);

impl std::ops::Deref for Engine {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

/// An IPv6-only socket on `port`, so it never clashes with the IPv4 one.
fn ipv6_socket(ty: socket2::Type, port: u16) -> std::io::Result<socket2::Socket> {
    let s = socket2::Socket::new(socket2::Domain::IPV6, ty, None)?;
    s.set_only_v6(true)?;
    #[cfg(not(windows))]
    if ty == socket2::Type::STREAM {
        s.set_reuse_address(true)?;
    }
    s.set_nonblocking(true)?;
    s.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
    Ok(s)
}

/// The download validator's refusals; `force` adds the file anyway.
pub const DOWNLOADED_BEFORE: &str = "You downloaded this file before";
pub const CANCELLED_BEFORE: &str = "You cancelled this file before";

/// The IPv6 peer listener.
fn ipv6_listener(port: u16) -> std::io::Result<TcpListener> {
    let s = ipv6_socket(socket2::Type::STREAM, port)?;
    s.listen(128)?;
    TcpListener::from_std(s.into())
}

/// The IPv6 client UDP socket, for eD2K reasks (Kad stays IPv4).
fn ipv6_udp(port: u16) -> std::io::Result<tokio::net::UdpSocket> {
    tokio::net::UdpSocket::from_std(ipv6_socket(socket2::Type::DGRAM, port)?.into())
}

/// eMule marks its user hashes. aMule only does it on loading them, not in its file.
fn marked(mut user_hash: [u8; 16]) -> [u8; 16] {
    user_hash[5] = 14;
    user_hash[14] = 111;
    user_hash
}

fn load_or_create_user_hash(dir: &std::path::Path) -> std::io::Result<Md4Hash> {
    let p = dir.join("userhash.dat");
    match std::fs::read(&p) {
        Ok(b) => {
            if let Ok(a) = <[u8; 16]>::try_from(b.as_slice()) {
                return Ok(Md4Hash(a));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        // A new hash would lose the credits peers keep for us.
        Err(e) => {
            let msg = format!("cannot read {}: {e}", p.display());
            return Err(std::io::Error::new(e.kind(), msg));
        }
    }
    let h = marked(util::random_bytes());
    let _ = util::write_atomic(&p, &h);
    Ok(Md4Hash(h))
}

impl Engine {
    /// Loads persisted state, binds the ports and starts all background tasks.
    pub async fn start(cfg: Config) -> std::io::Result<Engine> {
        for d in [&cfg.data_dir, &cfg.temp_dir, &cfg.incoming_dir] {
            std::fs::create_dir_all(d)?;
        }
        let user_hash = load_or_create_user_hash(&cfg.data_dir)?;
        let local = cfg.bind_ip().unwrap_or(Ipv4Addr::UNSPECIFIED);
        // Random ports: another each start, from the range eMuleAI uses.
        let pick = |p: u16| {
            if cfg.random_ports {
                10_000 + (util::random_u32() % 50_000) as u16
            } else {
                p
            }
        };
        let mut listener = stun::listener(SocketAddrV4::new(local, pick(cfg.tcp_port))).await;
        for _ in 0..10 {
            if listener.is_ok() || !cfg.random_ports {
                break;
            }
            listener = stun::listener(SocketAddrV4::new(local, pick(0))).await;
        }
        let listener = listener?;
        let tcp_port = listener.local_addr()?.port();
        let listener6 = if cfg.ipv6_usable() {
            ipv6_listener(tcp_port)
                .inspect_err(|err| tracing::info!("no IPv6 listener: {err}"))
                .ok()
        } else {
            None
        };
        let mut udp = tokio::net::UdpSocket::bind((local, pick(cfg.udp_port))).await;
        for _ in 0..10 {
            if udp.is_ok() || !cfg.random_ports {
                break;
            }
            udp = tokio::net::UdpSocket::bind((local, pick(0))).await;
        }
        let udp = udp?;
        let udp_port = udp.local_addr()?.port();
        let udp6 = if listener6.is_some() {
            ipv6_udp(udp_port)
                .inspect_err(|err| tracing::info!("no IPv6 UDP socket: {err}"))
                .ok()
        } else {
            None
        };

        let servers = std::fs::read(cfg.data_dir.join("server.met"))
            .ok()
            .and_then(|d| server_met::parse(&d).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|entry| ServerInfo {
                entry,
                failures: 0,
                users: 0,
                files: 0,
                challenge: 0,
                last_ping: None,
                crypt_ping: None,
                udp_key_for: None,
                recover_at: None,
            })
            .collect();
        let aich_sets = persist::load_aich(&cfg.data_dir.join(persist::AICH_SETS));
        let known = persist::load_met(
            &cfg.data_dir,
            "known.met",
            openmule_storage::known_met::parse,
        );
        let credits = persist::load_met(
            &cfg.data_dir,
            "clients.met",
            openmule_storage::credits::parse,
        )
        .into_iter()
        .map(|c| (c.user_hash, c))
        .collect();
        let friends = persist::load_met(
            &cfg.data_dir,
            people::FRIENDS,
            openmule_storage::friends_met::parse,
        )
        .into_iter()
        .map(|f| (f.user_hash, f))
        .collect();
        let my_notes: HashMap<String, MyNote> =
            std::fs::read_to_string(cfg.data_dir.join("notes.toml"))
                .ok()
                .and_then(|t| toml::from_str(&t).ok())
                .unwrap_or_default();
        let my_notes = my_notes
            .into_iter()
            .filter_map(|(h, n)| Some((h.parse().ok()?, n)))
            .collect();
        let ip_filter = std::fs::read_to_string(cfg.data_dir.join("ipfilter.dat"))
            .map(|t| IpFilter::parse(&t, openmule_storage::ipfilter::DEFAULT_LEVEL).0)
            .unwrap_or_default();
        let mut downloads = HashMap::new();
        if let Ok(rd) = std::fs::read_dir(&cfg.temp_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.to_string_lossy().ends_with(".part.met") {
                    match Download::load(&p) {
                        Ok(d) => {
                            downloads.insert(d.hash, d);
                        }
                        Err(err) => tracing::warn!("skipping {}: {err}", p.display()),
                    }
                }
            }
        }
        let cancelled = persist::load_cancelled(&cfg.data_dir);
        let totals = stats::Totals::load(&cfg.data_dir);
        let mut uploads = UploadQueue::default();
        persist::load_queue(&cfg.data_dir, &mut uploads);
        let restored = persist::load_sources(&cfg.data_dir, &mut downloads);
        if restored > 0 {
            tracing::info!("restored {restored} saved sources");
        }

        let (events, _) = broadcast::channel(1024);
        let (server_tx, server_rx) = mpsc::unbounded_channel();
        let (server_udp_tx, server_udp_rx) = mpsc::unbounded_channel();
        let (kad_tx, kad_rx) = mpsc::unbounded_channel();
        let (shutdown, _) = watch::channel(false);
        let identity = match sui::Identity::load(&cfg.data_dir) {
            Ok(i) => Some(i),
            Err(err) => {
                tracing::warn!("secure identification disabled: {err}");
                None
            }
        };
        let e = Engine(Arc::new(Inner {
            sui: identity,
            up_limit: Limiter::new(u64::from(cfg.max_upload_kbps) * 1024),
            down_limit: Limiter::new(u64::from(cfg.max_download_kbps) * 1024),
            cfg: Mutex::new(cfg),
            user_hash,
            disk: Mutex::new(()),
            scan: tokio::sync::Mutex::new(()),
            scan_waiting: AtomicBool::new(false),
            upnp_changed: tokio::sync::Notify::new(),
            stun_retry: tokio::sync::Notify::new(),
            stun_port: std::sync::atomic::AtomicU16::new(0),
            st: Mutex::new(State {
                servers,
                server: None,
                server_connecting: false,
                shared: HashMap::new(),
                hashing: 0,
                known,
                aich_sets,
                downloads,
                searches: HashMap::new(),
                transfers_sent: 0,
                next_search: 1,
                uploads,
                countries: None,
                cancelled,
                guard: protect::Guard::default(),
                complete_reports: HashMap::new(),
                credits,
                friends,
                chats: HashMap::new(),
                outbox: HashMap::new(),
                my_notes,
                notes: HashMap::new(),
                sessions: HashMap::new(),
                callbacks: HashMap::new(),
                kad_callbacks: HashMap::new(),
                totals,
                schedule_due: None,
                scheduled: None,
                ip_filter,
                log: VecDeque::new(),
                kad: kad::KadStatus::default(),
                kad_ip: None,
                ident: HashMap::new(),
                buddy_pending: None,
                buddy_node: None,
                buddy_serving: None,
                buddy: None,
                direct_callbacks: HashMap::new(),
                buddy_relays: HashMap::new(),
                natcb: natcb::Book::default(),
                buddy_hint: None,
                punches: HashMap::new(),
                natt_ip: None,
                banned: HashMap::new(),
                update: None,
                port_mapped: None,
                router_ip: None,
                watch_runs: HashMap::new(),
                watch_seen: None,
                vpn_down: false,
                ipv6: ipv6::V6::default(),
                lan_peers: HashMap::new(),
                lan_asked: HashMap::new(),
            }),
            events,
            server_tx,
            server_udp_tx,
            kad_tx,
            shutdown,
            tcp_port,
            udp_port,
            natt: std::sync::OnceLock::new(),
            next_sid: AtomicU64::new(1),
        }));
        e.log(
            "info",
            format!(
                "openmule {} listening on TCP {tcp_port}, UDP {udp_port}",
                version_string()
            ),
        );

        tokio::spawn(peer::listen(e.clone(), listener));
        if let Some(l) = listener6 {
            e.state().ipv6.listener = true;
            e.refresh_ipv6();
            tokio::spawn(peer::listen(e.clone(), l));
        }
        tokio::spawn(server::run(e.clone(), server_rx));
        tokio::spawn(server_udp::run(e.clone(), server_udp_rx));
        let udp = Arc::new(udp);
        let udp6 = udp6.map(Arc::new);
        let (natt_on, obfuscation) = {
            let c = e.cfg();
            (c.nat_traversal && c.kad, c.obfuscation)
        };
        if natt_on {
            match natt::Natt::new(udp.clone(), udp6.clone(), e.user_hash, obfuscation) {
                Ok(n) => {
                    n.set_our_ip6(e.state().ipv6.local);
                    let _ = e.natt.set(n);
                    tokio::spawn(natt::serve(e.clone()));
                }
                Err(err) => tracing::warn!("NAT traversal unavailable: {err}"),
            }
        }
        tokio::spawn(kad::run(e.clone(), udp, udp6, kad_rx));
        tokio::spawn(e.clone().tick_loop());
        let loaded: Vec<Md4Hash> = e.state().downloads.keys().copied().collect();
        for h in &loaded {
            e.finish_if_done(h);
        }
        tokio::spawn(update::run(e.clone()));
        tokio::spawn(notify::run(e.clone()));
        tokio::spawn(e.clone().rescan());
        tokio::spawn(nat::map_ports(e.clone()));
        tokio::spawn(stun::run(e.clone()));
        tokio::spawn(sense::run(e.clone()));
        if e.cfg().countries {
            tokio::spawn(geo::run(e.clone()));
        }
        let (lan, bound) = {
            let c = e.cfg();
            (c.lan_discovery, c.bind_ip().is_some())
        };
        if lan && bound {
            // The listener sits on the VPN's address, out of reach of the local network.
            e.log(
                "info",
                "Local network discovery is off while a network address is set".into(),
            );
        } else if lan && let Err(err) = lan::start(e.clone()) {
            e.log(
                "warn",
                format!("Local network discovery could not start: {err}"),
            );
        }
        Ok(e)
    }

    pub fn cfg(&self) -> MutexGuard<'_, Config> {
        self.0.cfg.lock().expect("config lock")
    }

    /// Opens an outgoing TCP connection, through the configured proxy if any.
    pub async fn dial(&self, addr: SocketAddr) -> std::io::Result<tokio::net::TcpStream> {
        self.traffic_allowed()?;
        let (mut via, bind) = {
            let c = self.cfg();
            (c.proxy.clone(), c.bind_ip())
        };
        // A proxy out on the internet cannot reach the local network.
        if let SocketAddr::V4(a) = addr
            && self.state().is_lan(*a.ip())
        {
            via.clear();
        }
        if addr.is_ipv6() {
            // No proxy (IPv6 is off with one) and no bound IPv4 address.
            return tokio::net::TcpStream::connect(addr).await;
        }
        proxy::connect(&via, bind, &addr.ip().to_string(), addr.port()).await
    }

    fn traffic_allowed(&self) -> std::io::Result<()> {
        if self.state().vpn_down {
            return Err(std::io::Error::other(
                "the configured network address is gone (VPN down?)",
            ));
        }
        Ok(())
    }

    /// Downloads `url`, through the configured proxy if any.
    pub async fn fetch(&self, url: &str) -> std::io::Result<Vec<u8>> {
        self.request("GET", url, &[], &[]).await
    }

    async fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> std::io::Result<Vec<u8>> {
        self.traffic_allowed()?;
        let (via, bind) = {
            let c = self.cfg();
            (c.proxy.clone(), c.bind_ip())
        };
        http::request_via(&via, bind, method, url, headers, body).await
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.st.lock().expect("state lock")
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    pub fn emit(&self, ev: Event) {
        let _ = self.events.send(ev);
    }

    pub fn log(&self, level: &'static str, message: String) {
        match level {
            "warn" => tracing::warn!("{message}"),
            "error" => tracing::error!("{message}"),
            _ => tracing::info!("{message}"),
        }
        {
            let mut st = self.state();
            if st.log.len() >= 500 {
                st.log.pop_front();
            }
            st.log.push_back(LogEntry {
                time: util::unix_now(),
                level,
                message: message.clone(),
            });
        }
        self.emit(Event::Log { level, message });
    }

    pub(crate) fn new_sid(&self) -> u64 {
        self.next_sid.fetch_add(1, Ordering::Relaxed)
    }

    pub fn is_shutting_down(&self) -> bool {
        *self.shutdown.borrow()
    }

    /// What we tell peers and servers about ourselves.
    /// Opens a plain connection to a peer (callbacks: the peer then asks us for files).
    pub(crate) fn connect_to(&self, addr: SocketAddr) {
        tokio::spawn(peer::connect(self.clone(), addr, None, None));
    }

    /// The ID firewalled nodes are found by through their buddy: our Kad ID inverted.
    pub fn kad_buddy_id(&self) -> openmule_kad::KadId {
        let (id, _) = kad::load_identity(&self.cfg().data_dir);
        openmule_kad::KadId(!id.0)
    }

    /// The TCP port others reach us on.
    pub fn public_tcp_port(&self) -> u16 {
        match self.stun_port.load(Ordering::Relaxed) {
            0 => self.tcp_port,
            p => p,
        }
    }

    /// What we tell the client or server at `to` about us.
    pub fn hello_info(&self, to: IpAddr) -> HelloInfo {
        let (mode, nick, kad, natt, crypt_required, hide_shares) = {
            let c = self.cfg();
            (
                c.ipv6_advertise,
                c.nick.clone(),
                c.kad,
                c.nat_traversal,
                c.require_obfuscation,
                c.show_shares == people::Audience::Nobody,
            )
        };
        let (server, id, ipv6, firewalled, lan) = {
            let st = self.state();
            // Between us and them there is no NAT.
            let lan = matches!(to, IpAddr::V4(ip) if ip.is_private() || ip.is_loopback() || st.is_lan(ip));
            let server = st
                .server
                .as_ref()
                .and_then(|s| s.address.parse::<SocketAddrV4>().ok())
                .map_or((Ipv4Addr::UNSPECIFIED, 0), |a| (*a.ip(), a.port()));
            let ipv6 = st.ipv6.advertised(mode);
            (server, st.our_id(), ipv6, !st.reachable(), lan)
        };
        HelloInfo {
            user_hash: self.user_hash,
            client_id: id,
            tcp_port: if lan {
                self.tcp_port
            } else {
                self.public_tcp_port()
            },
            // One UDP socket serves Kad and eD2K client UDP, and it only runs with Kad.
            udp_port: if kad { self.udp_port } else { 0 },
            kad_udp_port: if kad { self.udp_port } else { 0 },
            nick,
            server,
            version: VERSION,
            secure_ident: self.sui.is_some(),
            crypt_required,
            hide_shares,
            ipv6,
            natt: natt && kad && firewalled && self.natt.get().is_some(),
            // The forwards are dialled over NAT-T, from the one UDP socket Kad runs.
            nat_callback: kad && self.natt.get().is_some(),
        }
    }

    /// The server would not forward our callback request for LowID `low` (reasons as
    /// ed2k-server and aMule define them).
    fn callback_failed(&self, low: u32, reason: u8, server: SocketAddrV4) {
        let mut st = self.state();
        if st.callbacks.remove(&low).is_none() {
            return;
        }
        match reason {
            // Not offered, we are HighID, our IPv6 is unverified: wait for the next ident.
            1..=3 => st.ipv6.server_callback = false,
            6 => {
                st.ipv6.callback_refused.insert(low);
            }
            _ => {}
        }
        // Over the relay allowance: ask again in 30 s, else back off as for a failed connect.
        let now = Instant::now();
        for d in st.downloads.values_mut() {
            for s in d.sources.values_mut() {
                if s.client_id == low
                    && s.server == Some(server)
                    && s.state == SourceState::Connecting
                {
                    if reason == 8 {
                        s.state = SourceState::Idle;
                        s.next_try = now + Duration::from_secs(30);
                    } else {
                        s.next_try = now;
                    }
                }
            }
        }
    }

    /// Applies the protection rules to a client after its hello; `true` = banned, drop it.
    pub(crate) fn judge(&self, ip: IpAddr, user: Md4Hash, nick: &str, software: &str) -> bool {
        let rules = {
            let c = self.cfg();
            if !c.protection {
                return false;
            }
            c.leecher_rules.clone()
        };
        let mut st = self.state();
        if st.is_lan_addr(&SocketAddr::new(ip, 0)) {
            return false;
        }
        let known = st.guard.verdict(&user).is_some();
        let Some(v) = st.guard.hello(&rules, user, ip, nick, software) else {
            return false;
        };
        drop(st);
        self.punish(ip, user, nick, &v, known)
    }

    /// A slot request: `true` = refuse it (no uploads, or banned for asking too often).
    pub(crate) fn refuse_upload(&self, ip: IpAddr, user: Md4Hash) -> bool {
        if !self.cfg().protection {
            return false;
        }
        let mut st = self.state();
        if st.is_lan_addr(&SocketAddr::new(ip, 0)) {
            return false;
        }
        // A client at the back of the queue for asking too often is still counted.
        if let Some(p) = st.guard.punishment(&user)
            && p != protect::Punishment::LowScore
        {
            return true;
        }
        let Some(v) = st.guard.ask(user) else {
            return false;
        };
        drop(st);
        self.punish(ip, user, "", &v, false)
    }

    fn punish(
        &self,
        ip: IpAddr,
        user: Md4Hash,
        nick: &str,
        v: &protect::Verdict,
        known: bool,
    ) -> bool {
        if !known {
            let who = if nick.is_empty() {
                ip.to_string()
            } else {
                format!("{nick} ({ip})")
            };
            self.log(
                "info",
                format!("Protection: {who} {}: {:?}", v.reason, v.action),
            );
        }
        if v.action != protect::Punishment::Ban {
            return false;
        }
        let mut st = self.state();
        st.ban(ip);
        st.uploads.cancel(&user);
        true
    }

    /// Looks up our IPv6 again (it can change, e.g. temporary addresses) and tells the
    /// server when what it should know changed.
    fn refresh_ipv6(&self) {
        if !self.state().ipv6.listener {
            return;
        }
        let local = ipv6::local_address();
        let mut st = self.state();
        if st.ipv6.local != local {
            if let Some(ip) = local {
                tracing::info!("our IPv6 address: {ip}");
            }
            st.ipv6.local = local;
            if let Some(n) = self.natt.get() {
                n.set_our_ip6(local);
            }
            // A new address has to be proved again.
            st.ipv6.verdict = ipv6::Verdict::None;
            st.ipv6.inbound_proof = None;
            drop(st);
            let _ = self.server_tx.send(server::Cmd::Ipv6Changed);
        }
    }

    // ------------------------------------------------------------ status

    fn disk_free(&self) -> Option<u64> {
        let dirs = {
            let c = self.cfg();
            [c.temp_dir.clone(), c.incoming_dir.clone()]
        };
        dirs.iter().filter_map(|d| free_space(d)).min()
    }

    pub fn status(&self) -> StatusView {
        let cfg = self.cfg().clone();
        let free = self.disk_free();
        let st = self.state();
        let mut issues = Vec::new();
        if st.server.as_ref().is_some_and(|s| !s.high_id) {
            issues.push(Issue {
                code: "low_id",
                message: "Other users cannot connect to you (Low ID), so you get fewer sources and slower downloads.".into(),
                fix: format!(
                    "Forward TCP port {} and UDP port {} on your router to this machine, or enable UPnP on the router.",
                    self.tcp_port, self.udp_port
                ),
            });
        }
        if st.server.is_none() && !st.server_connecting && !st.kad.connected {
            issues.push(Issue {
                code: "offline",
                message: "Not connected to any network.".into(),
                fix: if st.servers.is_empty() {
                    "Add a server (ed2k://|server|… link) or wait for the server list to download."
                        .into()
                } else {
                    "Press Connect, or check your Internet connection and firewall.".into()
                },
            });
        }
        if st.vpn_down {
            issues.push(Issue {
                code: "vpn_down",
                message: "The network address openmule is bound to is gone (VPN down?), so all traffic is stopped.".into(),
                fix: "Reconnect your VPN: openmule resumes by itself. Or clear the address under Settings → Network and ports.".into(),
            });
        }
        if cfg.kad && st.kad.connected && st.kad.firewalled {
            issues.push(Issue {
                code: "kad_firewalled",
                message: "Kad works, but other nodes cannot reach you directly.".into(),
                fix: if st.kad.udp_firewalled {
                    format!(
                        "Forward TCP port {} and UDP port {} on your router.",
                        self.tcp_port, self.udp_port
                    )
                } else {
                    format!("Forward TCP port {} on your router.", self.tcp_port)
                },
            });
        }
        if let Some(free) = free
            && free < LOW_DISK
        {
            issues.push(Issue {
                code: "disk_low",
                message: format!("Only {} MiB free for downloads.", free >> 20),
                fix: "Free disk space or move the temp folder to a larger disk.".into(),
            });
        }
        StatusView {
            version: version_string(),
            nick: cfg.nick.clone(),
            user_hash: self.user_hash,
            tcp_port: self.tcp_port,
            udp_port: self.udp_port,
            server: st.server.clone(),
            server_connecting: st.server_connecting,
            kad: st.kad.clone(),
            download_rate: st.totals.down_rate,
            upload_rate: st.totals.up_rate,
            downloaded_total: st.totals.session.downloaded,
            uploaded_total: st.totals.session.uploaded,
            shared_files: st.shared.len(),
            downloads: st.downloads.len(),
            connections: st.sessions.len(),
            unread: st.unread(),
            issues,
            update: st.update.clone(),
            disk_free: free,
            ipv6: Ipv6Status {
                address: st.ipv6.local,
                advertised: st.ipv6.advertised(cfg.ipv6_advertise).is_some(),
                state: st.ipv6.state(cfg.ipv6_advertise),
            },
            scheduled: st.scheduled.as_ref().map(|p| p.name.clone()),
            clock: schedule::clock(),
        }
    }

    pub fn logs(&self) -> Vec<LogEntry> {
        self.state().log.iter().cloned().collect()
    }

    // ------------------------------------------------------------ servers

    pub fn servers(&self) -> Vec<ServerView> {
        let st = self.state();
        let cur = st.server.as_ref().map(|s| s.address.clone());
        st.servers
            .iter()
            .map(|s| ServerView {
                address: s.addr().to_string(),
                name: s.entry.name().unwrap_or_default().to_owned(),
                description: s.entry.description().unwrap_or_default().to_owned(),
                users: s.users,
                files: s.files,
                failures: s.failures,
                connected: cur.as_deref() == Some(&s.addr().to_string()),
            })
            .collect()
    }

    pub fn add_server(&self, ip: Ipv4Addr, port: u16, name: Option<&str>) -> bool {
        let mut st = self.state();
        if st
            .servers
            .iter()
            .any(|s| s.entry.ip == ip && s.entry.port == port)
        {
            return false;
        }
        let tags = name
            .map(|n| {
                vec![openmule_proto::tag::Tag::id(
                    openmule_proto::opcodes::st::SERVERNAME,
                    openmule_proto::tag::TagValue::Str(n.into()),
                )]
            })
            .unwrap_or_default();
        st.servers.push(ServerInfo {
            entry: ServerEntry { ip, port, tags },
            failures: 0,
            users: 0,
            files: 0,
            challenge: 0,
            last_ping: None,
            crypt_ping: None,
            udp_key_for: None,
            recover_at: None,
        });
        true
    }

    pub fn remove_server(&self, addr: SocketAddrV4) -> bool {
        let mut st = self.state();
        let n = st.servers.len();
        st.servers.retain(|s| s.addr() != addr);
        n != st.servers.len()
    }

    /// Connects to `addr`, or to the best known server.
    pub fn connect_server(&self, addr: Option<SocketAddrV4>) {
        let _ = self.server_tx.send(server::Cmd::Connect(addr));
    }

    pub fn disconnect_server(&self) {
        let _ = self.server_tx.send(server::Cmd::Disconnect);
    }

    /// Replaces/merges the server list from a `server.met` URL.
    pub async fn import_server_met(&self, url: &str) -> Result<usize, String> {
        let data = self.fetch(url).await.map_err(|e| e.to_string())?;
        let list = server_met::parse(&data).map_err(|e| e.to_string())?;
        let n = list
            .iter()
            .filter(|s| self.add_server(s.ip, s.port, s.name()))
            .count();
        self.log("info", format!("Imported {n} new servers from {url}"));
        self.save_servers();
        Ok(n)
    }

    pub fn save_servers(&self) {
        let list: Vec<ServerEntry> = self
            .state()
            .servers
            .iter()
            .map(|s| s.entry.clone())
            .collect();
        if let Ok(data) = server_met::serialize(&list) {
            let _ = util::write_atomic(&self.cfg().data_dir.join("server.met"), &data);
        }
    }

    // ------------------------------------------------------------ search

    /// Starts a search; results arrive asynchronously (poll [`Engine::search`]).
    pub fn start_search(&self, query: SearchQuery, network: Network) -> Result<u32, String> {
        let id = self.open_search(query, network, false)?;
        self.emit(Event::SearchOpened { id });
        Ok(id)
    }

    /// A search the user does not see. Whoever starts it reads and removes it.
    pub fn start_hidden_search(&self, query: SearchQuery, network: Network) -> Result<u32, String> {
        self.open_search(query, network, true)
    }

    fn open_search(
        &self,
        query: SearchQuery,
        network: Network,
        hidden: bool,
    ) -> Result<u32, String> {
        if query.text.trim().is_empty() {
            return Err("type something to search for".into());
        }
        let (id, server_ok, kad_ok, global_ok) = {
            let mut st = self.state();
            let id = st.next_search;
            st.next_search += 1;
            let server_ok = st.server.is_some() && network != Network::Kad;
            // The other known servers are asked over UDP, connected or not.
            let global_ok = st.servers.len() > usize::from(server_ok) && network != Network::Kad;
            let kad_ok = st.kad.connected && network != Network::Server;
            if !server_ok && !kad_ok && !global_ok {
                return Err("not connected: connect to a server or wait for Kad".into());
            }
            st.searches.insert(
                id,
                Search {
                    query: query.clone(),
                    network,
                    results: Vec::new(),
                    running: true,
                    pending: u8::from(server_ok) + u8::from(kad_ok) + u8::from(global_ok),
                    more: false,
                    started: Instant::now(),
                    new: Default::default(),
                    hidden,
                    owner: None,
                },
            );
            (id, server_ok, kad_ok, global_ok)
        };
        if server_ok {
            let _ = self.server_tx.send(server::Cmd::Search(id, query.clone()));
        }
        if global_ok {
            let _ = self
                .server_udp_tx
                .send(server_udp::Cmd::Search(id, query.clone()));
        }
        if kad_ok {
            let _ = self.kad_tx.send(kad::Cmd::Search(id, query));
        }
        Ok(id)
    }

    pub fn search(&self, id: u32) -> Option<SearchView> {
        let st = self.state();
        let s = st.searches.get(&id)?;
        let mut results = s.results.clone();
        for r in &mut results {
            r.known = st.downloads.contains_key(&r.hash) || st.shared.contains_key(&r.hash);
            r.new = s.new.contains(&r.hash);
            let notes = st.notes.get(&r.hash).map_or(&[][..], Vec::as_slice);
            (r.trust, r.trust_reasons) =
                trust::judge(&r.name, r.size, &r.file_type, &r.names, notes);
        }
        // Likely fakes last.
        results.sort_by_key(|r| {
            (
                r.trust == trust::Verdict::Fake,
                std::cmp::Reverse(r.sources),
            )
        });
        Some(SearchView {
            id,
            text: s.query.text.clone(),
            running: s.running,
            more: s.more,
            asked: config::SavedSearch {
                text: s.query.text.clone(),
                file_type: s.query.file_type.clone(),
                min_size: s.query.min_size,
                max_size: s.query.max_size,
                extension: s.query.extension.clone(),
                network: s.network,
                every_hours: 6,
            },
            user: s.owner.is_some(),
            results,
        })
    }

    pub fn searches(&self) -> Vec<(u32, String, usize)> {
        let st = self.state();
        let mut v: Vec<_> = st
            .searches
            .iter()
            .filter(|(_, s)| !s.hidden)
            .map(|(id, s)| (*id, s.query.text.clone(), s.results.len()))
            .collect();
        v.sort_by_key(|x| x.0);
        v
    }

    pub fn remove_search(&self, id: u32) -> bool {
        let gone = self.state().searches.remove(&id);
        if gone.as_ref().is_some_and(|s| !s.hidden) {
            self.emit(Event::SearchClosed { id });
        }
        gone.is_some()
    }

    /// Asks the server for more results of the current search.
    pub fn search_more(&self, id: u32) {
        let _ = self.server_tx.send(server::Cmd::More(id));
    }

    /// Merges results (deduplicated by hash, summing sources).
    pub(crate) fn add_results(
        &self,
        id: u32,
        entries: impl IntoIterator<Item = SearchResult>,
        done: bool,
    ) {
        let (n, running, hidden) = {
            let mut st = self.state();
            let Some(s) = st.searches.get_mut(&id) else {
                return;
            };
            for r in entries {
                if !matches_query(&s.query, &r) {
                    continue;
                }
                match s.results.iter_mut().find(|x| x.hash == r.hash) {
                    Some(x) => {
                        x.sources = x.sources.max(r.sources);
                        x.complete_sources = x.complete_sources.max(r.complete_sources);
                        if !x.name.eq_ignore_ascii_case(&r.name)
                            && !x.names.iter().any(|n| n.eq_ignore_ascii_case(&r.name))
                            && x.names.len() < 16
                        {
                            x.names.push(r.name);
                        }
                    }
                    None => s.results.push(r),
                }
            }
            if done {
                s.pending = s.pending.saturating_sub(1);
                s.running = s.pending > 0;
            }
            (s.results.len(), s.running, s.hidden)
        };
        if !hidden {
            self.emit(Event::Search {
                id,
                results: n,
                running,
            });
        }
    }

    // ------------------------------------------------------------ saved searches

    pub fn saved_searches(&self) -> Vec<SavedSearchView> {
        let saved = self.cfg().saved_searches.clone();
        let st = self.state();
        saved
            .into_iter()
            .map(|s| {
                let run = st.watch_runs.get(&s.key());
                SavedSearchView {
                    search_id: run
                        .and_then(|r| r.running.or(r.shown))
                        .filter(|id| st.searches.contains_key(id)),
                    running: run.is_some_and(|r| r.running.is_some()),
                    new: run.map_or(0, |r| r.new),
                    last_run_secs: run.and_then(|r| r.last_run).map(|t| t.elapsed().as_secs()),
                    search: s,
                }
            })
            .collect()
    }

    pub fn add_saved_search(&self, mut s: config::SavedSearch) -> Result<(), String> {
        s.text = s.text.trim().to_owned();
        if s.text.is_empty() {
            return Err("type something to search for".into());
        }
        s.every_hours = s.every_hours.clamp(1, 24 * 7);
        let mut c = self.cfg();
        if c.saved_searches.iter().any(|x| x.key() == s.key()) {
            return Err("this search is already saved".into());
        }
        if c.saved_searches.len() >= 50 {
            return Err("at most 50 saved searches".into());
        }
        c.saved_searches.push(s);
        c.save().map_err(|e| e.to_string())
    }

    pub fn remove_saved_search(&self, index: usize) -> Result<(), String> {
        let key = {
            let mut c = self.cfg();
            if index >= c.saved_searches.len() {
                return Err("no such saved search".into());
            }
            let key = c.saved_searches.remove(index).key();
            c.save().map_err(|e| e.to_string())?;
            key
        };
        let mut st = self.state();
        st.watch_runs.remove(&key);
        if let Some(seen) = st.watch_seen.as_mut()
            && seen.remove(&key).is_some()
        {
            drop(st);
            self.save_watch_seen();
        }
        Ok(())
    }

    fn watch_seen_path(&self) -> PathBuf {
        self.cfg().data_dir.join("saved_searches.json")
    }

    fn save_watch_seen(&self) {
        let path = self.watch_seen_path();
        let data: HashMap<String, Vec<String>> = self
            .state()
            .watch_seen
            .iter()
            .flatten()
            .map(|(k, v)| (k.clone(), v.iter().map(ToString::to_string).collect()))
            .collect();
        if let Ok(json) = serde_json::to_vec(&data) {
            let _ = util::write_atomic(&path, &json);
        }
    }

    /// Starts saved searches that are due and announces what finished runs found.
    fn run_saved_searches(&self) {
        const MAX_RUN: Duration = Duration::from_secs(180);
        let saved = self.cfg().saved_searches.clone();
        if saved.is_empty() {
            return;
        }
        if self.state().watch_seen.is_none() {
            let seen: HashMap<String, Vec<String>> = std::fs::read(self.watch_seen_path())
                .ok()
                .and_then(|d| serde_json::from_slice(&d).ok())
                .unwrap_or_default();
            let seen = seen
                .into_iter()
                .map(|(k, v)| (k, v.iter().filter_map(|h| h.parse().ok()).collect()))
                .collect();
            self.state().watch_seen = Some(seen);
        }
        let now = Instant::now();
        let mut announce = Vec::new();
        let mut to_start = Vec::new();
        {
            let mut st = self.state();
            let st = &mut *st;
            for s in &saved {
                let key = s.key();
                let run = st.watch_runs.entry(key.clone()).or_default();
                if let Some(id) = run.running {
                    let Some(search) = st.searches.get_mut(&id) else {
                        run.running = None; // closed by the user
                        continue;
                    };
                    if search.running && now.duration_since(search.started) < MAX_RUN {
                        continue;
                    }
                    search.running = false;
                    run.running = None;
                    let seen_all = st.watch_seen.get_or_insert_default();
                    // The first run only learns what exists already.
                    let first = !seen_all.contains_key(&key);
                    let seen = seen_all.entry(key).or_default();
                    let new: std::collections::HashSet<Md4Hash> = search
                        .results
                        .iter()
                        .map(|r| r.hash)
                        .filter(|h| !seen.contains(h))
                        .collect();
                    // shortcut: the seen set grows without bound for searches with
                    // endless results; prune by age if it ever matters.
                    seen.extend(new.iter().copied());
                    run.new = if first { 0 } else { new.len() };
                    if !first {
                        search.new = new;
                    }
                    if let Some(old) = run.shown.replace(id).filter(|old| *old != id) {
                        st.searches.remove(&old);
                    }
                    announce.push((id, s.text.clone(), run.new));
                } else if run.last_run.is_none_or(|t| {
                    now.duration_since(t) >= Duration::from_secs(u64::from(s.every_hours) * 3600)
                }) {
                    to_start.push((s.key(), s.query(), s.network));
                }
            }
        }
        if !announce.is_empty() {
            self.save_watch_seen();
        }
        for (id, text, new) in announce {
            if new > 0 {
                self.log("info", format!("Saved search “{text}”: {new} new results"));
                self.emit(Event::SavedSearch { id, text, new });
            }
        }
        for (key, query, network) in to_start {
            // Not connected yet: try again on the next round.
            if let Ok(id) = self.start_search(query, network)
                && let Some(run) = self.state().watch_runs.get_mut(&key)
            {
                run.running = Some(id);
                run.last_run = Some(now);
            }
        }
    }

    // ------------------------------------------------------------ downloads

    /// Handles any ed2k link: file (download), server (add + connect), serverlist (import).
    pub async fn add_link(&self, link: &str) -> Result<String, String> {
        self.add_link_as(link, false).await
    }

    /// [`Engine::add_link`]; `force` skips the download validator.
    pub async fn add_link_as(&self, link: &str, force: bool) -> Result<String, String> {
        let l: Ed2kLink = link
            .trim()
            .parse()
            .map_err(|e: openmule_proto::Error| format!("not a valid ed2k link: {e}"))?;
        match l {
            Ed2kLink::File(f) => {
                // Re-adding a link we already download merges its sources and hashes.
                let known = self.state().downloads.contains_key(&f.hash);
                let hash = if known {
                    f.hash
                } else {
                    self.add_download_as(f.hash, &f.name, f.size, force)?
                };
                if !f.part_hashes.is_empty() {
                    self.set_hashset(&hash, f.part_hashes.clone());
                }
                // A link's AICH hash is trusted, as in eMule.
                if let Some(a) = f.aich
                    && let Some(d) = self.state().downloads.get_mut(&hash)
                    && d.aich.is_none()
                {
                    d.aich = Some(a);
                    d.dirty = true;
                }
                for (host, port) in &f.sources {
                    if let Ok(ip) = host.parse::<Ipv4Addr>() {
                        let id = msg::ip_to_id(ip);
                        if !self.add_source(&hash, &msg::SourceAddr::new(id, *port), None)
                            && let Some(s) = self
                                .state()
                                .downloads
                                .get_mut(&hash)
                                .and_then(|d| d.sources.get_mut(&(id, *port)))
                        {
                            // The user named this source again: retry it now.
                            s.next_try = Instant::now();
                        }
                    }
                }
                Ok(if known {
                    format!("Already downloading {}; added its sources", f.name)
                } else {
                    format!("Downloading {}", f.name)
                })
            }
            Ed2kLink::Server { host, port } => {
                let ip: Ipv4Addr = match host.parse() {
                    Ok(ip) => ip,
                    Err(_) => resolve(&host, port)
                        .await
                        .ok_or("cannot resolve server host")?,
                };
                self.add_server(ip, port, None);
                self.save_servers();
                Ok(format!("Added server {ip}:{port}"))
            }
            Ed2kLink::ServerList { url } => self
                .import_server_met(&url)
                .await
                .map(|n| format!("Imported {n} servers")),
            Ed2kLink::NodesList { url } => {
                let data = self.fetch(&url).await.map_err(|e| e.to_string())?;
                let _ = self.kad_tx.send(kad::Cmd::Bootstrap(data));
                Ok("Kad bootstrap list loaded".into())
            }
        }
    }

    pub fn add_download(&self, hash: Md4Hash, name: &str, size: u64) -> Result<Md4Hash, String> {
        self.add_download_as(hash, name, size, false)
    }

    /// [`Engine::add_download`]; `force` skips the download validator, which refuses
    /// files finished or cancelled before with [`DOWNLOADED_BEFORE`] / [`CANCELLED_BEFORE`].
    pub fn add_download_as(
        &self,
        hash: Md4Hash,
        name: &str,
        size: u64,
        force: bool,
    ) -> Result<Md4Hash, String> {
        if size == 0 || size > MAX_FILE_SIZE {
            return Err("invalid file size".into());
        }
        let name = download::sanitize_name(name);
        let temp = self.cfg().temp_dir.clone();
        {
            let st = self.state();
            if st.downloads.contains_key(&hash) {
                return Err("already downloading this file".into());
            }
            if st.shared.contains_key(&hash) {
                return Err("you already have this file".into());
            }
        }
        if !force && self.cfg().download_validator {
            let st = self.state();
            if st.known.iter().any(|k| k.hash == hash) {
                return Err(DOWNLOADED_BEFORE.into());
            }
            if st.cancelled.contains(&hash) {
                return Err(CANCELLED_BEFORE.into());
            }
        }
        self.state().cancelled.remove(&hash);
        let d = Download::create(&temp, hash, &name, size).map_err(|e| e.to_string())?;
        let twice = {
            let mut st = self.state();
            match st.downloads.entry(hash) {
                std::collections::hash_map::Entry::Occupied(_) => Some(d),
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(d);
                    None
                }
            }
        };
        if let Some(d) = twice {
            // Added at the same time from elsewhere: that one stays.
            let _ = std::fs::remove_file(&d.met_path);
            let _ = std::fs::remove_file(&d.data_path);
            return Err("already downloading this file".into());
        }
        self.emit(Event::DownloadAdded {
            hash,
            name: name.clone(),
        });
        self.log("info", format!("New download: {name}"));
        let _ = self
            .server_tx
            .send(server::Cmd::GetSources(vec![(hash, size)]));
        let _ = self.kad_tx.send(kad::Cmd::FindSources(hash, size));
        Ok(hash)
    }

    /// Starts downloading every file of a collection (eMule's binary
    /// `.emulecollection` or a list of ed2k links). Returns its name and how
    /// many files were added and skipped (already here, or invalid).
    pub async fn import_collection(&self, data: &[u8]) -> Result<(String, usize, usize), String> {
        let c = openmule_storage::collection::parse(data)
            .map_err(|e| format!("not a collection: {e}"))?;
        let (mut added, mut skipped) = (0, 0);
        for f in c.files {
            let have = {
                let st = self.state();
                st.downloads.contains_key(&f.hash) || st.shared.contains_key(&f.hash)
            };
            if have || self.add_link(&Ed2kLink::File(f).to_string()).await.is_err() {
                skipped += 1;
            } else {
                added += 1;
            }
        }
        Ok((c.name, added, skipped))
    }

    /// A collection of shared files (all of them when `hashes` is empty), in
    /// eMule's binary format.
    pub fn export_collection(&self, name: &str, hashes: &[Md4Hash]) -> Result<Vec<u8>, String> {
        let st = self.state();
        let mut files: Vec<_> = st
            .shared
            .values()
            .filter(|f| hashes.is_empty() || hashes.contains(&f.hash))
            .map(|f| openmule_proto::link::FileLink {
                name: f.name.clone(),
                size: f.size,
                hash: f.hash,
                aich: f.aich,
                part_hashes: Vec::new(),
                sources: Vec::new(),
            })
            .collect();
        if files.is_empty() {
            return Err("no such shared files".into());
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        openmule_storage::collection::serialize(&openmule_storage::collection::Collection {
            name: name.to_owned(),
            files,
        })
        .map_err(|e| e.to_string())
    }

    /// Downloads a search result.
    pub fn download_result(&self, search: u32, hash: Md4Hash) -> Result<Md4Hash, String> {
        self.download_result_as(search, hash, false)
    }

    pub fn download_result_as(
        &self,
        search: u32,
        hash: Md4Hash,
        force: bool,
    ) -> Result<Md4Hash, String> {
        let (r, owner) = {
            let st = self.state();
            (st.searches.get(&search))
                .and_then(|s| {
                    let r = s.results.iter().find(|r| r.hash == hash)?;
                    Some((r.clone(), s.owner))
                })
                .ok_or("no such search result")?
        };
        let h = self.add_download_as(r.hash, &r.name, r.size, force)?;
        if let Some(user) = owner {
            self.ask_user_for(&user, h);
        }
        Ok(h)
    }

    pub(crate) fn add_source(
        &self,
        file: &Md4Hash,
        src: &msg::SourceAddr,
        server: Option<SocketAddrV4>,
    ) -> bool {
        let (mut client_id, port) = (src.client_id, src.port);
        let mut st = self.state();
        if let Some(ip) = src.ipv6 {
            // Known by its IPv6 alone: keyed by a stand-in ID (see `ipv6::pseudo_id`).
            if Some(ip) == st.ipv6.local && port == self.tcp_port {
                return false;
            }
            client_id = ipv6::pseudo_id(&ip);
        } else if client_id == msg::IPV6_SENTINEL {
            return false;
        }
        if client_id == 0 || port == 0 {
            return false;
        }
        let our = st.our_id();
        if client_id == our && (port == self.tcp_port || port == self.public_tcp_port()) {
            return false;
        }
        let blocked = match src.ipv6 {
            Some(ip) => st.blocked_addr(&(ip, port).into()),
            None => !msg::is_low_id(client_id) && st.blocked(msg::id_to_ip(client_id)),
        };
        if blocked {
            return false;
        }
        let Some(d) = st
            .downloads
            .get_mut(file)
            .filter(|d| !matches!(d.status, Status::Completing | Status::Complete))
        else {
            return false;
        };
        if let Some(s) = d.sources.get_mut(&(client_id, port)) {
            // A later report may carry what an earlier one lacked (SX2 v1, plain server lists).
            if s.user_hash.is_none() && src.user_hash.is_some() {
                s.user_hash = src.user_hash;
                s.obfuscation = src.crypt & 1 != 0;
            }
            return false;
        }
        if d.sources.len() >= 500 {
            return false;
        }
        let mut s = Source::new(client_id, port);
        s.ipv6 = src.ipv6;
        s.server = server.or(src.server);
        s.user_hash = src.user_hash;
        s.obfuscation = src.crypt & 1 != 0;
        d.sources.insert((client_id, port), s);
        true
    }

    /// Records the Kad buddy (UDP address, buddy ID) a firewalled source is reachable through.
    pub(crate) fn set_buddy(
        &self,
        file: &Md4Hash,
        key: (u32, u16),
        buddy: (SocketAddrV4, [u8; 16]),
        kad: Option<SocketAddrV4>,
    ) {
        if let Some(s) = self
            .state()
            .downloads
            .get_mut(file)
            .and_then(|d| d.sources.get_mut(&key))
        {
            s.buddy = Some(buddy);
            s.set_kad_addr(kad);
        }
    }

    pub fn downloads(&self) -> Vec<DownloadView> {
        let st = self.state();
        let mut v: Vec<_> = st
            .downloads
            .values()
            .map(|d| download_view(d, &st.shared))
            .collect();
        v.sort_by_key(|a| a.name.to_lowercase());
        v
    }

    pub fn download(&self, hash: &Md4Hash) -> Option<(DownloadView, Vec<SourceView>)> {
        let st = self.state();
        let d = st.downloads.get(hash)?;
        let sources = d
            .sources
            .values()
            .map(|s| SourceView {
                user: s.user_hash.map(|h| h.to_string()),
                country: match (s.ipv6, &st.countries) {
                    (_, None) => String::new(),
                    (Some(ip), Some(c)) => c.lookup(ip.into()).unwrap_or_default(),
                    (None, Some(c)) if !msg::is_low_id(s.client_id) => c
                        .lookup(msg::id_to_ip(s.client_id).into())
                        .unwrap_or_default(),
                    _ => String::new(),
                },
                address: if let Some(ip) = s.ipv6 {
                    SocketAddr::from((ip, s.port)).to_string()
                } else if msg::is_low_id(s.client_id) {
                    format!("low ID {}:{}", s.client_id, s.port)
                } else {
                    SocketAddrV4::new(msg::id_to_ip(s.client_id), s.port).to_string()
                },
                state: s.state,
                software: s.software.clone(),
                queue_rank: s.queue_rank,
                available_parts: s.parts.as_ref().map(|p| p.iter().filter(|x| **x).count()),
            })
            .collect();
        Some((download_view(d, &st.shared), sources))
    }

    pub fn pause(&self, hash: &Md4Hash) -> bool {
        self.set_status(hash, Status::Paused)
    }

    pub fn resume(&self, hash: &Md4Hash) -> bool {
        let ok = self.set_status(hash, Status::Downloading);
        self.finish_if_done(hash);
        ok
    }

    /// Completes a download that has every byte checked but no session left to do it:
    /// resumed after its move failed, or loaded after stopping right before the move.
    fn finish_if_done(&self, hash: &Md4Hash) {
        let done = self
            .state()
            .downloads
            .get(hash)
            .filter(|d| d.status == Status::Downloading && d.is_done())
            .map(|d| (d.data_path.clone(), d.size));
        if let Some((path, size)) = done
            && std::fs::metadata(path).is_ok_and(|m| m.len() == size)
        {
            let (e, hash) = (self.clone(), *hash);
            tokio::task::spawn_blocking(move || e.complete(&hash));
        }
    }

    /// Gives a download its part hashes if it lacks them; false if they are not its own.
    /// Parts it already had (a file from before) could not be checked until now.
    pub(crate) fn set_hashset(&self, hash: &Md4Hash, parts: Vec<Md4Hash>) -> bool {
        let (path, checks) = {
            let mut st = self.state();
            let Some(d) = st.downloads.get_mut(hash) else {
                return false;
            };
            if !d.needs_hashset() {
                return true;
            }
            if !d.set_hashset(parts) {
                return false;
            }
            let checks: Vec<_> = d
                .verifying
                .iter()
                .filter_map(|&i| Some((i, d.part_range(i), d.expected_hash(i)?)))
                .collect();
            (d.data_path.clone(), checks)
        };
        if !checks.is_empty() {
            let (e, hash) = (self.clone(), *hash);
            tokio::spawn(async move {
                for (i, range, h) in checks {
                    if let Ok(false) = e.verify_part(&hash, path.clone(), i, range, h).await {
                        e.log(
                            "warn",
                            format!(
                                "Part {i} of a download was corrupt and will be downloaded again"
                            ),
                        );
                    }
                }
                e.finish_if_done(&hash);
            });
        }
        true
    }

    /// Checks a part that has all its bytes and records the result. When the disk can't
    /// be read the download stops with the part missing: resuming fetches it again.
    pub(crate) async fn verify_part(
        &self,
        f: &Md4Hash,
        path: PathBuf,
        part: u64,
        range: std::ops::Range<u64>,
        expected: Md4Hash,
    ) -> std::io::Result<bool> {
        let res = tokio::task::spawn_blocking(move || download::check_part(&path, range, expected))
            .await
            .map_err(std::io::Error::other)
            .and_then(|r| r);
        if let Some(d) = self.state().downloads.get_mut(f) {
            d.verified(part, matches!(res, Ok(true)));
            if let Err(err) = &res {
                d.status = Status::Error;
                d.error = Some(format!("read failed: {err}"));
            }
        }
        res
    }

    fn set_status(&self, hash: &Md4Hash, s: Status) -> bool {
        let _disk = self.disk.lock().expect("disk lock");
        let mut st = self.state();
        let Some(d) = st.downloads.get_mut(hash) else {
            return false;
        };
        if !matches!(
            d.status,
            Status::Downloading | Status::Paused | Status::Error
        ) {
            return false;
        }
        d.status = s;
        d.error = None;
        if s == Status::Downloading {
            // Pausing ended the sessions: ask every idle source again right away.
            let now = Instant::now();
            for src in d.sources.values_mut() {
                if src.state != SourceState::Connecting && src.state != SourceState::Downloading {
                    src.next_try = now;
                }
            }
        }
        let _ = d.save();
        true
    }

    /// Cancels a download and deletes its temporary files.
    pub fn cancel(&self, hash: &Md4Hash) -> bool {
        let Some(d) = self.state().downloads.remove(hash) else {
            return false;
        };
        // A finished download's temp slot (NNN.part) may already belong to a newer download.
        if d.status != Status::Complete {
            let _disk = self.disk.lock().expect("disk lock");
            let _ = std::fs::remove_file(&d.data_path);
            let _ = std::fs::remove_file(&d.met_path);
            let dir = self.cfg().data_dir.clone();
            let cancelled = {
                let mut st = self.state();
                st.cancelled.insert(*hash);
                st.cancelled.clone()
            };
            persist::save_cancelled(&dir, &cancelled);
        }
        self.emit(Event::DownloadRemoved { hash: *hash });
        self.log("info", format!("Cancelled {}", d.name));
        true
    }

    /// Removes finished entries from the list (the files stay in Incoming).
    pub fn clear_completed(&self) -> usize {
        let mut st = self.state();
        let n = st.downloads.len();
        st.downloads.retain(|_, d| d.status != Status::Complete);
        n - st.downloads.len()
    }

    // ------------------------------------------------------------ library & uploads

    /// Where a shared file or a download is on disk.
    pub fn media(&self, hash: &Md4Hash) -> Option<Media> {
        let st = self.state();
        if let Some(f) = st.shared.get(hash) {
            return Some(Media {
                path: f.path.clone(),
                name: f.name.clone(),
                size: f.size,
                gaps: util::Gaps::default(),
            });
        }
        // A finished one that is not shared was deleted.
        let d = st.downloads.get(hash)?;
        if d.status == Status::Complete {
            return None;
        }
        Some(Media {
            path: d.data_path.clone(),
            name: d.name.clone(),
            size: d.size,
            gaps: d.gaps.clone(),
        })
    }

    fn shared_file(&self, hash: &Md4Hash) -> Result<SharedFile, String> {
        let f = self.state().shared.get(hash).cloned();
        f.ok_or_else(|| "not found".into())
    }

    /// Deletes a shared file from the disk. Blocking.
    pub fn delete_file(&self, hash: &Md4Hash) -> Result<(), String> {
        let f = self.shared_file(hash)?;
        std::fs::remove_file(&f.path).map_err(|e| format!("cannot delete {}: {e}", f.name))?;
        self.state().shared.remove(hash);
        self.log("info", format!("Deleted {}", f.name));
        // It may have a copy, and the server should stop offering it.
        tokio::spawn(self.clone().rescan());
        Ok(())
    }

    /// The folders whose files are shared: extra ones, finished downloads and categories'.
    pub fn shared_roots(&self) -> Vec<PathBuf> {
        let c = self.cfg();
        let mut dirs = c.shared_dirs.clone();
        dirs.push(c.incoming_dir.clone());
        // Category folders hold finished downloads, so they are shared too.
        dirs.extend(
            c.categories
                .iter()
                .map(|c| c.incoming_dir.clone())
                .filter(|d| !d.as_os_str().is_empty()),
        );
        dirs.sort();
        dirs.dedup();
        dirs
    }

    /// Renames a shared file, or moves it to another shared folder. Blocking: another
    /// disk means copying it.
    pub fn move_shared(
        &self,
        hash: &Md4Hash,
        name: Option<&str>,
        folder: Option<&Path>,
    ) -> Result<(), String> {
        let old = self.shared_file(hash)?;
        let name = match name {
            Some(n) => download::sanitize_name(n),
            None => old.name.clone(),
        };
        let dir = match folder {
            None => old.path.parent().unwrap_or(Path::new(".")).to_owned(),
            Some(d) => {
                let d = d.canonicalize().map_err(|e| e.to_string())?;
                // Anywhere else it would silently stop being shared.
                let shared = self.shared_roots().iter().any(|r| {
                    r.canonicalize()
                        .is_ok_and(|r| d.strip_prefix(r).is_ok_and(|rest| !hidden(rest)))
                });
                let temp = self.cfg().temp_dir.canonicalize();
                if !shared || !d.is_dir() || temp.is_ok_and(|t| d.starts_with(t)) {
                    return Err("choose one of your shared folders".into());
                }
                d
            }
        };
        let dest = dir.join(&name);
        // On a disk that ignores case, a change of case finds the file itself.
        let same = dest.canonicalize().ok() == old.path.canonicalize().ok();
        if dest.exists() && !same {
            return Err("there is already a file with that name".into());
        }
        move_file(&old.path, &dest).map_err(|e| format!("cannot move {}: {e}", old.name))?;
        {
            let mut guard = self.state();
            let st = &mut *guard;
            let mtime = library::mtime(&dest);
            // known.met finds the hashes by name: without this it would be hashed again.
            if let Some(k) = library::find(&mut st.known, &old.name, old.size, old.mtime) {
                k.mtime = mtime;
                for t in &mut k.tags {
                    if t.id_of() == Some(ft::FILENAME) {
                        *t = Tag::id(ft::FILENAME, TagValue::Str(name.clone()));
                    }
                }
            }
            if let Some(f) = st.shared.get_mut(hash) {
                f.path = dest;
                f.name = name.clone();
                f.mtime = mtime;
            }
            if let Some(d) = st.downloads.get_mut(hash) {
                d.name = name;
            }
        }
        self.save_known();
        // A scan under way listed it at its old place.
        tokio::spawn(self.clone().rescan());
        Ok(())
    }

    pub fn library(&self) -> Vec<SharedView> {
        let st = self.state();
        let queued = st.queued();
        let mut v: Vec<_> = st
            .shared
            .values()
            .map(|f| SharedView {
                link: Ed2kLink::File(openmule_proto::link::FileLink {
                    name: f.name.clone(),
                    size: f.size,
                    hash: f.hash,
                    aich: f.aich,
                    part_hashes: Vec::new(),
                    sources: Vec::new(),
                })
                .to_string(),
                file: f.clone(),
                note: st.my_notes.get(&f.hash).cloned().unwrap_or_default(),
                priority_now: st.priority_for(&f.hash, queued.get(&f.hash).copied().unwrap_or(0)),
                path: f.path.display().to_string(),
            })
            .collect();
        v.sort_by_key(|a| a.file.name.to_lowercase());
        v
    }

    /// Download priority (`low`, `normal`, `high` or `auto`) of a download.
    pub fn set_download_priority(&self, hash: &Md4Hash, p: Priority) -> Result<(), String> {
        if matches!(p, Priority::VeryLow | Priority::VeryHigh) {
            return Err("download priority must be low, normal, high or auto".into());
        }
        let mut st = self.state();
        let d = st.downloads.get_mut(hash).ok_or("unknown download")?;
        d.priority = p;
        d.dirty = true;
        Ok(())
    }

    /// Download the first and last parts, then the rest in order, so the file
    /// can be played while it downloads.
    pub fn set_preview(&self, hash: &Md4Hash, on: bool) -> Result<(), String> {
        let mut st = self.state();
        let d = st.downloads.get_mut(hash).ok_or("unknown download")?;
        d.preview = on;
        d.dirty = true;
        Ok(())
    }

    /// Switch to a connection profile: copy its limits into the config and save.
    pub fn use_profile(&self, name: &str) -> Result<(), String> {
        let mut c = self.cfg().clone();
        let p = c
            .profiles
            .iter()
            .find(|p| p.name == name)
            .cloned()
            .ok_or_else(|| format!("no profile named {name:?}"))?;
        c.max_upload_kbps = p.max_upload_kbps;
        c.max_download_kbps = p.max_download_kbps;
        c.upload_slots = p.upload_slots;
        c.max_connections = p.max_connections;
        self.update_config(c).map_err(|e| e.to_string())?;
        self.state().scheduled = None;
        self.apply_limits();
        Ok(())
    }

    /// Puts a download in a category ("" = none); it must exist in the config.
    pub fn set_category(&self, hash: &Md4Hash, category: &str) -> Result<(), String> {
        if !category.is_empty() && !self.cfg().categories.iter().any(|c| c.name == category) {
            return Err(format!("no category named {category:?}"));
        }
        let mut st = self.state();
        let d = st.downloads.get_mut(hash).ok_or("unknown download")?;
        d.category = category.to_owned();
        d.dirty = true;
        Ok(())
    }

    /// Upload priority of a shared file; saved in known.met.
    pub fn set_upload_priority(&self, hash: &Md4Hash, p: Priority) -> Result<(), String> {
        {
            let mut st = self.state();
            st.shared.get_mut(hash).ok_or("unknown file")?.priority = p;
            if let Some(k) = st.known.iter_mut().find(|k| k.hash == *hash) {
                k.tags.retain(|t| t.id_of() != Some(ft::ULPRIORITY));
                k.tags
                    .push(Tag::id(ft::ULPRIORITY, TagValue::U8(p.to_met())));
            }
        }
        self.save_known();
        Ok(())
    }

    /// Sets our rating (0-5) and comment for a shared or downloading file; peers that
    /// ask for the file and Kad get them. An empty note removes it.
    pub fn set_note(&self, hash: &Md4Hash, rating: u8, comment: &str) -> Result<(), String> {
        if rating > 5 {
            return Err("rating must be 0 to 5".into());
        }
        let comment: String = comment.trim().chars().take(MAX_COMMENT).collect();
        let text = {
            let mut st = self.state();
            if !st.shared.contains_key(hash) && !st.downloads.contains_key(hash) {
                return Err("unknown file".into());
            }
            if rating == 0 && comment.is_empty() {
                st.my_notes.remove(hash);
            } else {
                st.my_notes.insert(*hash, MyNote { rating, comment });
            }
            let by_hex: std::collections::BTreeMap<String, &MyNote> = st
                .my_notes
                .iter()
                .map(|(h, n)| (h.to_string(), n))
                .collect();
            toml::to_string(&by_hex).map_err(|e| e.to_string())?
        };
        util::write_atomic(&self.cfg().data_dir.join("notes.toml"), text.as_bytes())
            .map_err(|e| e.to_string())?;
        let _ = self.kad_tx.send(kad::Cmd::NotesChanged(*hash));
        Ok(())
    }

    /// Comments and ratings others gave a file so far.
    pub fn notes(&self, hash: &Md4Hash) -> Vec<Note> {
        self.state().notes.get(hash).cloned().unwrap_or_default()
    }

    /// Asks Kad for a file's comments and ratings; they arrive in [`Engine::notes`].
    pub fn find_notes(&self, hash: &Md4Hash) -> bool {
        let size = {
            let st = self.state();
            st.downloads
                .get(hash)
                .map(|d| d.size)
                .or_else(|| st.shared.get(hash).map(|f| f.size))
                .or_else(|| {
                    st.searches
                        .values()
                        .flat_map(|s| s.results.iter())
                        .find(|r| r.hash == *hash)
                        .map(|r| r.size)
                })
        };
        let Some(size) = size else { return false };
        self.kad_tx.send(kad::Cmd::FindNotes(*hash, size)).is_ok()
    }

    pub(crate) fn add_notes(&self, file: &Md4Hash, new: Vec<Note>) {
        let mut st = self.state();
        let v = st.notes.entry(*file).or_default();
        for n in new {
            if (n.rating > 0 || !n.comment.is_empty()) && !v.contains(&n) && v.len() < 200 {
                v.push(n);
            }
        }
    }

    pub fn hashing(&self) -> usize {
        self.state().hashing
    }

    /// Rescans shared folders, hashing new files in the background.
    pub async fn rescan(self) {
        if self.scan_waiting.swap(true, Ordering::SeqCst) {
            return; // the scan about to start will see everything this one would
        }
        let _scan = self.scan.lock().await;
        self.scan_waiting.store(false, Ordering::SeqCst);
        let dirs = self.shared_roots();
        let temp = self.cfg().temp_dir.clone();
        let files = tokio::task::spawn_blocking({
            let dirs = dirs.clone();
            move || library::list_files(&dirs, &temp)
        })
        .await
        .unwrap_or_default();
        let paths: std::collections::HashSet<PathBuf> = files.iter().cloned().collect();
        // Gone, or changed since hashed: the latter are hashed again below.
        let shared: Vec<_> = self
            .state()
            .shared
            .values()
            .map(|f| (f.hash, f.path.clone(), (f.size, f.mtime)))
            .collect();
        // Thousands of files, maybe on a network drive: looked at without the lock.
        let gone: HashMap<Md4Hash, PathBuf> = tokio::task::spawn_blocking(move || {
            shared
                .into_iter()
                .filter(|(_, path, stamp)| {
                    !paths.contains(path)
                        || !std::fs::metadata(path)
                            .is_ok_and(|m| (m.len(), library::mtime_of(&m)) == *stamp)
                })
                .map(|(hash, path, _)| (hash, path))
                .collect()
        })
        .await
        .unwrap_or_default();
        self.state()
            .shared
            .retain(|h, f| gone.get(h) != Some(&f.path));
        // New files, and shared ones still without AICH (just completed downloads).
        let todo: Vec<PathBuf> = {
            let st = self.state();
            let have: std::collections::HashSet<&PathBuf> = st
                .shared
                .values()
                .filter(|f| f.aich.is_some())
                .map(|f| &f.path)
                .collect();
            files.into_iter().filter(|p| !have.contains(p)).collect()
        };
        let mut sets: HashSet<AichHash> = {
            let mut st = self.state();
            st.hashing = todo.len();
            st.aich_sets.keys().copied().collect()
        };
        for p in todo {
            if self.scan_waiting.load(Ordering::SeqCst) {
                break;
            }
            let e = self.clone();
            let (res, had) = tokio::task::spawn_blocking(move || {
                let known = |name: &str, size, mtime| {
                    library::find(&mut e.state().known, name, size, mtime).cloned()
                };
                let r = library::share(&p, known, &sets);
                (r.map_err(|e| format!("{}: {e}", p.display())), sets)
            })
            .await
            .expect("hash task");
            sets = had;
            let mut st = self.state();
            st.hashing = st.hashing.saturating_sub(1);
            match res {
                Ok((mut f, leaves)) if f.size > 0 => {
                    if leaves.is_some() {
                        library::remember(&mut st.known, &mut f);
                    }
                    if let (Some(root), Some(leaves)) = (f.aich, leaves) {
                        self.store_aich(&mut st, root, &leaves);
                        sets.insert(root);
                    }
                    // A completed download shared before it was hashed may have changed.
                    st.shared.retain(|h, s| s.path != f.path || *h == f.hash);
                    st.shared.insert(f.hash, f);
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("cannot share {e}"),
            }
        }
        self.save_known();
        let n = {
            let mut st = self.state();
            st.hashing = 0;
            st.shared.len()
        };
        self.emit(Event::Library { files: n });
        let _ = self.server_tx.send(server::Cmd::Offer);
        let _ = self.kad_tx.send(kad::Cmd::Publish);
    }

    /// Saves an AICH hash set and remembers where. The caller's lock on the state keeps
    /// two from being written at once.
    fn store_aich(&self, st: &mut State, root: AichHash, leaves: &[AichHash]) {
        let path = self.cfg().data_dir.join(persist::AICH_SETS);
        match persist::append_aich(&path, &root, leaves) {
            Ok(at) => {
                st.aich_sets.insert(root, at);
            }
            Err(e) => tracing::warn!("saving AICH hash set: {e}"),
        }
    }

    pub fn save_known(&self) {
        // Two saves at once must not leave the older list.
        let _disk = self.disk.lock().expect("disk lock");
        let known = {
            let mut guard = self.state();
            let st = &mut *guard;
            for k in &mut st.known {
                if let Some(f) = st.shared.get(&k.hash)
                    && f.uploaded > k.all_time_uploaded()
                {
                    k.set_all_time_uploaded(f.uploaded);
                }
            }
            st.known.clone()
        };
        if let Ok(data) = openmule_storage::known_met::serialize(&known) {
            let _ = util::write_atomic(&self.cfg().data_dir.join("known.met"), &data);
        }
    }

    pub fn uploads(&self) -> UploadsView {
        let st = self.state();
        let name = |h: &Md4Hash| {
            st.shared
                .get(h)
                .map(|f| f.name.clone())
                .or_else(|| st.downloads.get(h).map(|d| d.name.clone()))
                .unwrap_or_default()
        };
        let weights = st.queue_weights();
        let ratio = |u: &Md4Hash| weights.get(u).copied().unwrap_or(1.0);
        let order = st.uploads.order(&ratio);
        let country = |ip: IpAddr| {
            st.countries
                .as_ref()
                .and_then(|c| c.lookup(ip))
                .unwrap_or_default()
        };
        UploadsView {
            active: st
                .uploads
                .active
                .iter()
                .map(|s| UploadView {
                    country: country(s.addr.ip()),
                    user: s.user_hash,
                    nick: s.nick.clone(),
                    software: s.software.clone(),
                    address: s.addr.to_string(),
                    file: s.file,
                    file_name: name(&s.file),
                    transferred: s.sent,
                    waiting_secs: s.started.elapsed().as_secs(),
                    rank: 0,
                })
                .collect(),
            waiting: order
                .iter()
                .enumerate()
                .map(|(rank, &i)| {
                    let w = &st.uploads.waiting[i];
                    UploadView {
                        country: country(w.addr.ip()),
                        user: w.user_hash,
                        nick: w.nick.clone(),
                        software: w.software.clone(),
                        address: w.addr.to_string(),
                        file: w.file,
                        file_name: name(&w.file),
                        transferred: 0,
                        waiting_secs: w.since.elapsed().as_secs(),
                        rank: rank + 1,
                    }
                })
                .collect(),
        }
    }

    // ------------------------------------------------------------ settings

    /// Applies new settings; most take effect immediately, ports after a restart.
    pub fn update_config(&self, mut new: Config) -> std::io::Result<bool> {
        new.normalize();
        if !new.bind_address.trim().is_empty() && new.bind_ip().is_none() {
            return Err(std::io::Error::other(
                "bind address must be an IPv4 address",
            ));
        }
        for c in &mut new.categories {
            c.name = c.name.trim().to_owned();
        }
        for p in &mut new.profiles {
            p.name = p.name.trim().to_owned();
        }
        let unique = |mut names: Vec<&str>| {
            names.sort_unstable();
            !names.iter().any(|n| n.is_empty()) && !names.windows(2).any(|w| w[0] == w[1])
        };
        if !unique(new.categories.iter().map(|c| c.name.as_str()).collect()) {
            return Err(std::io::Error::other(
                "category names must be unique and not empty",
            ));
        }
        if !unique(new.profiles.iter().map(|p| p.name.as_str()).collect()) {
            return Err(std::io::Error::other(
                "profile names must be unique and not empty",
            ));
        }
        if !new.schedule.iter().all(schedule::Rule::valid) {
            return Err(std::io::Error::other(
                "schedule times must be like 23:00, and days from 1 (Monday) to 7",
            ));
        }
        new.schedule
            .retain(|r| new.profiles.iter().any(|p| p.name == r.profile));
        // Downloads in a removed category fall back to none.
        {
            let mut st = self.state();
            for d in st.downloads.values_mut() {
                if !d.category.is_empty() && !new.categories.iter().any(|c| c.name == d.category) {
                    d.category.clear();
                    d.dirty = true;
                }
            }
        }
        let restart = {
            let mut c = self.cfg();
            let restart = new.tcp_port != c.tcp_port
                || new.udp_port != c.udp_port
                || new.bind_address != c.bind_address
                || new.api_bind != c.api_bind;
            if new.upnp != c.upnp {
                self.upnp_changed.notify_one();
            }
            *c = new;
            let saved = c.save();
            drop(c);
            self.follow_schedule();
            self.apply_limits();
            saved?;
            restart
        };
        tokio::spawn(self.clone().rescan());
        Ok(restart)
    }

    // ------------------------------------------------------------ lifecycle

    /// Saves the downloads that changed. The files are written without the state lock:
    /// a slow disk must not stop the engine.
    fn save_parts(&self) {
        let _disk = self.disk.lock().expect("disk lock");
        let due: Vec<_> = self
            .state()
            .downloads
            .values_mut()
            .filter(|d| d.dirty && d.status != Status::Complete)
            .map(|d| {
                d.dirty = false;
                (d.hash, d.met_path.clone(), d.met_bytes())
            })
            .collect();
        for (hash, path, data) in due {
            if let Err(e) = data.and_then(|data| util::write_atomic(&path, &data)) {
                tracing::warn!("saving {}: {e}", path.display());
                if let Some(d) = self.state().downloads.get_mut(&hash) {
                    d.dirty = true;
                }
            }
        }
    }

    pub fn save_all(&self) {
        self.save_parts();
        let dir = self.cfg().data_dir.clone();
        let (credits, sources, queue) = {
            let st = self.state();
            (
                st.credits.values().cloned().collect::<Vec<Credit>>(),
                persist::sources_json(&st.downloads),
                persist::queue_json(&st.uploads),
            )
        };
        let _ = util::write_atomic(&dir.join("sources.json"), &sources);
        let _ = util::write_atomic(&dir.join("upload_queue.json"), &queue);
        if let Ok(data) = openmule_storage::credits::serialize(&credits) {
            let _ = util::write_atomic(&dir.join("clients.met"), &data);
        }
        self.save_friends();
        self.save_stats(&dir);
        self.save_servers();
    }

    /// Persists everything and stops the network tasks.
    pub async fn shutdown(&self) {
        let _ = self.shutdown.send(true);
        let _ = self.kad_tx.send(kad::Cmd::Save);
        self.save_all();
        self.save_known();
        tokio::time::sleep(Duration::from_millis(200)).await;
        self.log("info", "Shut down cleanly".into());
    }

    // ------------------------------------------------------------ scheduler

    async fn tick_loop(self) {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        let mut shutdown = self.shutdown.subscribe();
        let mut n: u64 = 0;
        if self.cfg().auto_connect {
            tokio::spawn(self.clone().bootstrap());
        }
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                _ = shutdown.changed() => return,
            }
            n += 1;
            if n.is_multiple_of(3) {
                self.watch_bind_address();
            }
            if n % 5 == 1 {
                self.follow_schedule();
            }
            self.update_rates();
            if n.is_multiple_of(2) {
                self.push_transfers();
            }
            self.connect_sources();
            natcb::tick(&self);
            self.grant_slots();
            if n.is_multiple_of(30) {
                let e = self.clone();
                // Progress often; credits, sources, queue and servers every five minutes.
                tokio::task::spawn_blocking(move || {
                    if n.is_multiple_of(300) {
                        e.save_all();
                    } else {
                        e.save_parts();
                    }
                });
            }
            if n.is_multiple_of(3600) {
                self.state().prune();
            }
            if n.is_multiple_of(60) {
                self.ask_sources();
            }
            if n.is_multiple_of(15) {
                self.ask_lan_peers();
            }
            if n.is_multiple_of(60) {
                self.refresh_ipv6();
            }
            // Give the networks a minute and a half to connect first.
            if n >= 90 && n.is_multiple_of(30) {
                self.run_saved_searches();
            }
        }
    }

    /// The kill switch: when the configured `bind_address` (a VPN's, say) disappears, stop
    /// all eD2K and Kad traffic until it is back, so nothing leaks through another route.
    fn watch_bind_address(&self) {
        let Some(ip) = self.cfg().bind_ip() else {
            self.state().vpn_down = false;
            return;
        };
        // Binding only works to an address this machine has right now.
        let present = std::net::UdpSocket::bind((ip, 0)).is_ok();
        let was_down = std::mem::replace(&mut self.state().vpn_down, !present);
        if was_down == !present {
            return;
        }
        if present {
            self.log(
                "info",
                format!("Network address {ip} is back: traffic resumes"),
            );
            if self.cfg().auto_connect {
                self.connect_server(None);
            }
        } else {
            self.log(
                "error",
                format!("Network address {ip} is gone (did the VPN drop?): all traffic is stopped until it is back"),
            );
            self.disconnect_server();
            self.state().sessions.clear();
        }
    }

    /// First start: fetch a server list and connect.
    async fn bootstrap(self) {
        let (empty, url) = (
            self.state().servers.is_empty(),
            self.cfg().server_met_url.clone(),
        );
        if empty
            && !url.is_empty()
            && let Err(e) = self.import_server_met(&url).await
        {
            self.log("warn", format!("Could not download the server list: {e}"));
        }
        self.connect_server(None);
    }

    /// Sends the transfer lists when they changed, so front-ends need not poll them.
    fn push_transfers(&self) {
        if self.events.receiver_count() == 0 {
            return;
        }
        let (downloads, uploads) = (self.downloads(), self.uploads());
        let digest = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_vec(&(&downloads, &uploads))
                .unwrap_or_default()
                .hash(&mut h);
            h.finish()
        };
        if std::mem::replace(&mut self.state().transfers_sent, digest) != digest {
            self.emit(Event::Transfers { downloads, uploads });
        }
    }

    fn update_rates(&self) {
        let (down, up) = {
            let mut st = self.state();
            st.totals.tick();
            let (down, up) = (st.totals.down_rate, st.totals.up_rate);
            for d in st.downloads.values_mut() {
                d.rate = (d.rate * 4 + d.rate_bytes) / 5;
                d.rate_bytes = 0;
            }
            (down, up)
        };
        self.emit(Event::Stats {
            download_rate: down,
            upload_rate: up,
        });
    }

    /// Server source requests every 20 minutes per file (eMule's interval).
    fn ask_sources(&self) {
        let mut st = self.state();
        let now = Instant::now();
        let due: Vec<(Md4Hash, u64)> = st
            .downloads
            .values_mut()
            .filter(|d| d.status == Status::Downloading)
            .filter(|d| {
                d.last_source_ask
                    .is_none_or(|t| now.duration_since(t) > Duration::from_secs(20 * 60))
            })
            .map(|d| {
                d.last_source_ask = Some(now);
                (d.hash, d.size)
            })
            .collect();
        drop(st);
        if !due.is_empty() {
            for (h, s) in &due {
                let _ = self.kad_tx.send(kad::Cmd::FindSources(*h, *s));
            }
            let _ = self.server_tx.send(server::Cmd::GetSources(due));
        }
    }

    /// Offers every LAN peer as a source for every running download, again every ten
    /// minutes for those that did not have it.
    fn ask_lan_peers(&self) {
        let now = Instant::now();
        let due = {
            let mut guard = self.state();
            let st = &mut *guard;
            if st.lan_peers.is_empty() {
                st.lan_asked.clear();
                return;
            }
            st.lan_asked
                .retain(|_, t| now.duration_since(*t) < Duration::from_secs(10 * 60));
            let mut due = Vec::new();
            for d in st
                .downloads
                .values()
                .filter(|d| d.status == Status::Downloading)
            {
                for (&peer, p) in &st.lan_peers {
                    if st.lan_asked.contains_key(&(d.hash, peer)) {
                        continue;
                    }
                    st.lan_asked.insert((d.hash, peer), now);
                    let src = msg::SourceAddr {
                        client_id: msg::ip_to_id(p.ip),
                        port: p.port,
                        user_hash: Some(peer),
                        crypt: 1,
                        ipv6: None,
                        server: None,
                    };
                    due.push((d.hash, src));
                }
            }
            due
        };
        for (file, src) in due {
            self.add_source(&file, &src, None);
        }
    }

    fn connect_sources(&self) {
        let max = self.limits().max_connections;
        let (obfuscation, required) = {
            let c = self.cfg();
            (
                c.obfuscation || c.require_obfuscation,
                c.require_obfuscation,
            )
        };
        let mut st = self.state();
        let now = Instant::now();
        let our_id = st.our_id();
        let we_high = our_id != 0 && !msg::is_low_id(our_id);
        // LowID to LowID through a hole-punching server (NAT-T), at most 8 asks in flight.
        let punch_ok = !we_high
            && self.natt.get().is_some()
            && st
                .server
                .as_ref()
                .is_some_and(|s| s.flags & msg::srvflag::LOWID_HOLEPUNCH != 0);
        st.punches
            .retain(|_, t| now.duration_since(*t) < Duration::from_secs(30));
        let mut punch_room = 8usize.saturating_sub(st.punches.len());
        let mut punches = Vec::new();
        // Firewalled on Kad too: meet NAT-T sources through their buddy, 8 per pass.
        let natt_on = self.natt.get().is_some();
        let mut rv_room = 8usize;
        let mut kad_rv = Vec::new();
        // NAT callbacks: through our server, or the source's own (cross-server).
        let natcb_ok = !we_high && natt_on && natcb::can_request(&st);
        let foreign = if natt_on {
            natcb::foreign_servers(&st)
        } else {
            Default::default()
        };
        let mut natcbs = Vec::new();
        let mut foreigns = Vec::new();
        let server_addr = st
            .server
            .as_ref()
            .and_then(|s| s.address.parse::<SocketAddrV4>().ok());
        // LowID to LowID: the server can have the source dial our IPv6 instead.
        let v6_callback = !we_high && st.ipv6.can_request_callback();
        let refused = st.ipv6.callback_refused.clone();
        st.callbacks
            .retain(|_, (_, t)| now.duration_since(*t) < Duration::from_secs(60));
        st.kad_callbacks
            .retain(|_, (_, _, t)| now.duration_since(*t) < Duration::from_secs(60));
        // Reachable over TCP: needed for anyone to call us back.
        let reachable = we_high || (st.kad.connected && !st.kad.firewalled);
        let kad_up = st.kad.connected;
        let mut budget = max.saturating_sub(st.sessions.len());
        let connected: std::collections::HashSet<SocketAddr> =
            st.sessions.values().map(|s| s.addr).collect();
        let v6 = st.ipv6.listener && st.ipv6.local.is_some();
        let mut connect = Vec::new();
        let mut callbacks = Vec::new();
        let mut kad_callbacks = Vec::new();
        let mut direct = Vec::new();
        let mut reasks = Vec::new();
        // Higher priority downloads get the connection budget first.
        let mut order: Vec<_> = st
            .downloads
            .values()
            .map(|d| {
                (
                    std::cmp::Reverse(d.priority.download(d.sources.len())),
                    d.hash,
                )
            })
            .collect();
        order.sort();
        for (_, h) in order {
            let Some(d) = st.downloads.get_mut(&h) else {
                continue;
            };
            if d.status != Status::Downloading {
                continue;
            }
            let parts = d.part_status();
            for s in d.sources.values_mut() {
                if budget == 0 {
                    break;
                }
                // Sources that cannot obfuscate stay unused when it is required.
                if required && !(s.obfuscation && s.user_hash.is_some()) {
                    continue;
                }
                // Queued with a UDP-capable source: ask again over UDP, not TCP.
                if s.state == SourceState::Queued
                    && reachable
                    && kad_up
                    && !s.udp_failed
                    && s.udp_port != 0
                    && s.udp_version >= 3
                    && !msg::is_low_id(s.client_id)
                    && (s.ipv6.is_none() || v6)
                {
                    match s.reask_sent {
                        Some(t) if now.duration_since(t) > reask::ANSWER_TIME => {
                            s.reask_sent = None;
                            s.udp_failed = true; // fall through to TCP below
                        }
                        Some(_) => continue,
                        None if s.next_try <= now => {
                            s.reask_sent = Some(now);
                            let to = match s.ipv6 {
                                Some(ip) => SocketAddr::from((ip, s.udp_port)),
                                None => (msg::id_to_ip(s.client_id), s.udp_port).into(),
                            };
                            let p = reask::ping(&d.hash, &parts, s.udp_version);
                            reasks.push((to, p, s.obfuscation.then_some(s.user_hash).flatten()));
                            continue;
                        }
                        None => continue,
                    }
                }
                // A callback that never came: retry later like a failed connect.
                if s.state == SourceState::Connecting
                    && msg::is_low_id(s.client_id)
                    && s.next_try <= now
                {
                    s.state = SourceState::Failed;
                    s.failures += 1;
                    s.next_try = now + Duration::from_secs(60 * u64::from(s.failures.min(30)));
                    continue;
                }
                if !matches!(
                    s.state,
                    SourceState::Idle
                        | SourceState::Failed
                        | SourceState::Queued
                        | SourceState::NoNeededParts
                ) || s.next_try > now
                {
                    continue;
                }
                // Known by its IPv6: dial that, when we have IPv6 at all.
                if let Some(ip) = s.ipv6 {
                    let addr = SocketAddr::from((ip, s.port));
                    if v6 && !connected.contains(&addr) {
                        s.state = SourceState::Connecting;
                        let crypt = (obfuscation && s.obfuscation)
                            .then_some(s.user_hash)
                            .flatten();
                        connect.push((addr, d.hash, crypt));
                        budget -= 1;
                    }
                    continue;
                }
                if msg::is_low_id(s.client_id) {
                    if let (Some(ip), Some(u)) = (s.direct, s.user_hash) {
                        if reachable && kad_up {
                            let to = SocketAddrV4::new(ip, s.udp_port);
                            direct.push((to, u, s.obfuscation, d.hash, s.client_id));
                            s.state = SourceState::Connecting;
                            s.next_try = now + Duration::from_secs(60);
                            budget -= 1;
                        } else if let (true, true, Some(k)) = (kad_up, natt_on, s.kad_addr)
                            && rv_room > 0
                        {
                            let f = s.kad_former.clone();
                            kad_rv.push((None, k, f, u, d.hash, s.client_id, s.obfuscation));
                            rv_room -= 1;
                            s.state = SourceState::Connecting;
                            s.next_try = now + Duration::from_secs(60);
                            budget -= 1;
                        }
                        continue;
                    }
                    if let (Some(b), Some(u)) = (s.buddy, s.user_hash) {
                        if reachable && kad_up {
                            kad_callbacks.push((b, u, d.hash, s.client_id));
                            s.state = SourceState::Connecting;
                            s.next_try = now + Duration::from_secs(60);
                            budget -= 1;
                        } else if let (true, true, Some(k)) = (kad_up, natt_on, s.kad_addr)
                            && rv_room > 0
                        {
                            let f = s.kad_former.clone();
                            kad_rv.push((Some(b), k, f, u, d.hash, s.client_id, s.obfuscation));
                            rv_room -= 1;
                            s.state = SourceState::Connecting;
                            s.next_try = now + Duration::from_secs(60);
                            budget -= 1;
                        }
                        continue;
                    }
                    let ours = s.server.is_some() && s.server == server_addr;
                    if ours && (we_high || (v6_callback && !refused.contains(&s.client_id))) {
                        callbacks.push((s.client_id, d.hash));
                        s.state = SourceState::Connecting;
                        s.next_try = now + Duration::from_secs(60);
                        budget -= 1;
                    } else if ours && punch_ok && punch_room > 0 {
                        punches.push((s.client_id, d.hash));
                        punch_room -= 1;
                        s.state = SourceState::Connecting;
                        s.next_try = now + Duration::from_secs(60);
                        budget -= 1;
                    } else if s.client_id & 1 == 1
                        && ((ours && natcb_ok)
                            || (!ours && s.server.is_some_and(|a| foreign.contains(&a))))
                    {
                        match s.server.filter(|_| !ours) {
                            Some(srv) => foreigns.push((srv, s.client_id, s.user_hash, d.hash)),
                            None => natcbs.push((s.client_id, d.hash)),
                        }
                        s.state = SourceState::Connecting;
                        s.next_try = now + Duration::from_secs(60);
                        budget -= 1;
                    }
                    continue;
                }
                let addr = SocketAddr::from((msg::id_to_ip(s.client_id), s.port));
                if connected.contains(&addr) {
                    continue;
                }
                s.state = SourceState::Connecting;
                let crypt = (obfuscation && s.obfuscation)
                    .then_some(s.user_hash)
                    .flatten();
                connect.push((addr, d.hash, crypt));
                budget -= 1;
            }
        }
        for (id, h) in callbacks.iter().chain(&punches) {
            st.callbacks.insert(*id, (*h, now));
        }
        for (id, _) in &punches {
            st.punches.insert(*id, now);
        }
        for (_, user, file, id) in &kad_callbacks {
            st.kad_callbacks.insert(*user, (*file, *id, now));
        }
        for (_, user, _, file, id) in &direct {
            st.kad_callbacks.insert(*user, (*file, *id, now));
        }
        for (_, _, _, user, file, id, _) in &kad_rv {
            st.kad_callbacks.insert(*user, (*file, *id, now));
        }
        drop(st);
        for (buddy, target, former, user, file, _, crypt) in kad_rv {
            match buddy {
                Some(b) => natt::kad_rendezvous(self, b, target, &former, user, file, crypt),
                None => natt::direct_rendezvous(self, target, &former, user, crypt),
            }
        }
        for (to, p, user) in reasks {
            let bytes = reask::wrap(self, &p, user.as_ref(), to.ip());
            let _ = self.kad_tx.send(kad::Cmd::SendUdp(to, bytes));
        }
        for (to, user, crypt, ..) in direct {
            tracing::debug!("asking firewalled source {to} for a direct callback");
            let p = reask::direct_callback(self, false);
            let bytes = reask::wrap(self, &p, crypt.then_some(&user), (*to.ip()).into());
            let _ = self.kad_tx.send(kad::Cmd::SendUdp(to.into(), bytes));
        }
        for ((addr, buddy), _, file, _) in kad_callbacks {
            let _ = self.kad_tx.send(kad::Cmd::Callback { addr, buddy, file });
        }
        for (id, _) in callbacks {
            let cmd = if we_high {
                server::Cmd::Callback(id)
            } else {
                server::Cmd::Ipv6Callback(id)
            };
            let _ = self.server_tx.send(cmd);
        }
        for (id, _) in punches {
            let _ = self.server_tx.send(server::Cmd::HolePunch(id));
        }
        for (id, file) in natcbs {
            natcb::request(self, id, file);
        }
        for (srv, id, hash, file) in foreigns {
            natcb::request_foreign(self, srv, id, hash, file);
        }
        for (addr, file, crypt) in connect {
            tokio::spawn(peer::connect(self.clone(), addr, Some(file), crypt));
        }
    }

    fn grant_slots(&self) {
        let slots = self.limits().upload_slots;
        let auto = self.cfg().powershare_auto;
        let mut st = self.state();
        st.uploads.power = st.power_files(auto);
        st.uploads.power_slots = (slots / 2).max(1);
        let ratios = st.queue_weights();
        let (granted, call) = st
            .uploads
            .grant(slots, &|u| ratios.get(u).copied().unwrap_or(1.0));
        for sid in granted {
            if let Some(s) = st.sessions.get(&sid) {
                let _ = s.tx.send(peer::Cmd::Grant);
            }
        }
        let connected: std::collections::HashSet<SocketAddr> =
            st.sessions.values().map(|s| s.addr).collect();
        drop(st);
        let obfuscation = self.cfg().obfuscation;
        for (addr, crypt) in call {
            if !connected.contains(&addr) {
                tracing::debug!("calling back {addr} for an upload slot");
                let crypt = crypt.filter(|_| obfuscation);
                tokio::spawn(peer::connect(self.clone(), addr, None, crypt));
            }
        }
    }

    /// Records a session-level source state change.
    pub(crate) fn set_source(
        &self,
        file: &Md4Hash,
        addr: SocketAddr,
        client_id: u32,
        f: impl FnOnce(&mut Source),
    ) {
        let mut st = self.state();
        let blocked = st.blocked_addr(&addr);
        let Some(d) = st
            .downloads
            .get_mut(file)
            .filter(|d| !matches!(d.status, Status::Completing | Status::Complete))
        else {
            return;
        };
        let key = d.sources.keys().copied().find(|&(id, port)| {
            (id == client_id && port == addr.port())
                || (id == ipv6::peer_id(&addr) && port == addr.port())
        });
        if key.is_none() && blocked {
            return; // a ban dropped this source: don't bring it back
        }
        let key = key.unwrap_or_else(|| {
            let k = (client_id, addr.port());
            let mut s = Source::new(client_id, addr.port());
            if let IpAddr::V6(ip) = addr.ip() {
                s.ipv6 = Some(ip);
            }
            d.sources.insert(k, s);
            k
        });
        if let Some(s) = d.sources.get_mut(&key) {
            f(s);
        }
    }

    /// Moves a verified download to the incoming folder and shares it.
    pub(crate) fn complete(&self, hash: &Md4Hash) {
        let Some((data, name, size, parts, category)) = ({
            let mut st = self.state();
            // Two sessions may finish the same file: only the first one moves it.
            st.downloads
                .get_mut(hash)
                .filter(|d| d.status == Status::Downloading && d.is_done())
                .map(|d| {
                    d.status = Status::Completing;
                    (
                        d.data_path.clone(),
                        d.name.clone(),
                        d.size,
                        d.part_hashes.clone(),
                        d.category.clone(),
                    )
                })
        }) else {
            return;
        };
        let incoming = self.cfg().incoming_for(&category);
        let _ = std::fs::create_dir_all(&incoming);
        // Names loaded from imported part.met files never went through add_download.
        let dest = download::unique_path(&incoming, &download::sanitize_name(&name));
        let moved = move_file(&data, &dest);
        let _disk = self.disk.lock().expect("disk lock");
        let mut st = self.state();
        let Some(d) = st.downloads.get_mut(hash) else {
            return;
        };
        match moved {
            Ok(()) => {
                let _ = std::fs::remove_file(&d.met_path);
                d.status = Status::Complete;
                d.dirty = false;
                d.sources.clear();
                let file = SharedFile {
                    hash: *hash,
                    path: dest.clone(),
                    name: dest
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or(name.clone()),
                    size,
                    part_hashes: parts,
                    uploaded: 0,
                    requests: 0,
                    accepted: 0,
                    priority: Priority::Auto,
                    // Filled in by the rescan below, which builds the AICH set.
                    aich: None,
                    mtime: library::mtime(&dest),
                };
                st.shared.insert(*hash, file);
                st.totals.session.completed += 1;
                drop(st);
                self.log("info", format!("Download complete: {name}"));
                self.emit(Event::DownloadCompleted { hash: *hash, name });
                let _ = self.server_tx.send(server::Cmd::Offer);
                tokio::spawn(self.clone().rescan());
            }
            Err(e) => {
                d.status = Status::Error;
                d.error = Some(format!("cannot move to {}: {e}", incoming.display()));
                drop(st);
                self.log("error", format!("Completing {name} failed: {e}"));
            }
        }
    }
}

fn download_view(d: &Download, shared: &HashMap<Md4Hash, SharedFile>) -> DownloadView {
    let completed = d.size - d.gaps.missing();
    let parts: String = (0..d.part_count())
        .map(|i| {
            let r = d.part_range(i);
            let missing: u64 = d.gaps.within(r.clone()).map(|g| g.end - g.start).sum();
            if missing == 0 {
                '#'
            } else if missing < r.end - r.start {
                '-'
            } else {
                ' '
            }
        })
        .collect();
    let active = d
        .sources
        .values()
        .filter(|s| s.state == SourceState::Downloading)
        .count();
    let queued = d
        .sources
        .values()
        .filter(|s| s.state == SourceState::Queued)
        .count();
    let hint = match d.status {
        Status::Downloading if d.sources.is_empty() => {
            Some("Looking for sources: nobody sharing this file has been found yet. It can take a while for rare files.".into())
        }
        Status::Downloading if active == 0 && queued > 0 => {
            Some(format!("Waiting in line at {queued} source(s); downloads start when a slot frees up."))
        }
        Status::Downloading if active == 0 => Some("Connecting to sources…".into()),
        _ => None,
    };
    DownloadView {
        hash: d.hash,
        name: d.name.clone(),
        size: d.size,
        completed,
        progress: if d.size > 0 {
            completed as f64 / d.size as f64
        } else {
            0.0
        },
        status: d.status,
        rate: d.rate,
        eta_secs: (d.rate > 0).then(|| d.gaps.missing() / d.rate),
        sources: d.sources.len(),
        active_sources: active,
        queued_sources: queued,
        parts,
        corrupted_parts: d.corrupted_parts,
        error: d.error.clone(),
        link: Ed2kLink::File(openmule_proto::link::FileLink {
            name: d.name.clone(),
            size: d.size,
            hash: d.hash,
            aich: None,
            part_hashes: Vec::new(),
            sources: Vec::new(),
        })
        .to_string(),
        hint,
        priority: d.priority,
        priority_now: d.priority.download(d.sources.len()),
        preview: d.preview,
        category: d.category.clone(),
        path: (d.status == Status::Complete)
            .then(|| shared.get(&d.hash))
            .flatten()
            .map(|f| f.path.display().to_string()),
    }
}

/// Server-side filters are advisory; apply the size/type limits locally too.
fn matches_query(q: &SearchQuery, r: &SearchResult) -> bool {
    q.min_size.is_none_or(|m| r.size >= m)
        && q.max_size.is_none_or(|m| r.size <= m)
        && q.file_type
            .as_deref()
            .is_none_or(|t| t.is_empty() || r.file_type.eq_ignore_ascii_case(t))
}

pub fn version_string() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

pub(crate) async fn resolve(host: &str, port: u16) -> Option<Ipv4Addr> {
    tokio::net::lookup_host((host, port))
        .await
        .ok()?
        .find_map(|a| match a {
            std::net::SocketAddr::V4(v4) => Some(*v4.ip()),
            _ => None,
        })
}

/// Whether any folder of `p` is hidden (those are not shared).
fn hidden(p: &Path) -> bool {
    p.iter().any(|c| c.to_string_lossy().starts_with('.'))
}

/// Less than this free is worth a warning.
const LOW_DISK: u64 = 5 << 30;

/// Moves a file, also to another disk, keeping its modification time (its hashes are
/// known by it). Copied under a hidden name, which is never shared, so a copy cut short
/// can't pass for the file.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to).or_else(|_| {
        let dir = to.parent().unwrap_or(Path::new("."));
        let tmp = dir.join(format!(".openmule-{:08x}.tmp", util::random_u32()));
        std::fs::copy(from, &tmp)
            .and_then(|_| {
                if let Ok(t) = std::fs::metadata(from).and_then(|m| m.modified()) {
                    let _ = File::options()
                        .write(true)
                        .open(&tmp)
                        .and_then(|f| f.set_modified(t));
                }
                std::fs::rename(&tmp, to)
            })
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })?;
        std::fs::remove_file(from).inspect_err(|_| {
            let _ = std::fs::remove_file(to);
        })
    })
}

/// Free bytes on the file system holding `path` (best effort).
fn free_space(path: &std::path::Path) -> Option<u64> {
    fs4::available_space(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(size: u64, file_type: &str) -> SearchResult {
        SearchResult {
            hash: Md4Hash::default(),
            name: "x".into(),
            size,
            sources: 1,
            complete_sources: 0,
            file_type: file_type.into(),
            artist: None,
            album: None,
            title: None,
            length: None,
            bitrate: None,
            codec: None,
            known: false,
            trust: trust::Verdict::Ok,
            trust_reasons: Vec::new(),
            new: false,
            names: Vec::new(),
        }
    }

    #[test]
    fn query_filters_apply_locally() {
        let any = SearchQuery::default();
        assert!(matches_query(&any, &result(5, "")));
        let q = SearchQuery {
            min_size: Some(10),
            max_size: Some(20),
            file_type: Some("Video".into()),
            ..SearchQuery::default()
        };
        assert!(matches_query(&q, &result(10, "video")));
        assert!(matches_query(&q, &result(20, "Video")));
        assert!(!matches_query(&q, &result(9, "Video")));
        assert!(!matches_query(&q, &result(21, "Video")));
        assert!(!matches_query(&q, &result(15, "Audio")));
        let empty_type = SearchQuery {
            file_type: Some(String::new()),
            ..SearchQuery::default()
        };
        assert!(matches_query(&empty_type, &result(1, "Audio")));
    }

    /// Two engines over IPv6 loopback: the downloader knows the source by its IPv6 alone,
    /// as from a server's sentinel record or a Kad `ip6` tag.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn downloads_from_an_ipv6_only_source() {
        if std::net::TcpListener::bind("[::1]:0").is_err() {
            return; // no IPv6 on this machine
        }
        let root = std::env::temp_dir().join(format!("openmule-v6-{}", util::random_u32()));
        let config = |name: &str| {
            let d = root.join(name);
            Config {
                tcp_port: 0,
                udp_port: 0,
                data_dir: d.join("config"),
                temp_dir: d.join("temp"),
                incoming_dir: d.join("incoming"),
                shared_dirs: vec![d.join("shared")],
                auto_connect: false,
                kad: false,
                upnp: false,
                countries: false,
                ..Config::default()
            }
        };
        let (ca, cb) = (config("alice"), config("bob"));
        std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
        let data: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 + i / 13) as u8).collect();
        std::fs::write(ca.shared_dirs[0].join("v6.bin"), &data).unwrap();
        let alice = Engine::start(ca).await.unwrap();
        let bob = Engine::start(cb).await.unwrap();
        assert!(alice.state().ipv6.listener, "the IPv6 listener is up");
        async fn until(what: &str, f: impl Fn() -> bool) {
            for _ in 0..600 {
                if f() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            panic!("timed out waiting for {what}");
        }
        until("alice to hash", || alice.library().len() == 1).await;
        let f = alice.library()[0].file.clone();
        bob.add_download(f.hash, &f.name, f.size).unwrap();
        // Loopback is no global address: pretend bob has one so it dials IPv6 at all.
        bob.state().ipv6.local = Some("2a01:4f8::1".parse().unwrap());
        let src = msg::SourceAddr {
            ipv6: Some(Ipv6Addr::LOCALHOST),
            ..msg::SourceAddr::new(msg::IPV6_SENTINEL, alice.tcp_port)
        };
        assert!(bob.add_source(&f.hash, &src, None));
        until("the download over IPv6", || {
            bob.downloads()
                .first()
                .is_some_and(|d| d.status == Status::Complete)
        })
        .await;
        let got = std::fs::read(bob.cfg().incoming_dir.join("v6.bin")).unwrap();
        assert!(got == data);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn downloads_between_two_lowids_over_natt() {
        let _serial = natt::SERIAL.lock().await;
        let root = std::env::temp_dir().join(format!("openmule-natt-{}", util::random_u32()));
        let config = |name: &str| {
            let d = root.join(name);
            Config {
                tcp_port: 0,
                udp_port: 0,
                data_dir: d.join("config"),
                temp_dir: d.join("temp"),
                incoming_dir: d.join("incoming"),
                shared_dirs: vec![d.join("shared")],
                auto_connect: false,
                // Kad runs the UDP socket NAT-T rides on; it finds no nodes here.
                nodes_dat_url: "http://127.0.0.1:1/nodes.dat".into(),
                upnp: false,
                countries: false,
                ..Config::default()
            }
        };
        let (ca, cb) = (config("alice"), config("bob"));
        std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
        let data: Vec<u8> = (0..3_000_000u32).map(|i| (i * 11 + i / 7) as u8).collect();
        std::fs::write(ca.shared_dirs[0].join("natt.bin"), &data).unwrap();
        let alice = Engine::start(ca).await.unwrap();
        let bob = Engine::start(cb).await.unwrap();
        let server: SocketAddrV4 = "127.0.0.1:1".parse().unwrap();
        // Both LowIDs on one server, which has no other way to bring them together.
        for (e, id) in [(&alice, 5), (&bob, 6)] {
            e.state().server = Some(ConnectedServer {
                address: server.to_string(),
                name: String::new(),
                client_id: id,
                high_id: false,
                flags: 0,
                users: 0,
                files: 0,
                nat_callback: false,
                wake: false,
            });
        }
        async fn until(what: &str, f: impl Fn() -> bool) {
            for _ in 0..600 {
                if f() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            panic!("timed out waiting for {what}");
        }
        until("alice to hash", || alice.library().len() == 1).await;
        let f = alice.library()[0].file.clone();
        bob.add_download(f.hash, &f.name, f.size).unwrap();
        assert!(bob.add_source(
            &f.hash,
            &msg::SourceAddr::new(5, alice.tcp_port),
            Some(server)
        ));
        // What the server's hole-punch info does on each side: bob asked, so bob dials.
        bob.state().callbacks.insert(5, (f.hash, Instant::now()));
        let lo = Ipv4Addr::LOCALHOST;
        natt::rendezvous(
            &alice,
            SocketAddrV4::new(lo, bob.udp_port),
            bob.user_hash,
            true,
            false,
        );
        natt::rendezvous(
            &bob,
            SocketAddrV4::new(lo, alice.udp_port),
            alice.user_hash,
            true,
            true,
        );
        until("the download over NAT-T", || {
            bob.downloads()
                .first()
                .is_some_and(|d| d.status == Status::Complete)
        })
        .await;
        let got = std::fs::read(bob.cfg().incoming_dir.join("natt.bin")).unwrap();
        assert!(got == data);
        alice.shutdown().await;
        bob.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn downloads_after_a_server_nat_callback() {
        use openmule_proto::crypt;
        use openmule_proto::opcodes::{server_udp, st as tag};
        let _serial = natt::SERIAL.lock().await;
        let (root, alice, bob, data) = natt_pair("natcb").await;
        let lo = Ipv4Addr::LOCALHOST;
        let server = tokio::net::UdpSocket::bind((lo, 0)).await.unwrap();
        let obf = server.local_addr().unwrap().port();
        let tcp = SocketAddrV4::new(lo, 1);
        let key = 0x1234_5678;
        // Both LowIDs on one callback-active server whose UDP key we know.
        for (e, id) in [(&alice, 5), (&bob, 9)] {
            e.add_server(lo, 1, None);
            let mut st = e.state();
            let s = st.servers.iter_mut().find(|s| s.addr() == tcp).unwrap();
            s.entry.set_number(tag::UDPKEY, key);
            s.udp_key_for = Some(None);
            s.entry.set_number(tag::UDPPORTOBFUSCATION, u32::from(obf));
            st.server = Some(ConnectedServer {
                address: tcp.to_string(),
                name: String::new(),
                client_id: id,
                high_id: false,
                flags: msg::srvflag::NAT_CALLBACK,
                users: 0,
                files: 0,
                nat_callback: true,
                wake: false,
            });
        }
        let file = bob.downloads()[0].hash;
        assert!(bob.add_source(&file, &msg::SourceAddr::new(5, alice.tcp_port), Some(tcp)));
        // The server: bob's request reaches alice, and alice's reverse reaches bob.
        let mut buf = [0u8; 512];
        let mut forwarded = 0;
        while forwarded < 2 {
            let (len, from) =
                tokio::time::timeout(Duration::from_secs(20), server.recv_from(&mut buf))
                    .await
                    .expect("a callback request")
                    .unwrap();
            let Some(d) = crypt::decrypt_server_udp(&buf[..len], key, false) else {
                continue; // another test's punch
            };
            let p = openmule_proto::packet::Packet::decode_udp(&d).unwrap();
            assert_eq!(p.opcode, server_udp::NAT_CALLBACKREQUEST);
            let target = u32::from_le_bytes(p.payload[..4].try_into().unwrap());
            let requester = u32::from_le_bytes(p.payload[4..8].try_into().unwrap());
            let (to, who) = match (target, requester) {
                (5, 9) => (alice.udp_port, &bob),
                (9, 5) => (bob.udp_port, &alice),
                _ => panic!("unexpected request {target} from {requester}"),
            };
            assert_eq!(from.port(), who.udp_port, "sent from the client UDP socket");
            let mut f = lo.octets().to_vec();
            f.extend_from_slice(&who.udp_port.to_le_bytes());
            f.extend_from_slice(&requester.to_le_bytes());
            f.push(1);
            f.extend_from_slice(&who.user_hash.0);
            let fwd = openmule_proto::packet::Packet::new(
                openmule_proto::opcodes::proto::EDONKEY,
                server_udp::NAT_CALLBACKREQUESTED_UDP,
                f,
            );
            let bytes = crypt::encrypt_server_udp(&fwd.encode_udp(), key, 77, false);
            server.send_to(&bytes, (lo, to)).await.unwrap();
            forwarded += 1;
        }
        natt_done(root, alice, bob, data).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn downloads_after_a_cross_server_nat_callback() {
        use openmule_proto::crypt;
        use openmule_proto::opcodes::{server_udp, st as tag};
        let _serial = natt::SERIAL.lock().await;
        let (root, alice, bob, data) = natt_pair("natcb-x").await;
        let lo = Ipv4Addr::LOCALHOST;
        let server = tokio::net::UdpSocket::bind((lo, 0)).await.unwrap();
        let obf = server.local_addr().unwrap().port();
        let tcp = SocketAddrV4::new(lo, 1);
        let key = 0x0BAD_CAFE;
        // Alice is logged in to a wake server; bob only knows it from his server list.
        for e in [&alice, &bob] {
            e.add_server(lo, 1, None);
            let mut st = e.state();
            let s = st.servers.iter_mut().find(|s| s.addr() == tcp).unwrap();
            s.entry.set_number(tag::UDPKEY, key);
            s.udp_key_for = Some(None);
            s.entry.set_number(tag::UDPPORTOBFUSCATION, u32::from(obf));
            s.entry
                .set_number(tag::UDPFLAGS, msg::udpflag::FOREIGN_NAT_CALLBACK);
        }
        alice.state().server = Some(ConnectedServer {
            address: tcp.to_string(),
            name: String::new(),
            client_id: 5,
            high_id: false,
            flags: msg::srvflag::NAT_CALLBACK | msg::srvflag::PUNCH_WAKE,
            users: 0,
            files: 0,
            nat_callback: true,
            wake: true,
        });
        let file = bob.downloads()[0].hash;
        let src = msg::SourceAddr {
            server: Some(tcp),
            ..msg::SourceAddr::new(5, alice.tcp_port)
        };
        assert!(bob.add_source(&file, &src, None));
        let mut buf = [0u8; 512];
        let p = loop {
            let (len, _) =
                tokio::time::timeout(Duration::from_secs(20), server.recv_from(&mut buf))
                    .await
                    .expect("a cross-server request")
                    .unwrap();
            if let Some(d) = crypt::decrypt_server_udp(&buf[..len], key, false) {
                break openmule_proto::packet::Packet::decode_udp(&d).unwrap();
            }
        };
        assert_eq!(p.opcode, server_udp::NAT_CALLBACKREQUEST);
        assert_eq!(p.payload[..8], [5, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(p.payload[9..], bob.user_hash.0);
        // The server wakes alice toward bob, and tells bob where alice is.
        natcb::on_forward(
            &alice,
            msg::NatForward {
                ip: lo,
                udp_port: bob.udp_port,
                requester: 0,
                crypt: Some((1, bob.user_hash)),
            },
            false,
        );
        let mut f = lo.octets().to_vec();
        f.extend_from_slice(&alice.udp_port.to_le_bytes());
        f.extend_from_slice(&5u32.to_le_bytes());
        f.push(1);
        f.extend_from_slice(&alice.user_hash.0);
        let answer = openmule_proto::packet::Packet::new(
            openmule_proto::opcodes::proto::EDONKEY,
            server_udp::NAT_CALLBACKREQUESTED_UDP,
            f,
        );
        let bytes = crypt::encrypt_server_udp(&answer.encode_udp(), key, 5, false);
        server.send_to(&bytes, (lo, bob.udp_port)).await.unwrap();
        natt_done(root, alice, bob, data).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_buddy_refresh_moves_the_hinted_endpoint() {
        let (root, alice, bob, _) = natt_pair("refresh").await;
        let ip = Ipv4Addr::new(1, 2, 3, 4);
        let (node, moved) = (SocketAddrV4::new(ip, 4672), SocketAddrV4::new(ip, 4700));
        let node_hash = Md4Hash::digest(b"node");
        let requester = SocketAddrV4::new(Ipv4Addr::new(5, 6, 7, 8), 4672);
        let (tx, _rx) = mpsc::unbounded_channel();
        {
            let mut st = alice.state();
            st.sessions.insert(
                77,
                SessionInfo {
                    addr: SocketAddrV4::new(ip, 4662).into(),
                    user_hash: Some(node_hash),
                    nick: String::new(),
                    software: String::new(),
                    tx,
                    outgoing: false,
                },
            );
            st.buddy_serving = Some(77);
            st.buddy_node = Some((node, 0));
            // Another node, or the node's hash from another IP, is no refresh.
            let other = Md4Hash::digest(b"other");
            assert!(kad::refresh_buddy_node(&mut st, moved, other, 0).is_none());
            let away = SocketAddrV4::new(Ipv4Addr::new(9, 9, 9, 9), 4672);
            assert!(kad::refresh_buddy_node(&mut st, away, node_hash, 0).is_none());
            // The same port again hints nothing.
            st.buddy_hint = Some((Instant::now(), requester, vec![0; 56], None));
            assert_eq!(
                kad::refresh_buddy_node(&mut st, node, node_hash, 0),
                Some(None)
            );
            // A move within 3 s of a hint sends that hint again, with the new port.
            let (to, h, _) = kad::refresh_buddy_node(&mut st, moved, node_hash, 0xC3)
                .unwrap()
                .unwrap();
            assert_eq!((to, &h[49..55]), (requester, &[1, 2, 3, 4, 0x5C, 0x12][..]));
            assert_eq!(st.buddy_node, Some((moved, 0xC3)));
            assert_eq!(
                kad::refresh_buddy_node(&mut st, node, node_hash, 0),
                Some(None)
            );
        }
        alice.shutdown().await;
        bob.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_crypt_ping_recovers_the_server_key_for_our_ip() {
        use openmule_proto::crypt;
        use openmule_proto::opcodes::{server_udp, st as tag};
        let _serial = natt::SERIAL.lock().await;
        let (root, alice, bob, _) = natt_pair("srvkey").await;
        let lo = Ipv4Addr::LOCALHOST;
        let server = tokio::net::UdpSocket::bind((lo, 0)).await.unwrap();
        let crypt_port = server.local_addr().unwrap().port();
        let tcp = SocketAddrV4::new(lo, crypt_port - 12);
        bob.add_server(lo, tcp.port(), None);
        {
            let mut st = bob.state();
            st.kad_ip = Some(Ipv4Addr::new(1, 2, 3, 4));
            st.natcb.key_check = None; // look now, not at the next 30 s check
            let s = st.servers.iter_mut().find(|s| s.addr() == tcp).unwrap();
            // Its regular ping is hours away; the NAT callback brings it forward.
            s.last_ping = Instant::now().checked_sub(Duration::from_secs(21 * 60));
            s.entry
                .set_number(tag::UDPFLAGS, msg::udpflag::UDPOBFUSCATION);
            st.server = Some(ConnectedServer {
                address: tcp.to_string(),
                name: String::new(),
                client_id: 9,
                high_id: false,
                flags: msg::srvflag::NAT_CALLBACK,
                users: 0,
                files: 0,
                nat_callback: true,
                wake: false,
            });
        }
        let mut buf = [0u8; 512];
        let (challenge, from) = loop {
            let (len, from) =
                tokio::time::timeout(Duration::from_secs(20), server.recv_from(&mut buf))
                    .await
                    .expect("an obfuscated status ping")
                    .unwrap();
            if (4..=19).contains(&len) {
                break (u32::from_le_bytes(buf[..4].try_into().unwrap()), from);
            }
        };
        let mut w = Vec::new();
        for v in [
            challenge,
            10,
            20,
            100,
            0,
            0,
            msg::udpflag::UDPOBFUSCATION,
            0,
        ] {
            w.extend_from_slice(&v.to_le_bytes());
        }
        w.extend_from_slice(&crypt_port.to_le_bytes());
        w.extend_from_slice(&0u16.to_le_bytes());
        w.extend_from_slice(&0xABCDu32.to_le_bytes());
        let answer = openmule_proto::packet::Packet::new(
            openmule_proto::opcodes::proto::EDONKEY,
            server_udp::GLOBSERVSTATRES,
            w,
        );
        let bytes = crypt::encrypt_server_udp(&answer.encode_udp(), challenge, 3, false);
        server.send_to(&bytes, from).await.unwrap();
        for _ in 0..50 {
            if natcb::way(&bob.state(), tcp).is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let w = natcb::way(&bob.state(), tcp).expect("the key from the answer");
        assert_eq!((w.key, w.to.port()), (0xABCD, crypt_port));
        // A new public IP makes the key stale until the server gives one for it.
        bob.state().kad_ip = Some(Ipv4Addr::new(5, 6, 7, 8));
        assert!(natcb::way(&bob.state(), tcp).is_none());
        alice.shutdown().await;
        bob.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Two engines on loopback, NAT-T on: alice shares a file, bob wants it from alice
    /// as a firewalled Kad source (stand-in ID 7, expected by user hash).
    async fn natt_pair(name: &str) -> (std::path::PathBuf, Engine, Engine, Vec<u8>) {
        // Shown only when a test fails.
        let _ = tracing_subscriber::fmt()
            .with_env_filter("openmule_core=debug")
            .with_test_writer()
            .try_init();
        let root = std::env::temp_dir().join(format!("openmule-{name}-{}", util::random_u32()));
        let config = |who: &str| {
            let d = root.join(who);
            Config {
                tcp_port: 0,
                udp_port: 0,
                data_dir: d.join("config"),
                temp_dir: d.join("temp"),
                incoming_dir: d.join("incoming"),
                shared_dirs: vec![d.join("shared")],
                auto_connect: false,
                nodes_dat_url: "http://127.0.0.1:1/nodes.dat".into(),
                upnp: false,
                countries: false,
                ..Config::default()
            }
        };
        let (ca, cb) = (config("alice"), config("bob"));
        std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
        let data: Vec<u8> = (0..1_000_000u32).map(|i| (i * 13 + i / 5) as u8).collect();
        std::fs::write(ca.shared_dirs[0].join("natt.bin"), &data).unwrap();
        let alice = Engine::start(ca).await.unwrap();
        let bob = Engine::start(cb).await.unwrap();
        for _ in 0..600 {
            if alice.library().len() == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let f = alice.library()[0].file.clone();
        bob.add_download(f.hash, &f.name, f.size).unwrap();
        assert!(bob.add_source(
            &f.hash,
            &msg::SourceAddr {
                client_id: 7,
                port: alice.tcp_port,
                user_hash: Some(alice.user_hash),
                crypt: 0b011,
                ipv6: None,
                server: None,
            },
            None
        ));
        bob.state()
            .kad_callbacks
            .insert(alice.user_hash, (f.hash, 7, Instant::now()));
        (root, alice, bob, data)
    }

    async fn natt_done(root: std::path::PathBuf, alice: Engine, bob: Engine, data: Vec<u8>) {
        for _ in 0..300 {
            if bob
                .downloads()
                .first()
                .is_some_and(|d| d.status == Status::Complete)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let got = std::fs::read(bob.cfg().incoming_dir.join("natt.bin")).unwrap();
        assert!(got == data);
        alice.shutdown().await;
        bob.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Bob asks a stand-in buddy for alice; returns the buddy's socket and bob's request.
    async fn ask_buddy(
        bob: &Engine,
        alice: &Engine,
        target_port: u16,
    ) -> (
        tokio::net::UdpSocket,
        SocketAddrV4,
        openmule_proto::packet::Packet,
    ) {
        let lo = Ipv4Addr::LOCALHOST;
        let buddy = tokio::net::UdpSocket::bind((lo, 0)).await.unwrap();
        let SocketAddr::V4(buddy_addr) = buddy.local_addr().unwrap() else {
            panic!()
        };
        let file = bob.downloads()[0].hash;
        natt::kad_rendezvous(
            bob,
            (buddy_addr, [9u8; 16]),
            SocketAddrV4::new(lo, target_port),
            &[],
            alice.user_hash,
            file,
            true,
        );
        // Other tests' port sweeps may reach this socket too: skip what is not the request.
        let mut buf = [0u8; 512];
        let (p, from) = loop {
            let (len, from) = buddy.recv_from(&mut buf).await.unwrap();
            match openmule_proto::packet::Packet::decode_udp(&buf[..len]) {
                Ok(p) if p.opcode == openmule_proto::opcodes::emule_udp::REASKCALLBACKUDP => {
                    break (p, from);
                }
                _ => {}
            }
        };
        assert_eq!(
            p.opcode,
            openmule_proto::opcodes::emule_udp::REASKCALLBACKUDP
        );
        assert_eq!(p.payload[..16], [9u8; 16]);
        assert_ne!(p.payload[49] & natt::HINT_BIT, 0);
        let SocketAddr::V4(from) = from else { panic!() };
        (buddy, from, p)
    }

    #[tokio::test]
    async fn downloads_after_a_kad_buddy_rendezvous() {
        let _serial = natt::SERIAL.lock().await;
        let (root, alice, bob, data) = natt_pair("kadrv").await;
        let (_buddy, from, p) = ask_buddy(&bob, &alice, alice.udp_port).await;
        // The buddy relays bob's request to alice over TCP; she punches, bob dials.
        let mut fwd = from.ip().octets().to_vec();
        fwd.extend_from_slice(&from.port().to_le_bytes());
        fwd.extend_from_slice(&p.payload[16..]);
        assert!(natt::on_forwarded(&alice, &fwd));
        natt_done(root, alice, bob, data).await;
    }

    #[tokio::test]
    async fn dials_where_the_buddy_hints() {
        let _serial = natt::SERIAL.lock().await;
        let (root, alice, bob, data) = natt_pair("hint").await;
        // The Kad record names a dead port; the buddy's hint names alice's real one.
        let (buddy, from, p) = ask_buddy(&bob, &alice, 1).await;
        alice
            .natt
            .get()
            .unwrap()
            .expect(Ipv4Addr::LOCALHOST, bob.user_hash);
        let mut h = vec![1];
        h.extend_from_slice(&alice.user_hash.0);
        h.extend_from_slice(&[9u8; 16]);
        h.extend_from_slice(&p.payload[50..66]);
        h.extend_from_slice(&Ipv4Addr::LOCALHOST.octets());
        h.extend_from_slice(&alice.udp_port.to_le_bytes());
        h.push(0b011 | natt::TRANSPORTS);
        let hint = openmule_proto::packet::Packet::new(
            openmule_proto::opcodes::proto::EMULE,
            openmule_proto::opcodes::emule_udp::NATT_ENDPOINT_HINT,
            h,
        );
        buddy.send_to(&hint.encode_udp(), from).await.unwrap();
        natt_done(root, alice, bob, data).await;
    }

    #[tokio::test]
    async fn downloads_after_a_direct_natt_callback() {
        let _serial = natt::SERIAL.lock().await;
        let (root, alice, bob, data) = natt_pair("direct").await;
        // Alice is a firewalled type 6 source; bob asks her straight at her Kad port.
        alice.state().kad.firewalled = true;
        let lo = Ipv4Addr::LOCALHOST;
        natt::direct_rendezvous(
            &bob,
            SocketAddrV4::new(lo, alice.udp_port),
            &[],
            alice.user_hash,
            true,
        );
        natt_done(root, alice, bob, data).await;
    }

    #[tokio::test]
    async fn buddy_relays_a_rendezvous_with_a_hint() {
        let _serial = natt::SERIAL.lock().await;
        let (root, alice, bob, _) = natt_pair("relay").await;
        bob.shutdown().await;
        let lo = Ipv4Addr::LOCALHOST;
        let node = SocketAddrV4::new(lo, 4999);
        let node_hash = Md4Hash::digest(b"node");
        let req = tokio::net::UdpSocket::bind((lo, 0)).await.unwrap();
        let SocketAddr::V4(from) = req.local_addr().unwrap() else {
            panic!()
        };
        let p = natt::rendezvous_request(&bob, &[9u8; 16], &Md4Hash::digest(b"file"));
        // Nobody served yet: a failure frame naming the buddy ID.
        reask::relay_callback(&alice, from, &p.payload);
        let mut buf = [0u8; 256];
        // Other tests' port sweeps may reach this socket too: skip their punches.
        let f = loop {
            let (len, _) = req.recv_from(&mut buf).await.unwrap();
            if let Some(f) = natt::frame(&buf[..len], &bob.user_hash, lo.into()) {
                break f;
            }
        };
        assert_eq!(f, natt::failure_frame(&[9u8; 16], natt::FAIL_NO_NODE));
        let (tx, mut rx) = mpsc::unbounded_channel();
        {
            let mut st = alice.state();
            st.sessions.insert(
                77,
                SessionInfo {
                    addr: node.into(),
                    user_hash: Some(node_hash),
                    nick: String::new(),
                    software: String::new(),
                    tx,
                    outgoing: false,
                },
            );
            st.buddy_serving = Some(77);
            st.buddy_node = Some((node, 0b011 | natt::TRANSPORTS));
            st.buddy_relays.clear();
        }
        reask::relay_callback(&alice, from, &p.payload);
        let Some(peer::Cmd::Send(fwd)) = rx.recv().await else {
            panic!()
        };
        assert_eq!(fwd.opcode, openmule_proto::opcodes::emule::REASKCALLBACKTCP);
        assert_eq!(fwd.payload[..4], from.ip().octets());
        assert_eq!(fwd.payload[6..], p.payload[16..]);
        // The hint names the node's endpoint, then a punch follows.
        let hint = loop {
            let (len, _) = req.recv_from(&mut buf).await.unwrap();
            let plain =
                openmule_proto::crypt::decrypt_ed2k_udp(&buf[..len], &bob.user_hash, lo.into())
                    .unwrap_or_else(|| buf[..len].to_vec());
            match openmule_proto::packet::Packet::decode_udp(&plain) {
                Ok(p) if p.opcode == openmule_proto::opcodes::emule_udp::NATT_ENDPOINT_HINT => {
                    break p;
                }
                _ => {}
            }
        };
        assert_eq!(hint.payload[1..17], node_hash.0);
        assert_eq!(hint.payload[49..55], [127, 0, 0, 1, 0x87, 0x13]);
        // A repeat within 2 s is dropped.
        reask::relay_callback(&alice, from, &p.payload);
        assert!(rx.try_recv().is_err());
        alice.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn shared_files_are_renamed_moved_and_deleted() {
        let root = std::env::temp_dir().join(format!("om-move-{}", util::random_u32()));
        let c = Config {
            data_dir: root.clone(),
            temp_dir: root.join("inc/temp"),
            incoming_dir: root.join("inc"),
            tcp_port: 0,
            udp_port: 0,
            kad: false,
            upnp: false,
            auto_connect: false,
            check_updates: false,
            countries: false,
            ..Config::default()
        };
        for d in ["inc/sub", "inc/.hid", "out"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("inc/a.txt"), b"hello").unwrap();
        std::fs::write(root.join("inc/b.txt"), b"other").unwrap();
        let e = Engine::start(c).await.unwrap();
        for _ in 0..100 {
            if e.library().len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let find = |n: &str| e.library().into_iter().find(|f| f.file.name == n);
        let h = find("a.txt").unwrap().file.hash;
        let err = |name, folder: Option<&str>| {
            let folder = folder.map(|f| root.join(f));
            e.move_shared(&h, name, folder.as_deref()).unwrap_err()
        };
        assert!(err(Some("b.txt"), None).contains("already"));
        for outside in ["out", "inc/../out", "inc/temp", "inc/.hid"] {
            assert!(err(None, Some(outside)).contains("shared"), "{outside}");
        }
        e.move_shared(&h, Some("../c/d.txt"), Some(&root.join("inc/sub")))
            .unwrap();
        let moved = find("_c_d.txt").unwrap();
        assert!(std::path::Path::new(&moved.path).ends_with("inc/sub/_c_d.txt"));
        assert_eq!(std::fs::read(&moved.path).unwrap(), b"hello");
        assert!(!root.join("inc/a.txt").exists());
        // Known under its new name, so it is not hashed again.
        let mtime = moved.file.mtime;
        assert!(library::find(&mut e.state().known, "_c_d.txt", 5, mtime).is_some());
        e.delete_file(&h).unwrap();
        assert!(!std::path::Path::new(&moved.path).exists());
        assert!(e.media(&h).is_none() && root.join("inc/b.txt").exists());
        e.shutdown().await;
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn validator_asks_before_a_cancelled_file() {
        let root = std::env::temp_dir().join(format!("openmule-valid-{}", util::random_u32()));
        let c = Config {
            tcp_port: 0,
            udp_port: 0,
            data_dir: root.join("config"),
            temp_dir: root.join("temp"),
            incoming_dir: root.join("incoming"),
            auto_connect: false,
            kad: false,
            upnp: false,
            countries: false,
            ..Config::default()
        };
        let e = Engine::start(c).await.unwrap();
        let h = Md4Hash([7; 16]);
        e.add_download(h, "a.bin", 1000).unwrap();
        assert!(e.cancel(&h));
        assert_eq!(
            e.add_download(h, "a.bin", 1000),
            Err(CANCELLED_BEFORE.into())
        );
        e.add_download_as(h, "a.bin", 1000, true).unwrap();
        e.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_download_whose_move_failed_completes_when_resumed() {
        let root = std::env::temp_dir().join(format!("openmule-done-{}", util::random_u32()));
        let c = Config {
            tcp_port: 0,
            udp_port: 0,
            data_dir: root.join("config"),
            temp_dir: root.join("temp"),
            incoming_dir: root.join("incoming"),
            auto_connect: false,
            kad: false,
            upnp: false,
            countries: false,
            ..Config::default()
        };
        let e = Engine::start(c).await.unwrap();
        // Adding it twice at once keeps one download and one part file.
        let h = Md4Hash::digest(&[5; 1000]);
        let added: Vec<_> = std::thread::scope(|s| {
            let add = || e.add_download(h, "done.bin", 1000).is_ok();
            let t: Vec<_> = (0..4).map(|_| s.spawn(add)).collect();
            t.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert_eq!(added.iter().filter(|ok| **ok).count(), 1);
        assert_eq!(std::fs::read_dir(root.join("temp")).unwrap().count(), 2);
        {
            let mut st = e.state();
            let d = st.downloads.get_mut(&h).unwrap();
            std::fs::write(&d.data_path, [5; 1000]).unwrap();
            assert_eq!(d.fill(0, 1000), [0]);
        }
        let status = || e.state().downloads[&h].status;
        // The folder can't be used: a file has its name.
        let _ = std::fs::remove_dir_all(root.join("incoming"));
        std::fs::write(root.join("incoming"), b"").unwrap();
        e.complete(&h);
        assert_eq!(status(), Status::Error);
        std::fs::remove_file(root.join("incoming")).unwrap();
        assert!(e.resume(&h));
        e.complete(&h); // a second session finishing it at the same time
        for _ in 0..100 {
            if status() == Status::Complete {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(status(), Status::Complete);
        let files = std::fs::read_dir(root.join("incoming")).unwrap();
        assert_eq!(files.count(), 1);
        assert_eq!(std::fs::read_dir(root.join("temp")).unwrap().count(), 0);
        e.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn transfer_lists_are_pushed_when_they_change() {
        let root = std::env::temp_dir().join(format!("openmule-push-{}", util::random_u32()));
        let c = Config {
            tcp_port: 0,
            udp_port: 0,
            data_dir: root.join("config"),
            temp_dir: root.join("temp"),
            incoming_dir: root.join("incoming"),
            auto_connect: false,
            kad: false,
            upnp: false,
            countries: false,
            ..Config::default()
        };
        let e = Engine::start(c).await.unwrap();
        let mut events = e.subscribe();
        let h = Md4Hash([9; 16]);
        e.add_download(h, "pushed.bin", 1000).unwrap();
        e.pause(&h);
        let mut lists = 0;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(7);
        while let Ok(Ok(ev)) = tokio::time::timeout_at(deadline, events.recv()).await {
            if let Event::Transfers { downloads, .. } = ev {
                assert!(downloads.iter().any(|d| d.name == "pushed.bin"));
                lists += 1;
            }
        }
        // Once, not every 2 s: nothing changed after that.
        assert_eq!(lists, 1);
        e.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn saved_searches_announce_only_new_results() {
        let root = std::env::temp_dir().join(format!("openmule-saved-{}", util::random_u32()));
        let saved = config::SavedSearch {
            text: "abc".into(),
            file_type: None,
            min_size: None,
            max_size: None,
            extension: None,
            network: Network::All,
            every_hours: 1,
        };
        let c = Config {
            tcp_port: 0,
            udp_port: 0,
            data_dir: root.join("config"),
            temp_dir: root.join("temp"),
            incoming_dir: root.join("incoming"),
            auto_connect: false,
            kad: false,
            upnp: false,
            countries: false,
            saved_searches: vec![saved.clone()],
            ..Config::default()
        };
        let e = Engine::start(c).await.unwrap();
        let hit = |n: u8| SearchResult {
            hash: Md4Hash([n; 16]),
            ..result(1000, "Doc")
        };
        // Pretends a run of the saved search finished with `results`.
        let finish = |id: u32, results: Vec<SearchResult>| {
            let mut st = e.state();
            st.searches.insert(
                id,
                Search {
                    query: saved.query(),
                    network: Network::All,
                    results,
                    running: false,
                    pending: 0,
                    more: false,
                    started: Instant::now(),
                    new: Default::default(),
                    hidden: false,
                    owner: None,
                },
            );
            st.watch_runs.entry(saved.key()).or_default().running = Some(id);
            drop(st);
            e.run_saved_searches();
        };
        let mut events = e.subscribe();
        finish(100, vec![hit(1)]);
        let v = e.saved_searches();
        assert_eq!(
            (v[0].new, v[0].search_id),
            (0, Some(100)),
            "the first run is the baseline"
        );
        finish(101, vec![hit(1), hit(2)]);
        let v = e.saved_searches();
        assert_eq!((v[0].new, v[0].search_id), (1, Some(101)));
        assert!(
            e.search(100).is_none(),
            "the previous run's search is closed"
        );
        let r = e.search(101).unwrap().results;
        assert_eq!(
            r.iter()
                .filter(|r| r.new)
                .map(|r| r.hash)
                .collect::<Vec<_>>(),
            [Md4Hash([2; 16])]
        );
        let mut announced = false;
        while let Ok(ev) = events.try_recv() {
            announced |= matches!(
                ev,
                Event::SavedSearch {
                    id: 101,
                    new: 1,
                    ..
                }
            );
        }
        assert!(announced);
        // What was seen survives a restart.
        assert!(
            std::fs::read_to_string(root.join("config/saved_searches.json"))
                .unwrap()
                .contains(&Md4Hash([2; 16]).to_string())
        );
        e.remove_saved_search(0).unwrap();
        assert!(e.saved_searches().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
