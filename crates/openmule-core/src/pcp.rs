//! Port mapping with PCP (RFC 6887) or its predecessor NAT-PMP (RFC 6886),
//! for routers that speak those instead of UPnP (Apple, OpenWrt, many others).
//! Both use UDP port 5351 on the default gateway; a NAT-PMP-only router answers
//! a PCP request with "unsupported version", and we fall back.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::timeout;

pub const PORT: u16 = 5351;
const TCP: u8 = 6;
const UDP: u8 = 17;

/// What one mapping request got: the external port and public IP (if told).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mapped {
    pub external_port: u16,
    pub external_ip: Option<Ipv4Addr>,
}

fn mapped_v4(ip: Ipv4Addr) -> [u8; 16] {
    let mut b = [0u8; 16];
    b[10] = 0xFF;
    b[11] = 0xFF;
    b[12..].copy_from_slice(&ip.octets());
    b
}

/// Sends `req` and waits for an answer, retrying like RFC 6886 (250 ms, doubling).
async fn exchange(sock: &UdpSocket, to: SocketAddrV4, req: &[u8]) -> Option<Vec<u8>> {
    let mut wait = Duration::from_millis(250);
    for _ in 0..4 {
        sock.send_to(req, to).await.ok()?;
        let mut buf = [0u8; 1100];
        if let Ok(Ok((n, from))) = timeout(wait, sock.recv_from(&mut buf)).await
            && from.ip() == std::net::IpAddr::V4(*to.ip())
        {
            return Some(buf[..n].to_vec());
        }
        wait *= 2;
    }
    None
}

/// Maps `port` (same number outside) for `lifetime` seconds; 0 deletes it.
/// Tries PCP first, then NAT-PMP.
pub async fn map(
    gw: SocketAddrV4,
    local: Ipv4Addr,
    tcp: bool,
    port: u16,
    lifetime: u32,
) -> Result<Mapped, String> {
    let sock = UdpSocket::bind((local, 0))
        .await
        .map_err(|e| e.to_string())?;
    match pcp(&sock, gw, local, tcp, port, lifetime).await {
        Err(Fallback::Pmp) => pmp(&sock, gw, tcp, port, lifetime).await,
        Err(Fallback::Fail(e)) => Err(e),
        Ok(m) => Ok(m),
    }
}

enum Fallback {
    Pmp,
    Fail(String),
}

async fn pcp(
    sock: &UdpSocket,
    gw: SocketAddrV4,
    local: Ipv4Addr,
    tcp: bool,
    port: u16,
    lifetime: u32,
) -> Result<Mapped, Fallback> {
    let nonce: [u8; 12] = crate::util::random_bytes();
    let mut req = vec![2, 1, 0, 0];
    req.extend(lifetime.to_be_bytes());
    req.extend(mapped_v4(local));
    req.extend(nonce);
    req.extend([if tcp { TCP } else { UDP }, 0, 0, 0]);
    req.extend(port.to_be_bytes());
    req.extend(port.to_be_bytes());
    req.extend(mapped_v4(Ipv4Addr::UNSPECIFIED));
    let Some(r) = exchange(sock, gw, &req).await else {
        return Err(Fallback::Pmp);
    };
    // A NAT-PMP server answers version 0, result 1 (unsupported version).
    if r.first() == Some(&0) {
        return Err(Fallback::Pmp);
    }
    if r.len() < 60 || r[0] != 2 || r[1] != 0x81 || r[24..36] != nonce {
        return Err(Fallback::Fail("bad PCP answer".into()));
    }
    if r[3] != 0 {
        return Err(Fallback::Fail(format!(
            "PCP refused the mapping (result {})",
            r[3]
        )));
    }
    let ip = Ipv4Addr::new(r[56], r[57], r[58], r[59]);
    Ok(Mapped {
        external_port: u16::from_be_bytes([r[42], r[43]]),
        external_ip: (!ip.is_unspecified()).then_some(ip),
    })
}

