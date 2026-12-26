//! A High ID behind a provider's shared address (CGNAT), where no router setting helps.
//!
//! Many of those NATs give a local port the same public port whoever it talks to, and let
//! anybody in through it while one connection is open. So with a Low ID we connect to a
//! public STUN server from our TCP port, learn the public port, tell it to the networks
//! instead of ours and keep that connection open. The networks' own tests then say if others
//! get through; if they don't, everything goes back to how it was.
//!
//! Only TCP needs this: Kad nodes tell us our public UDP port, and its traffic keeps it open.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::Ordering;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::watch;
use tokio::time::{Instant, sleep, timeout};

use crate::{Engine, State, util};

/// Public servers that answer STUN over TCP and keep the connection open.
const SERVERS: [&str; 4] = [
    "turn.cloudflare.com:3478",
    "stunserver2025.stunprotocol.org:3478",
    "stun.antisip.com:3478",
    "stun.voipia.net:3478",
];
const COOKIE: [u8; 4] = 0x2112_A442u32.to_be_bytes();
/// How often we look at the connection to the networks.
const TICK: Duration = Duration::from_secs(30);
/// Looks in a row with a Low ID before we act: the router and the first tests come first.
const PATIENCE: u32 = 3;
/// Shorter than any NAT forgets a connection.
const PING: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 20_000 });
/// The networks' tests take up to a minute and a half.
const TEST_TIME: Duration = Duration::from_secs(180);
/// After it was no use, unless our address changes or the user asks for a test.
const RETRY: Duration = Duration::from_secs(6 * 3600);

/// The TCP listener for peers. It shares its port with the connection to the STUN server,
/// which on Unix both sockets have to ask for.
pub(crate) async fn listener(at: SocketAddrV4) -> io::Result<TcpListener> {
    // Without sharing first: another program on the port must still be an error.
    let l = TcpListener::bind(at).await?;
    #[cfg(unix)]
    {
        let at = l.local_addr()?;
        drop(l);
        let s = TcpSocket::new_v4()?;
        s.set_reuseaddr(true)?;
        s.set_reuseport(true)?;
        s.bind(at)?;
        s.listen(1024)
    }
    #[cfg(not(unix))]
    Ok(l)
}

/// Whether others can connect to us, as far as the networks have tested.
fn tested(st: &State) -> Option<bool> {
    let server = st.server.as_ref().map(|s| s.high_id);
    let kad = st.kad.tcp_test.filter(|_| st.kad.connected);
    if server == Some(true) || kad == Some(true) {
        return Some(true);
    }
    server.or(kad)
}

fn allowed(e: &Engine) -> bool {
    // With a proxy the server would see us behind it, and our port is not there.
    let on = {
        let c = e.cfg();
        c.stun && c.proxy.trim().is_empty()
    };
    on && !e.state().vpn_down
}

/// Gets and keeps a public TCP port while we have a Low ID.
pub(crate) async fn run(e: Engine) {
    let mut shutdown = e.shutdown.subscribe();
    let mut low = 0;
    let mut said = String::new();
    loop {
        tokio::select! {
            _ = sleep(TICK) => {}
            _ = shutdown.changed() => return,
        }
        let needed = allowed(&e) && tested(&e.state()) == Some(false);
        low = if needed { low + 1 } else { 0 };
        if low < PATIENCE {
            continue;
        }
        low = 0;
        let Err(why) = hold(&e, &SERVERS, &mut shutdown).await else {
            continue;
        };
        if why != said {
            e.log("info", format!("STUN: no High ID this way: {why}"));
            said = why;
        }
        let ip = e.state().public_ip();
        let until = Instant::now() + RETRY;
        let moved = |now: Option<Ipv4Addr>| now.is_some() && now != ip;
        while Instant::now() < until && !moved(e.state().public_ip()) {
            tokio::select! {
                _ = sleep(TICK) => {}
                _ = e.stun_retry.notified() => break,
                _ = shutdown.changed() => return,
            }
        }
    }
}

