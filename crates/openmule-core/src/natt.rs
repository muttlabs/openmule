//! NAT traversal between two firewalled (LowID) clients. A server that coordinates hole
//! punches (`OP_LOWID_HOLEPUNCH_*`) tells both sides the other's UDP endpoint; both punch
//! their NATs, and the requester dials the other over QUIC carried in the client UDP
//! socket. Wire format: the NAT-T protocol as eMuleAI, emule-qt and aMule speak it.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use openmule_proto::msg::HolePunch;
use openmule_proto::opcodes::proto;
use openmule_proto::packet::Packet;
use openmule_proto::{Md4Hash, crypt};
use quinn::udp::{RecvMeta, Transmit};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_rustls::rustls;

use crate::{Engine, util};

/// UDP protocol byte of NAT-T frames (`OP_UDPRESERVEDPROT2`); the next byte is the type.
pub const PROTO: u8 = 0xB2;
const QUIC: u8 = 0x01;
const CAPS: u8 = 0x02;
const CAPS_ACK: u8 = 0x03;
/// `OP_HOLEPUNCH` under `OP_EMULEPROT`: an empty datagram that opens our NAT.
const HOLEPUNCH: u8 = 0xA1;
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

#[derive(Default)]
struct Table {
    our_ip: Option<Ipv4Addr>,
    obfuscate: bool,
    /// IPs a rendezvous named, with the peer hash it vouched for.
    expected: HashMap<Ipv4Addr, (Md4Hash, Instant)>,
    /// Endpoints we obfuscate our datagrams to, with the peer's hash.
    keys: HashMap<SocketAddr, (Md4Hash, Instant)>,
    /// CAPS answered, by IP (one every 3 s).
    acked: HashMap<Ipv4Addr, Instant>,
    /// Hole-punch infos seen, by peer hash (repeats within 10 s are dropped).
    seen: HashMap<Md4Hash, Instant>,
    /// Infos we did not ask for in the last minute.
    unsolicited: VecDeque<Instant>,
}

impl Table {
    fn admitted(&self, ip: Ipv4Addr, within: Duration) -> Option<Md4Hash> {
        self.expected
            .get(&ip)
            .filter(|(_, t)| t.elapsed() < within)
            .map(|(h, _)| *h)
    }

    /// Wraps a frame for `to`: obfuscated with the peer's hash when we can.
    fn wrap(&self, frame: Vec<u8>, to: SocketAddr, peer: Option<&Md4Hash>) -> Vec<u8> {
        let peer = peer.or(self.keys.get(&to).map(|(h, _)| h));
        match (self.obfuscate, self.our_ip, peer) {
            (true, Some(ip), Some(h)) => {
                let [m, r1, r2] = util::random_bytes();
                crypt::encrypt_ed2k_udp(&frame, h, ip.into(), m, u16::from_le_bytes([r1, r2]))
            }
            _ => frame,
        }
    }
}

/// The QUIC endpoint that rides on the client UDP socket.
pub struct Natt {
    pub endpoint: quinn::Endpoint,
    client: quinn::ClientConfig,
    table: Arc<Mutex<Table>>,
    inbox: mpsc::Sender<(SocketAddr, Vec<u8>)>,
    sock: Arc<UdpSocket>,
    own: Md4Hash,
}

impl Natt {
    pub fn new(sock: Arc<UdpSocket>, own: Md4Hash, obfuscate: bool) -> io::Result<Self> {
        let table = Arc::new(Mutex::new(Table {
            obfuscate,
            ..Table::default()
        }));
        let (inbox, rx) = mpsc::channel(1024);
        let socket = Arc::new(Socket {
            sock: sock.clone(),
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
            own,
        })
    }