async fn pmp(
    sock: &UdpSocket,
    gw: SocketAddrV4,
    tcp: bool,
    port: u16,
    lifetime: u32,
) -> Result<Mapped, String> {
    let op = if tcp { 2 } else { 1 };
    let mut req = vec![0, op, 0, 0];
    req.extend(port.to_be_bytes());
    req.extend(port.to_be_bytes());
    req.extend(lifetime.to_be_bytes());
    let r = exchange(sock, gw, &req)
        .await
        .ok_or("no answer from the router (PCP / NAT-PMP)")?;
    if r.len() < 16 || r[0] != 0 || r[1] != 128 + op {
        return Err("bad NAT-PMP answer".into());
    }
    let result = u16::from_be_bytes([r[2], r[3]]);
    if result != 0 {
        return Err(format!("NAT-PMP refused the mapping (result {result})"));
    }
    let external_ip = match exchange(sock, gw, &[0, 0]).await {
        Some(a) if a.len() >= 12 && a[1] == 128 && a[2..4] == [0, 0] => {
            Some(Ipv4Addr::new(a[8], a[9], a[10], a[11]))
        }
        _ => None,
    };
    Ok(Mapped {
        external_port: u16::from_be_bytes([r[10], r[11]]),
        external_ip,
    })
}

/// The default gateway, from the OS routing table; else the usual `x.y.z.1`.
pub async fn default_gateway(local: Ipv4Addr) -> Ipv4Addr {
    let found = tokio::task::spawn_blocking(routing_table_gateway)
        .await
        .ok()
        .flatten();
    found.unwrap_or_else(|| {
        let o = local.octets();
        Ipv4Addr::new(o[0], o[1], o[2], 1)
    })
}

fn routing_table_gateway() -> Option<Ipv4Addr> {
    // Linux: the default route's gateway, little-endian hex.
    if let Ok(t) = std::fs::read_to_string("/proc/net/route") {
        return t.lines().skip(1).find_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f.get(1) == Some(&"00000000"))
                .then(|| u32::from_str_radix(f.get(2)?, 16).ok())
                .flatten()
                .map(|g| Ipv4Addr::from(g.swap_bytes()))
                .filter(|g| !g.is_unspecified())
        });
    }
    // macOS / BSD: "gateway: 192.168.1.1"; Windows: the 0.0.0.0 row of `route print`.
    let (cmd, args): (&str, &[&str]) = if cfg!(windows) {
        ("route", &["print", "-4", "0.0.0.0"])
    } else {
        ("route", &["-n", "get", "default"])
    };
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        match f.as_slice() {
            ["gateway:", g, ..] => g.parse().ok(),
            ["0.0.0.0", "0.0.0.0", g, ..] => g.parse().ok(),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake router: NAT-PMP only when `pmp_only`, else PCP.
    async fn router(pmp_only: bool) -> SocketAddrV4 {
        let s = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let std::net::SocketAddr::V4(at) = s.local_addr().unwrap() else {
            panic!()
        };
        tokio::spawn(async move {
            let mut buf = [0u8; 1100];
            loop {
                let (n, from) = s.recv_from(&mut buf).await.unwrap();
                let q = &buf[..n];
                let a = match (q[0], pmp_only) {
                    (2, true) => vec![0, 0x81, 0, 1, 0, 0, 0, 0],
                    (2, false) => {
                        let mut a = vec![2, 0x81, 0, 0];
                        a.extend(&q[4..8]);
                        a.extend([0; 16]);
                        a.extend(&q[24..60]);
                        a[56..60].copy_from_slice(&[203, 0, 113, 7]);
                        a
                    }
                    (0, _) if q[1] == 0 => vec![0, 128, 0, 0, 0, 0, 0, 1, 198, 51, 100, 2],
                    (0, _) => {
                        let mut a = vec![0, 128 + q[1], 0, 0, 0, 0, 0, 1];
                        a.extend(&q[4..12]);
                        a
                    }
                    _ => continue,
                };
                s.send_to(&a, from).await.unwrap();
            }
        });
        at
    }

    #[tokio::test]
    async fn pcp_and_nat_pmp_fallback() {
        let pcp = router(false).await;
        let m = map(pcp, Ipv4Addr::LOCALHOST, true, 4662, 3600)
            .await
            .unwrap();
        assert_eq!(
            m,
            Mapped {
                external_port: 4662,
                external_ip: Some(Ipv4Addr::new(203, 0, 113, 7))
            }
        );
        let pmp = router(true).await;
        let m = map(pmp, Ipv4Addr::LOCALHOST, false, 4672, 3600)
            .await
            .unwrap();
        assert_eq!(
            m,
            Mapped {
                external_port: 4672,
                external_ip: Some(Ipv4Addr::new(198, 51, 100, 2))
            }
        );
    }
}
