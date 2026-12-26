//! The eD2K server connection: login, file offers, searches, sources, callbacks.

use std::net::SocketAddrV4;
use std::time::{Duration, Instant};

use openmule_proto::Md4Hash;
use openmule_proto::msg::{self, Offer, SearchQuery, ServerMsg, srvflag};
use openmule_proto::opcodes::{proto, server as op, st};
use openmule_proto::packet::Packet;
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::conn::{self, ConnReader, ConnWriter};
use crate::{ConnectedServer, Engine, Event, SearchResult};

#[derive(Debug)]
pub enum Cmd {
    Connect(Option<SocketAddrV4>),
    Disconnect,
    Search(u32, SearchQuery),
    More(u32),
    GetSources(Vec<(Md4Hash, u64)>),
    Callback(u32),
    /// `OP_IPV6_CALLBACK_REQUEST` for a LowID source.
    Ipv6Callback(u32),
    /// `OP_LOWID_HOLEPUNCH_REQUEST` for a LowID source (NAT-T).
    HolePunch(u32),
    Offer,
    /// Our IPv6 address or its advertising state changed.
    Ipv6Changed,
}

/// Rapid changes to the shared files go out in one offer per this long.
const OFFER_EVERY: Duration = Duration::from_secs(5);

enum Exit {
    /// Connection lost; reconnect if auto-connect is on.
    Lost,
    /// User asked to disconnect (or to switch to another server).
    User(Option<SocketAddrV4>),
    Shutdown,
}

pub async fn run(e: Engine, mut rx: mpsc::UnboundedReceiver<Cmd>) {
    let mut target: Option<Option<SocketAddrV4>> = None;
    let mut shutdown = e.shutdown.subscribe();
    // The search the server has yet to answer.
    let mut awaiting: Option<u32> = None;
    loop {
        // Idle: wait for a connect request (or the reconnect timer).
        let Some(want) = target.take() else {
            tokio::select! {
                c = rx.recv() => match c {
                    Some(Cmd::Connect(a)) => target = Some(a),
                    Some(Cmd::Search(id, _)) | Some(Cmd::More(id)) => e.add_results(id, [], true),
                    Some(_) => {}
                    None => return,
                },
                _ = shutdown.changed() => return,
            }
            continue;
        };
        let candidates = candidates(&e, want);
        if candidates.is_empty() {
            e.log("warn", "No servers to connect to".into());
            continue;
        }
        e.state().server_connecting = true;
        let mut exit = Exit::Lost;
        let mut connected = false;
        for addr in candidates {
            match login(&e, addr).await {
                Ok((rd, wr, id, flags, extended)) => {
                    connected = true;
                    exit = session(
                        &e,
                        &mut rx,
                        rd,
                        wr,
                        addr,
                        id,
                        flags,
                        extended,
                        &mut awaiting,
                    )
                    .await;
                    {
                        let mut st = e.state();
                        st.ipv6.server_probes = false;
                        st.ipv6.server_callback = false;
                        st.ipv6.callback_refused.clear();
                    }
                    break;
                }
                Err(err) => {
                    e.log("info", format!("Server {addr}: {err}"));
                    if let Some(s) = e.state().servers.iter_mut().find(|s| s.addr() == addr) {
                        s.failures += 1;
                    }
                }
            }
            if e.is_shutting_down() {
                return;
            }
        }
        {
            let mut st = e.state();
            st.server_connecting = false;
            st.server = None;
        }
        // Kad and the other servers go on with theirs.
        if let Some(id) = awaiting.take() {
            e.add_results(id, [], true);
        }
        if connected {
            e.emit(Event::Server {
                connected: false,
                name: String::new(),
                high_id: false,
            });
        }
        match exit {
            Exit::Shutdown => return,
            Exit::User(next) => target = next.map(Some),
            Exit::Lost if e.cfg().auto_connect && !e.is_shutting_down() => {
                let retry =
                    tokio::time::sleep(Duration::from_secs(if connected { 10 } else { 60 }));
                tokio::pin!(retry);
                loop {
                    tokio::select! {
                        _ = &mut retry => {
                            target = Some(None);
                            break;
                        }
                        c = rx.recv() => match c {
                            Some(Cmd::Connect(a)) => {
                                target = Some(a);
                                break;
                            }
                            Some(Cmd::Disconnect) => break,
                            Some(Cmd::Search(id, _)) | Some(Cmd::More(id)) => e.add_results(id, [], true),
                            Some(_) => {}
                            None => return,
                        },
                        _ = shutdown.changed() => return,
                    }
                }
            }
            Exit::Lost => {}
        }
    }
}