/// Holds a public port until it stops working or is no longer wanted; an error when it never
/// worked.
async fn hold(
    e: &Engine,
    servers: &[&str],
    shutdown: &mut watch::Receiver<bool>,
) -> Result<(), String> {
    let mut answers = Vec::new();
    for (i, s) in servers.iter().enumerate() {
        match open(e, s).await {
            Ok((stream, public)) => answers.push((i, stream, public)),
            Err(err) => tracing::debug!("STUN server {s}: {err}"),
        }
        if answers.len() == 2 {
            break;
        }
    }
    let Some((_, _, other)) = answers.pop().filter(|_| !answers.is_empty()) else {
        return Err("the STUN servers do not answer".into());
    };
    let (mut at, mut stream, public) = answers.remove(0);
    if public != other {
        return Err("your provider's NAT uses another port for each connection".into());
    }
    if stream.local_addr().is_ok_and(|a| a == public.into()) {
        return Err("your address is not shared, so a firewall blocks the port".into());
    }
    e.log(
        "info",
        format!("STUN: our TCP port is {public} from outside; testing it"),
    );
    set_port(e, public.port());
    let mut worked = false;
    let mut bad = Some(Instant::now());
    loop {
        tokio::select! {
            _ = sleep(PING) => {}
            _ = shutdown.changed() => return Ok(()),
        }
        if !allowed(e) {
            break;
        }
        let mut now = ask(&mut stream).await;
        // The server hung up: the next ones, from the same port, before the NAT forgets it.
        for _ in servers {
            if now.is_ok() {
                break;
            }
            at = (at + 1) % servers.len();
            now = open(e, servers[at]).await.map(|(s, public)| {
                stream = s;
                public
            });
        }
        if now.ok() != Some(public) {
            e.log("info", format!("STUN: lost the public port {public}"));
            worked = true; // Worth another try soon.
            break;
        }
        let reached = tested(&e.state());
        match reached {
            Some(true) => {
                if !worked {
                    e.log("info", "STUN: others can connect to us now".into());
                }
                (worked, bad) = (true, None);
            }
            Some(false) if bad.is_none() => bad = Some(Instant::now()),
            _ => {}
        }
        if bad.is_some_and(|t| t.elapsed() > TEST_TIME) {
            break;
        }
    }
    set_port(e, 0);
    if worked || !allowed(e) {
        Ok(())
    } else {
        Err("others still can't connect to the public port".into())
    }
}

/// Changes the port we tell others (0: our own) and has the networks test it.
fn set_port(e: &Engine, port: u16) {
    e.stun_port.store(port, Ordering::Relaxed);
    let server = {
        let mut st = e.state();
        // Others get one port for both addresses, and over IPv6 only ours is open.
        st.ipv6.withheld = port != 0 && port != e.tcp_port;
        st.kad.tcp_test = None;
        st.server.as_ref().and_then(|s| s.address.parse().ok())
    };
    let _ = e.kad_tx.send(crate::kad::Cmd::TestPorts);
    // It learns our port, and tests it, at login.
    if server.is_some() {
        e.connect_server(server);
    }
}

/// Connects to a STUN server from our TCP port and asks for our public address.
async fn open(e: &Engine, server: &str) -> io::Result<(TcpStream, SocketAddrV4)> {
    e.traffic_allowed()?;
    let bind = e.cfg().bind_ip();
    let connect = async {
        let to = tokio::net::lookup_host(server)
            .await?
            .find_map(|a| match a {
                SocketAddr::V4(a) => Some(a),
                SocketAddr::V6(_) => None,
            })
            .ok_or_else(|| io::Error::other("no IPv4 address"))?;
        let local = match bind {
            Some(ip) => ip,
            None => crate::nat::local_ip_towards(*to.ip())
                .await
                .ok_or_else(|| io::Error::other("no network"))?,
        };
        let s = TcpSocket::new_v4()?;
        s.set_reuseaddr(true)?;
        #[cfg(unix)]
        s.set_reuseport(true)?;
        s.bind((local, e.tcp_port).into())?;
        s.connect(to.into()).await
    };
    let mut s = timeout(Duration::from_secs(5), connect).await??;
    let public = ask(&mut s).await?;
    Ok((s, public))
}

/// A STUN binding request (RFC 8489).
pub(crate) fn request(id: &[u8; 12]) -> Vec<u8> {
    [&[0, 1, 0, 0], &COOKIE[..], id].concat()
}

/// One binding request on an open connection.
async fn ask(s: &mut TcpStream) -> io::Result<SocketAddrV4> {
    let id: [u8; 12] = util::random_bytes();
    let req = request(&id);
    let exchange = async {
        s.write_all(&req).await?;
        let mut head = [0; 20];
        s.read_exact(&mut head).await?;
        let mut body = vec![0; usize::from(u16::from_be_bytes([head[2], head[3]]))];
        s.read_exact(&mut body).await?;
        io::Result::Ok([&head[..], &body[..]].concat())
    };
    let answer = timeout(Duration::from_secs(5), exchange).await??;
    parse(&answer, &id).ok_or_else(|| io::Error::other("not a STUN answer"))
}

