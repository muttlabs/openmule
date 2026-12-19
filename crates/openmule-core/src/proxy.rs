//! Outgoing TCP through a SOCKS5 or HTTP CONNECT proxy, like eMule's proxy settings.
//! The proxy is a URL: `socks5://[user:pass@]host:port` or `http://[user:pass@]host:port`;
//! an empty string connects directly.

use std::io;

use base64ct::{Base64, Encoding};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};

use std::net::Ipv4Addr;

async fn tcp(bind: Option<Ipv4Addr>, host: &str, port: u16) -> io::Result<TcpStream> {
    let Some(ip) = bind else {
        return TcpStream::connect((host, port)).await;
    };
    let mut last = io::Error::other(format!("{host} has no IPv4 address"));
    for a in tokio::net::lookup_host((host, port))
        .await?
        .filter(|a| a.is_ipv4())
    {
        let s = TcpSocket::new_v4()?;
        s.bind((ip, 0).into())?;
        match s.connect(a).await {
            Ok(c) => return Ok(c),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Connects to `host:port`, through `proxy` when it is set, from the local
/// address `bind` when given (so traffic stays on one interface, e.g. a VPN).
pub async fn connect(
    proxy: &str,
    bind: Option<Ipv4Addr>,
    host: &str,
    port: u16,
) -> io::Result<TcpStream> {
    if proxy.is_empty() {
        return tcp(bind, host, port).await;
    }
    let bad = || io::Error::other(format!("bad proxy URL: {proxy}"));
    let (scheme, rest) = proxy.split_once("://").ok_or_else(bad)?;
    let (auth, at) = match rest.trim_end_matches('/').rsplit_once('@') {
        Some((a, h)) => (Some(a.split_once(':').unwrap_or((a, ""))), h),
        None => (None, rest.trim_end_matches('/')),
    };
    let (ph, pp) = at.rsplit_once(':').ok_or_else(bad)?;
    let mut s = tcp(bind, ph, pp.parse().map_err(|_| bad())?).await?;
    match scheme {
        "socks5" | "socks5h" => socks5(&mut s, auth, host, port).await?,
        "http" => http_connect(&mut s, auth, host, port).await?,
        _ => return Err(bad()),
    }
    Ok(s)
}

async fn socks5(
    s: &mut TcpStream,
    auth: Option<(&str, &str)>,
    host: &str,
    port: u16,
) -> io::Result<()> {
    let fail = |m: &str| io::Error::other(format!("SOCKS5 proxy: {m}"));
    s.write_all(if auth.is_some() {
        &[5, 2, 0, 2]
    } else {
        &[5, 1, 0]
    })
    .await?;
    let mut r = [0u8; 2];
    s.read_exact(&mut r).await?;
    match (r, auth) {
        ([5, 0], _) => {}
        ([5, 2], Some((user, pass))) => {
            let mut m = vec![1, user.len() as u8];
            m.extend_from_slice(user.as_bytes());
            m.push(pass.len() as u8);
            m.extend_from_slice(pass.as_bytes());
            s.write_all(&m).await?;
            s.read_exact(&mut r).await?;
            if r[1] != 0 {
                return Err(fail("login refused"));
            }
        }
        _ => return Err(fail("no acceptable login method")),
    }
    let mut m = vec![5, 1, 0];
    match host.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => {
            m.push(1);
            m.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            m.extend_from_slice(&[3, host.len() as u8]);
            m.extend_from_slice(host.as_bytes());
        }
    }
    m.extend_from_slice(&port.to_be_bytes());
    s.write_all(&m).await?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await?;
    if head[1] != 0 {
        return Err(fail(&format!("connect refused (code {})", head[1])));
    }
    // Skip the bound address and port.
    let len = match head[3] {
        1 => 4,
        4 => 16,
        3 => s.read_u8().await? as usize,
        _ => return Err(fail("bad reply")),
    };
    let mut skip = vec![0u8; len + 2];
    s.read_exact(&mut skip).await?;
    Ok(())
}

async fn http_connect(
    s: &mut TcpStream,
    auth: Option<(&str, &str)>,
    host: &str,
    port: u16,
) -> io::Result<()> {
    let mut req = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if let Some((user, pass)) = auth {
        let token = Base64::encode_string(format!("{user}:{pass}").as_bytes());
        req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).await?;
    // Read the reply head byte by byte so no tunnelled data gets eaten.
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 8192 {
            return Err(io::Error::other("HTTP proxy: reply too long"));
        }
        head.push(s.read_u8().await?);
    }
    let status = String::from_utf8_lossy(&head);
    let line = status.lines().next().unwrap_or_default();
    if line.split_whitespace().nth(1) != Some("200") {
        return Err(io::Error::other(format!("HTTP proxy: {line}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// A one-shot target that echoes one line back.
    async fn echo() -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut b = [0u8; 4];
            s.read_exact(&mut b).await.unwrap();
            s.write_all(&b).await.unwrap();
        });
        port
    }

    /// A minimal proxy: checks the client's handshake, then relays to the target.
    async fn proxy(socks: bool, target: u16) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut c, _) = l.accept().await.unwrap();
            if socks {
                let mut b = [0u8; 4];
                c.read_exact(&mut b).await.unwrap();
                assert_eq!(b, [5, 2, 0, 2]);
                c.write_all(&[5, 2]).await.unwrap();
                let mut login = [0u8; 8]; // 1, 3, "bob", 2, "pw"
                c.read_exact(&mut login).await.unwrap();
                assert_eq!(&login, b"\x01\x03bob\x02pw");
                c.write_all(&[1, 0]).await.unwrap();
                let mut req = [0u8; 10];
                c.read_exact(&mut req).await.unwrap();
                assert_eq!(&req[..8], &[5, 1, 0, 1, 127, 0, 0, 1]);
                assert_eq!(u16::from_be_bytes([req[8], req[9]]), target);
                c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
            } else {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(c.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap();
                assert!(head.starts_with(&format!("CONNECT localhost:{target} ")));
                c.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                    .await
                    .unwrap();
            }
            let mut t = TcpStream::connect(("127.0.0.1", target)).await.unwrap();
            tokio::io::copy_bidirectional(&mut c, &mut t).await.ok();
        });
        port
    }

    #[tokio::test]
    async fn tunnels_through_socks5_and_http() {
        for socks in [true, false] {
            let target = echo().await;
            let p = proxy(socks, target).await;
            let (url, host) = if socks {
                (format!("socks5://bob:pw@127.0.0.1:{p}"), "127.0.0.1")
            } else {
                (format!("http://127.0.0.1:{p}"), "localhost")
            };
            let mut s = connect(&url, Some(Ipv4Addr::LOCALHOST), host, target)
                .await
                .unwrap();
            s.write_all(b"ping").await.unwrap();
            let mut b = [0u8; 4];
            s.read_exact(&mut b).await.unwrap();
            assert_eq!(&b, b"ping");
        }
    }
}