/// `want`, or known servers best first (fewest failures, most users).
fn candidates(e: &Engine, want: Option<SocketAddrV4>) -> Vec<SocketAddrV4> {
    if let Some(a) = want {
        return vec![a];
    }
    let mut v: Vec<_> = e
        .state()
        .servers
        .iter()
        .map(|s| (s.failures, std::cmp::Reverse(s.users), s.addr()))
        .collect();
    v.sort();
    v.into_iter()
        .map(|x| x.2)
        .filter(|a| !a.ip().is_unspecified())
        .take(25)
        .collect()
}

async fn login(
    e: &Engine,
    addr: SocketAddrV4,
) -> std::io::Result<(ConnReader, ConnWriter, u32, u32, bool)> {
    // Servers that announced an obfuscation port (status ping) get the
    // DH handshake first; any failure falls back to the plain port.
    let obf_port = e
        .state()
        .servers
        .iter()
        .find(|s| s.addr() == addr)
        .map_or(0, |s| s.entry.number(st::TCPPORTOBFUSCATION) as u16);
    let obfuscated = if e.cfg().obfuscation && obf_port != 0 {
        let to = SocketAddrV4::new(*addr.ip(), obf_port);
        let r = timeout(Duration::from_secs(10), async {
            let s = e.dial(to.into()).await?;
            conn::keep_alive(&s)?;
            conn::connect_server(s).await
        })
        .await;
        match r {
            Ok(Ok(c)) => {
                tracing::debug!("server {to}: obfuscated connection");
                Some(c)
            }
            Ok(Err(err)) => {
                tracing::debug!("server {to}: obfuscated connect failed: {err}");
                None
            }
            Err(_) => None,
        }
    } else {
        None
    };
    let (mut rd, mut wr) = match obfuscated {
        Some(c) => c,
        None => {
            let s = timeout(Duration::from_secs(10), e.dial(addr.into()))
                .await
                .map_err(|_| {
                    std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timeout")
                })??;
            conn::keep_alive(&s)?;
            conn::connect(s, None).await?
        }
    };
    wr.send(&msg::login_request(&e.hello_info((*addr.ip()).into())))
        .await?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let p = timeout(left, rd.recv())
            .await
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "no login answer"))??;
        match ServerMsg::decode(&p) {
            Ok(ServerMsg::IdChange {
                id,
                flags,
                extended,
            }) => return Ok((rd, wr, id, flags, extended)),
            Ok(ServerMsg::Reject) => return Err(std::io::Error::other("login rejected")),
            Ok(m) => handle_misc(e, addr, m),
            Err(_) => {}
        }
    }
}