/// Our public address in the answer to the request `id`.
pub fn parse(b: &[u8], id: &[u8; 12]) -> Option<SocketAddrV4> {
    if b.get(..2)? != [1, 1] || b.get(4..8)? != COOKIE || b.get(8..20)? != id {
        return None;
    }
    let mut plain = None;
    let mut rest = &b[20..];
    while let Some((&[t0, t1, l0, l1], tail)) = rest.split_first_chunk::<4>() {
        let len = usize::from(u16::from_be_bytes([l0, l1]));
        let value = tail.get(..len)?;
        // Family 1 is IPv4.
        if let (ty @ (0x0001 | 0x0020), &[_, 1, p0, p1, a, b, c, d]) =
            (u16::from_be_bytes([t0, t1]), value)
        {
            let (port, ip) = (
                u16::from_be_bytes([p0, p1]),
                u32::from_be_bytes([a, b, c, d]),
            );
            let cookie = u32::from_be_bytes(COOKIE);
            if ty == 0x0020 {
                let port = port ^ (cookie >> 16) as u16;
                return Some(SocketAddrV4::new(Ipv4Addr::from(ip ^ cookie), port))
                    .filter(|a| a.port() != 0);
            }
            plain = Some(SocketAddrV4::new(Ipv4Addr::from(ip), port)).filter(|a| a.port() != 0);
        }
        rest = tail.get(len.next_multiple_of(4)..).unwrap_or_default();
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;
    use std::sync::{Arc, Mutex};

    /// A STUN server that says our address is whatever `public` holds.
    async fn server(public: Arc<Mutex<SocketAddrV4>>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let public = public.clone();
                tokio::spawn(async move {
                    let mut req = [0; 20];
                    while s.read_exact(&mut req).await.is_ok() {
                        let a = *public.lock().unwrap();
                        let cookie = u32::from_be_bytes(COOKIE);
                        let mut res = vec![1, 1, 0, 20];
                        res.extend_from_slice(&req[4..]);
                        // SOFTWARE, padded to four bytes, before the address.
                        res.extend_from_slice(&[0x80, 0x22, 0, 3, b'a', b'b', b'c', 0]);
                        res.extend_from_slice(&[0, 0x20, 0, 8, 0, 1]);
                        res.extend_from_slice(&(a.port() ^ (cookie >> 16) as u16).to_be_bytes());
                        res.extend_from_slice(&(u32::from(*a.ip()) ^ cookie).to_be_bytes());
                        s.write_all(&res).await.unwrap();
                    }
                });
            }
        });
        at
    }

    async fn engine(name: &str) -> (Engine, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("om-stun-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let e = Engine::start(Config {
            data_dir: dir.clone(),
            temp_dir: dir.join("temp"),
            incoming_dir: dir.join("incoming"),
            tcp_port: 0,
            udp_port: 0,
            server_met_url: String::new(),
            nodes_dat_url: String::new(),
            auto_connect: false,
            check_updates: false,
            countries: false,
            kad: false,
            upnp: false,
            ..Config::default()
        })
        .await
        .unwrap();
        (e, dir)
    }

    #[tokio::test]
    async fn tells_others_the_public_port_while_it_lasts() {
        let (e, dir) = engine("hold").await;
        let public = Arc::new(Mutex::new("203.0.113.7:40000".parse().unwrap()));
        let (a, b) = (server(public.clone()).await, server(public.clone()).await);
        let far = "198.51.100.1".parse().unwrap();
        let near = "192.168.1.2".parse().unwrap();
        assert_eq!(e.hello_info(far).tcp_port, e.tcp_port);

        let (e2, mut shutdown) = (e.clone(), e.shutdown.subscribe());
        let task = tokio::spawn(async move { hold(&e2, &[&a, &b], &mut shutdown).await });
        while e.public_tcp_port() != 40000 {
            sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(e.hello_info(far).tcp_port, 40000);
        assert_eq!(e.hello_info(near).tcp_port, e.tcp_port, "no NAT at home");
        assert!(e.state().ipv6.withheld);
        // Sharing the port left the listener working.
        TcpStream::connect(("127.0.0.1", e.tcp_port)).await.unwrap();

        *public.lock().unwrap() = "203.0.113.7:40001".parse().unwrap();
        let end = timeout(Duration::from_secs(10), task).await.unwrap();
        assert_eq!(end.unwrap(), Ok(()));
        assert_eq!(e.public_tcp_port(), e.tcp_port);
        assert!(!e.state().ipv6.withheld);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn gives_up_on_a_nat_with_a_port_per_connection() {
        let (e, dir) = engine("symmetric").await;
        let at = |s: &str| Arc::new(Mutex::new(s.parse().unwrap()));
        let a = server(at("203.0.113.7:40000")).await;
        let b = server(at("203.0.113.7:40001")).await;
        let mut shutdown = e.shutdown.subscribe();
        let end = hold(&e, &[&a, &b], &mut shutdown).await;
        assert!(end.unwrap_err().contains("another port"));
        assert_eq!(e.public_tcp_port(), e.tcp_port);
        let end = hold(&e, &[&a], &mut shutdown).await;
        assert!(end.unwrap_err().contains("do not answer"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Run by hand to see that the servers still answer: `cargo test -- --ignored stun`.
    #[tokio::test]
    #[ignore = "needs the Internet"]
    async fn the_public_servers_answer() {
        let (e, dir) = engine("servers").await;
        let mut down = Vec::new();
        for s in SERVERS {
            match open(&e, s).await {
                Ok((mut c, a)) => {
                    // They must also answer again on the same connection.
                    let again = ask(&mut c).await.unwrap();
                    assert_eq!(again, a);
                    let same = a.port() == e.tcp_port;
                    println!("{s}: answers twice; public port same as ours: {same}");
                }
                Err(err) => down.push(format!("{s}: {err}")),
            }
        }
        let _ = std::fs::remove_dir_all(dir);
        assert!(down.is_empty(), "{down:?}");
    }

    #[tokio::test]
    async fn a_port_in_use_is_still_an_error() {
        let l = listener("127.0.0.1:0".parse().unwrap()).await.unwrap();
        let SocketAddr::V4(at) = l.local_addr().unwrap() else {
            unreachable!()
        };
        assert!(listener(at).await.is_err());
    }
}