    fn table(&self) -> std::sync::MutexGuard<'_, Table> {
        self.table.lock().expect("natt table")
    }

    pub fn set_our_ip(&self, ip: Ipv4Addr) {
        self.table().our_ip = Some(ip);
    }

    /// A rendezvous named `ip` as the peer with `hash`: take its dial, and obfuscate to it.
    pub fn expect(&self, ip: Ipv4Addr, hash: Md4Hash) {
        let mut t = self.table();
        t.expected.retain(|_, (_, at)| at.elapsed() < ADMITTED);
        t.expected.insert(ip, (hash, Instant::now()));
    }

    /// Handles a NAT-T frame (`raw` starts with [`PROTO`], already de-obfuscated).
    pub fn receive(&self, from: SocketAddr, raw: &[u8]) {
        let SocketAddr::V4(v4) = from else { return };
        match raw.get(1) {
            Some(&QUIC) if raw.len() > 2 => {
                {
                    // The peer's NAT may show another port than the server saw.
                    let mut t = self.table();
                    if let Some(h) = t.admitted(*v4.ip(), ADMITTED) {
                        t.keys.retain(|_, (_, at)| at.elapsed() < ADMITTED);
                        t.keys.entry(from).or_insert((h, Instant::now()));
                    }
                }
                let _ = self.inbox.try_send((from, raw[2..].to_vec()));
            }
            Some(&CAPS) => self.answer_caps(v4, &raw[2..]),
            _ => {}
        }
    }

    /// Answers a capability request from a peer a rendezvous announced: we serve QUIC.
    fn answer_caps(&self, from: SocketAddrV4, p: &[u8]) {
        let Some(caps) = Caps::decode(p) else { return };
        if caps.peer != Md4Hash::default() && caps.peer != self.own {
            return;
        }
        let bytes = {
            let mut t = self.table();
            if t.admitted(*from.ip(), VOUCHED).is_none() {
                return;
            }
            t.acked
                .retain(|_, at| at.elapsed() < Duration::from_secs(3));
            if t.acked.len() >= 256 || t.acked.insert(*from.ip(), Instant::now()).is_some() {
                return;
            }
            let ack = Caps {
                options: 0x40,
                sender: self.own,
                peer: caps.sender,
                file: caps.file,
            };
            let mut frame = vec![PROTO, CAPS_ACK];
            frame.extend_from_slice(&ack.encode());
            t.wrap(frame, from.into(), Some(&caps.sender))
        };
        let _ = self.sock.try_send_to(&bytes, from.into());
    }

    /// Punches our NAT toward `to`: every 100 ms for half a second, so the peer's first
    /// punch finds the mapping open.
    // shortcut: no port sweep (±16 ports) for NATs that remap; add it if punches miss.
    pub fn punch(&self, to: SocketAddrV4, peer: Md4Hash, obfuscated: bool) {
        let plain = Packet::new(proto::EMULE, HOLEPUNCH, Vec::new()).encode_udp();
        let bytes = self
            .table()
            .wrap(plain, to.into(), obfuscated.then_some(&peer));
        let sock = self.sock.clone();
        tokio::spawn(async move {
            for _ in 0..5 {
                let _ = sock.send_to(&bytes, SocketAddr::V4(to)).await;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        });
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
    pub async fn connect(&self, to: SocketAddrV4, peer: Md4Hash) -> io::Result<Link> {
        self.table().keys.insert(to.into(), (peer, Instant::now()));
        let c = self
            .endpoint
            .connect_with(self.client.clone(), to.into(), "amule")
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
    let odd = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast();
    if odd || h.udp_port == 0 || e.state().blocked(ip) {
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

/// Meets the peer at `to`: expect it, punch, and dial it when we asked for the punch.
pub(crate) fn rendezvous(e: &Engine, to: SocketAddrV4, peer: Md4Hash, crypt: bool, asked: bool) {
    let Some(n) = e.natt.get() else { return };
    tracing::debug!(
        "NAT-T: punching {to} ({})",
        if asked { "we dial" } else { "it dials" }
    );
    n.expect(*to.ip(), peer);
    n.punch(to, peer, crypt);
    if asked {
        let e = e.clone();
        tokio::spawn(async move {
            // Let our punches open our NAT before the first Initial leaves.
            tokio::time::sleep(Duration::from_millis(300)).await;
            dial(e, to, peer).await;
        });
    }
}

async fn dial(e: Engine, to: SocketAddrV4, peer: Md4Hash) {
    let Some(n) = e.natt.get() else { return };
    match n.connect(to, peer).await {
        Ok(link) => run(e, link, true).await,
        Err(err) => tracing::debug!("NAT-T dial to {to}: {err}"),
    }
}

/// Takes QUIC connections from peers a rendezvous announced, after a Retry proves
/// their address.
pub async fn serve(e: Engine) {
    let Some(n) = e.natt.get() else { return };
    let mut shutdown = e.shutdown.subscribe();
    loop {
        let inc = tokio::select! {
            i = n.endpoint.accept() => match i {
                Some(i) => i,
                None => return,
            },
            _ = shutdown.changed() => {
                n.endpoint.close(0u32.into(), b"");
                return;
            }
        };
        let SocketAddr::V4(from) = inc.remote_address() else {
            inc.ignore();
            continue;
        };
        let (admitted, peer) = {
            let t = n.table();
            (
                t.admitted(*from.ip(), ADMITTED).is_some(),
                t.admitted(*from.ip(), VOUCHED),
            )
        };
        if !admitted
            || n.endpoint.open_connections() >= MAX_CONNECTIONS
            || e.state().blocked(*from.ip())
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

async fn run(e: Engine, link: Link, outgoing: bool) {
    let Link { conn, send, recv } = link;
    let addr = conn.remote_address();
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
        // Kad's socket is IPv4; so is NAT-T here.
        if !t.destination.is_ipv4() {
            return Ok(());
        }
        let mut frame = Vec::with_capacity(t.contents.len() + 2);
        frame.extend_from_slice(&[PROTO, QUIC]);
        frame.extend_from_slice(t.contents);
        let bytes = self
            .table
            .lock()
            .expect("natt table")
            .wrap(frame, t.destination, None);
        self.sock.try_send_to(&bytes, t.destination).map(drop)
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
                meta[0] = RecvMeta {
                    addr: from,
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
        self.sock.local_addr()
    }

    fn may_fragment(&self) -> bool {
        false
    }
}

/// Unwraps what the UDP loop read: a NAT-T frame, plain or obfuscated to us.
pub fn frame(data: &[u8], own: &Md4Hash, from: IpAddr) -> Option<Vec<u8>> {
    if data.first() == Some(&PROTO) {
        return Some(data.to_vec());
    }
    crypt::decrypt_ed2k_udp(data, own, from).filter(|d| d.first() == Some(&PROTO))
}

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
        let a = Arc::new(Natt::new(sa.clone(), ha, true).unwrap());
        let b = Arc::new(Natt::new(sb.clone(), hb, true).unwrap());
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
        let mut link = a.connect(to, hb).await.unwrap();
        link.send.write_all(b"hello").await.unwrap();
        let mut echo = [0u8; 5];
        link.recv.read_exact(&mut echo).await.unwrap();
        assert_eq!(&echo, b"hello");
        link.conn.close(0u32.into(), b"");
        assert_eq!(&server.await.unwrap(), b"hello");
        assert_eq!(b.table().acked.len(), 1);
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