fn handle_misc(e: &Engine, addr: SocketAddrV4, m: ServerMsg) {
    match m {
        ServerMsg::Message(text) => {
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                e.log("info", format!("Server message: {}", line.trim()));
            }
        }
        ServerMsg::Status { users, files } => {
            let mut st = e.state();
            if let Some(c) = st.server.as_mut() {
                c.users = users;
                c.files = files;
            }
            if let Some(s) = st.servers.iter_mut().find(|s| s.addr() == addr) {
                s.users = users;
                s.files = files;
                s.failures = 0;
            }
        }
        ServerMsg::Ident {
            name,
            description,
            ipv6_status,
            ipv6_callback,
            udp_flags,
            ..
        } => {
            let mut st = e.state();
            if let Some(f) = udp_flags {
                if let Some(s) = st.servers.iter_mut().find(|s| s.addr() == addr) {
                    s.entry.set_number(st::UDPFLAGS, f);
                }
                // The status answer may not have come yet: the wake reads this word too.
                let here = addr.to_string();
                if let Some(c) = st.server.as_mut().filter(|c| c.address == here) {
                    c.wake = crate::natcb::session_flags(c.flags, c.nat_callback, f).1;
                }
            }
            st.ipv6.server_callback = ipv6_callback;
            if let Some(bits) = ipv6_status {
                let v = crate::ipv6::Verdict::from_status(bits);
                if v != st.ipv6.verdict {
                    tracing::info!("server's verdict on our IPv6: {v:?}");
                    st.ipv6.verdict = v;
                }
            }
            if let Some(n) = &name
                && let Some(c) = st.server.as_mut()
            {
                c.name = n.clone();
            }
            if let Some(s) = st.servers.iter_mut().find(|s| s.addr() == addr) {
                use openmule_proto::opcodes::st as tag;
                use openmule_proto::tag::{Tag, TagValue};
                for (id, v) in [(tag::SERVERNAME, name), (tag::DESCRIPTION, description)] {
                    if let Some(v) = v {
                        s.entry.tags.retain(|t| t.id_of() != Some(id));
                        s.entry.tags.push(Tag::id(id, TagValue::Str(v)));
                    }
                }
            }
        }
        ServerMsg::ServerList(list) => {
            let n = list
                .into_iter()
                .filter(|(ip, port)| e.add_server(*ip, *port, None))
                .count();
            if n > 0 {
                e.log("info", format!("Learned {n} new servers"));
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
async fn session(
    e: &Engine,
    rx: &mut mpsc::UnboundedReceiver<Cmd>,
    mut rd: ConnReader,
    mut wr: ConnWriter,
    addr: SocketAddrV4,
    id: u32,
    flags: u32,
    extended: bool,
    awaiting: &mut Option<u32>,
) -> Exit {
    let high = !msg::is_low_id(id);
    let name = {
        let mut st = e.state();
        st.server_connecting = false;
        st.natcb.reset();
        let info = st.servers.iter_mut().find(|s| s.addr() == addr);
        let udp_flags = info
            .as_ref()
            .map_or(0, |s| s.entry.number(st::UDPFLAGS) as u32);
        let (nat_callback, wake) = crate::natcb::session_flags(flags, extended, udp_flags);
        let name = info
            .as_ref()
            .and_then(|s| s.entry.name())
            .unwrap_or("")
            .to_owned();
        if let Some(s) = info {
            s.failures = 0;
        }
        st.server = Some(ConnectedServer {
            address: addr.to_string(),
            name: name.clone(),
            client_id: id,
            high_id: high,
            flags,
            users: 0,
            files: 0,
            nat_callback,
            wake,
        });
        // The NAT callback needs the server's UDP key for our IP: ask its status soon.
        if nat_callback && crate::natcb::way(&st, addr).is_none() {
            crate::natcb::recover(&mut st, addr, Instant::now());
        }
        // New server, new chance to find sources.
        for d in st.downloads.values_mut() {
            d.last_source_ask = None;
        }
        name
    };
    e.log(
        "info",
        format!(
            "Connected to {} ({addr}) with {} ({id})",
            if name.is_empty() { "server" } else { &name },
            if high { "High ID" } else { "Low ID" }
        ),
    );
    e.emit(Event::Server {
        connected: true,
        name,
        high_id: high,
    });
    let mut current_search: Option<u32> = None;
    let mut shutdown = e.shutdown.subscribe();
    let mut ok = wr
        .send(&Packet::new(proto::EDONKEY, op::GETSERVERLIST, Vec::new()))
        .await
        .is_ok()
        && wr.send(&offer(e, id, flags)).await.is_ok();
    let mut last_offer = Instant::now();
    let mut offer_due = false;
    // IPv6: a server that sets both flags takes OP_IPV6_UPDATE; one that also probes
    // tests the address before publishing it.
    let v6_updates =
        flags & (srvflag::IPV6 | srvflag::IPV6_UPDATE) == srvflag::IPV6 | srvflag::IPV6_UPDATE;
    let mode = e.cfg().ipv6_advertise;
    // Once the server has an IPv6 of ours, its source lists may carry IPv6 records, even
    // after we withdraw it (no reply tells us when it took note).
    let mut v6_sources = {
        let mut st = e.state();
        st.ipv6.server_probes = v6_updates && flags & srvflag::IPV6_PROBE != 0;
        st.ipv6.advertised(mode).is_some()
    };
    let mut v6_sent = None;
    let mut opted = false;
    // NAT-T: the server learns our UDP endpoint from a keepalive sent from the client UDP
    // socket to its TCP port + 4, while we are LowID.
    // On a wake server it goes server-way to the obfuscation UDP port once the key is known.
    // The wake may start with the SERVERIDENT's UDP flags, after the login.
    let natt = !high && e.natt.get().is_some();
    let punch = flags & srvflag::LOWID_HOLEPUNCH != 0;
    let keepalive_due = || punch || e.state().server.as_ref().is_some_and(|s| s.wake);
    let mut keepalive = tokio::time::interval(Duration::from_secs(60));
    if v6_updates && ok {
        ok = send_ipv6(e, &mut wr, mode, &mut v6_sent, &mut v6_sources)
            .await
            .is_ok();
    }
    while ok {
        tokio::select! {
            p = rd.recv() => {
                let Ok(p) = p else { return Exit::Lost };
                match ServerMsg::decode_with(&p, v6_sources) {
                    Ok(ServerMsg::SearchResults { results, more }) => {
                        if let Some(sid) = current_search {
                            e.add_results(sid, results.iter().filter_map(SearchResult::from_entry), awaiting.take().is_some());
                            if let Some(s) = e.state().searches.get_mut(&sid) {
                                s.more = more;
                            }
                        }
                    }
                    Ok(ServerMsg::FoundSources { hash, sources }) => {
                        let n = sources.iter().filter(|s| e.add_source(&hash, s, Some(addr))).count();
                        tracing::debug!("server: {} sources for {hash} ({n} new)", sources.len());
                    }
                    Ok(ServerMsg::CallbackRequested { ip, port }) => {
                        let blocked = e.state().blocked(ip);
                        if !blocked {
                            tokio::spawn(crate::peer::connect(e.clone(), SocketAddrV4::new(ip, port).into(), None, None));
                        }
                    }
                    Ok(ServerMsg::Ipv6CallbackRequested { ip, port }) => {
                        let to = std::net::SocketAddr::from((ip, port));
                        let ok = {
                            let st = e.state();
                            openmule_proto::msg::is_global_v6(&ip)
                                && st.ipv6.listener
                                && st.ipv6.local.is_some_and(|l| l != ip)
                                && !st.blocked_addr(&to)
                        };
                        if ok {
                            tracing::debug!("server asks us to dial {to}");
                            tokio::spawn(crate::peer::connect(e.clone(), to, None, None));
                        }
                    }
                    Ok(ServerMsg::CallbackFailed { low_id, reason }) => {
                        tracing::debug!("server callback failed ({low_id:?}, reason {reason})");
                        if let Some(low) = low_id {
                            e.callback_failed(low, reason, addr);
                        }
                    }
                    Ok(ServerMsg::HolePunchInfo(h)) => {
                        crate::natcb::woken(e, h.peer_id);
                        crate::natt::on_info(e, h);
                    }
                    Ok(ServerMsg::NatCallback(f)) => crate::natcb::on_forward(e, f, false),
                    Ok(ServerMsg::HolePunchFail { target, reason }) => {
                        tracing::debug!("server cannot punch to {target} (reason {reason})");
                        e.state().punches.remove(&target);
                    }
                    Ok(m @ ServerMsg::Ident { .. }) => {
                        handle_misc(e, addr, m);
                        ok = opt_in(e, &mut wr, mode, &mut opted).await.is_ok();
                    }
                    Ok(ServerMsg::IdChange { id: new, .. }) if new != id => return Exit::Lost,
                    Ok(ServerMsg::Unknown(op)) => tracing::debug!("server: unhandled opcode {op:#x}"),
                    Ok(m) => handle_misc(e, addr, m),
                    Err(err) => tracing::debug!("bad server packet {:#x}: {err}", p.opcode),
                }
            }
            _ = tokio::time::sleep_until((last_offer + OFFER_EVERY).into()), if offer_due => {
                offer_due = false;
                last_offer = Instant::now();
                ok = wr.send(&offer(e, id, flags)).await.is_ok();
            }
            _ = keepalive.tick(), if natt && keepalive_due() => crate::natcb::keepalive(e),
            c = rx.recv() => {
                let Some(c) = c else { return Exit::Shutdown };
                let large = flags & srvflag::LARGEFILES != 0;
                let obfu = flags & srvflag::TCPOBFUSCATION != 0 && e.cfg().obfuscation;
                let res = match c {
                    Cmd::Connect(None) => Ok(()),
                    Cmd::Connect(Some(a)) => return Exit::User(Some(a)),
                    Cmd::Disconnect => return Exit::User(None),
                    Cmd::Search(sid, q) => {
                        current_search = Some(sid);
                        if let Some(prev) = awaiting.replace(sid) {
                            e.add_results(prev, [], true);
                        }
                        wr.send(&msg::search_request(&q, large)).await
                    }
                    Cmd::More(sid) if current_search == Some(sid) && awaiting.is_none() => {
                        *awaiting = Some(sid);
                        if let Some(s) = e.state().searches.get_mut(&sid) {
                            s.running = true;
                            s.pending += 1;
                        }
                        wr.send(&Packet::new(proto::EDONKEY, op::QUERY_MORE_RESULT, Vec::new())).await
                    }
                    Cmd::More(_) => Ok(()),
                    Cmd::GetSources(files) => {
                        let mut r = Ok(());
                        for (h, size) in files {
                            if size > u64::from(u32::MAX) && !large {
                                continue;
                            }
                            r = r.and(wr.send(&msg::get_sources(&h, size, obfu)).await);
                        }
                        r
                    }
                    Cmd::Callback(low) => wr.send(&msg::callback_request(low)).await,
                    Cmd::Ipv6Callback(low) => wr.send(&msg::ipv6_callback_request(low)).await,
                    Cmd::HolePunch(low) => {
                        // One 0x9F with each 0x60: the server hands out a fresh endpoint.
                        crate::natcb::keepalive(e);
                        wr.send(&msg::holepunch_request(low, e.udp_port)).await
                    }
                    Cmd::Ipv6Changed if v6_updates => {
                        let r = send_ipv6(e, &mut wr, mode, &mut v6_sent, &mut v6_sources).await;
                        // Withdrawing the address withdraws the opt-in too.
                        if v6_sent == Some(None) {
                            opted = false;
                        }
                        match r {
                            Ok(()) => opt_in(e, &mut wr, mode, &mut opted).await,
                            r => r,
                        }
                    }
                    Cmd::Ipv6Changed => Ok(()),
                    Cmd::Offer => {
                        // Servers throttle offers; batch rapid changes (sent below).
                        offer_due = true;
                        Ok(())
                    }
                };
                ok = res.is_ok();
            }
            _ = shutdown.changed() => return Exit::Shutdown,
        }
    }
    Exit::Lost
}

/// `OP_IPV6_CALLBACK_OPTIN`, once, when the server offers IPv6 callbacks and knows our
/// IPv6: we then take them as a source.
async fn opt_in(
    e: &Engine,
    wr: &mut ConnWriter,
    mode: crate::ipv6::Advertise,
    opted: &mut bool,
) -> std::io::Result<()> {
    let want = {
        let st = e.state();
        st.ipv6.server_callback && st.ipv6.listener && st.ipv6.for_server(mode).is_some()
    };
    if *opted || !want {
        return Ok(());
    }
    *opted = true;
    let p = Packet::new(proto::EDONKEY, op::IPV6_CALLBACK_OPTIN, Vec::new());
    wr.send(&p).await
}

/// Sends the server the IPv6 it should know, when that changed.
async fn send_ipv6(
    e: &Engine,
    wr: &mut ConnWriter,
    mode: crate::ipv6::Advertise,
    sent: &mut Option<Option<std::net::Ipv6Addr>>,
    sources: &mut bool,
) -> std::io::Result<()> {
    let ip = e.state().ipv6.for_server(mode);
    if *sent == Some(ip) {
        return Ok(());
    }
    *sent = Some(ip);
    *sources |= ip.is_some();
    wr.send(&msg::ipv6_update(ip)).await
}

/// `OP_OFFERFILES` with every shared file (eMule also offers partial files).
fn offer(e: &Engine, id: u32, flags: u32) -> Packet {
    let st = e.state();
    let large = flags & srvflag::LARGEFILES != 0;
    let shared = st.shared.values().map(|f| Offer {
        hash: f.hash,
        name: &f.name,
        size: f.size,
        complete: true,
    });
    let partial = st
        .downloads
        .values()
        .filter(|d| {
            d.status != crate::download::Status::Complete && d.part_status().iter().any(|x| *x)
        })
        .map(|d| Offer {
            hash: d.hash,
            name: &d.name,
            size: d.size,
            complete: false,
        });
    let files: Vec<Offer<'_>> = shared
        .chain(partial)
        .filter(|o| large || o.size <= u64::from(u32::MAX))
        .take(1000)
        .collect();
    msg::offer_files(&files, id, e.public_tcp_port(), flags)
}
