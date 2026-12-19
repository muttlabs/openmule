//! Minimal HTTP/1.0 GET for bootstrap files (`server.met`, `nodes.dat`, IP filters).
//! shortcut: plain http:// only; https needs a TLS stack — add one if a list moves to https.

use std::io;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

const MAX_BODY: usize = 64 << 20;

pub async fn get(url: &str) -> io::Result<Vec<u8>> {
    request("GET", url, &[], &[]).await
}

/// POSTs a JSON body (used by `openmuled mcp` to reach a running daemon).
pub async fn post_json(url: &str, token: &str, body: &[u8]) -> io::Result<Vec<u8>> {
    let auth = format!("Bearer {token}");
    let mut h = vec![("Content-Type", "application/json")];
    if !token.is_empty() {
        h.push(("Authorization", &auth));
    }
    request("POST", url, &h, body).await
}

/// One request; returns the body of a 200 response (empty for 202).
pub async fn request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> io::Result<Vec<u8>> {
    request_via("", method, url, headers, body).await
}

/// Like [`request`], through a proxy (see [`crate::proxy`]).
pub async fn request_via(
    proxy: &str,
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> io::Result<Vec<u8>> {
    let mut url = url.to_owned();
    for _ in 0..4 {
        let rest = url
            .strip_prefix("http://")
            .ok_or_else(|| io::Error::other(format!("unsupported URL (http:// only): {url}")))?;
        let (host, path) = rest
            .split_once('/')
            .map_or((rest, "/".to_owned()), |(h, p)| (h, format!("/{p}")));
        let (name, port) = match host.rsplit_once(':') {
            Some((h, p)) => (
                h,
                p.parse()
                    .map_err(|_| io::Error::other(format!("bad port in {url}")))?,
            ),
            None => (host, 80),
        };
        let mut s = timeout(
            Duration::from_secs(15),
            crate::proxy::connect(proxy, name, port),
        )
        .await??;
        let mut req = format!(
            "{method} {path} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: openmule\r\nAccept: */*\r\n"
        );
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        if method == "POST" {
            req.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        req.push_str("\r\n");
        s.write_all(req.as_bytes()).await?;
        s.write_all(body).await?;
        let mut buf = Vec::new();
        timeout(
            Duration::from_secs(60),
            s.take(MAX_BODY as u64).read_to_end(&mut buf),
        )
        .await??;
        let end = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| io::Error::other("bad HTTP response"))?;
        let head = String::from_utf8_lossy(&buf[..end]).into_owned();
        let status: u16 = head
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if (300..400).contains(&status) {
            let loc = head
                .lines()
                .find_map(|l| {
                    l.split_once(':')
                        .filter(|(k, _)| k.eq_ignore_ascii_case("location"))
                        .map(|(_, v)| v.trim())
                })
                .ok_or_else(|| io::Error::other("redirect without location"))?;
            url = if loc.starts_with('/') {
                format!("http://{host}{loc}")
            } else {
                loc.to_owned()
            };
            continue;
        }
        if status == 202 {
            return Ok(Vec::new());
        }
        if status != 200 {
            // SOAP faults (UPnP) carry the reason in <errorCode>/<errorDescription>.
            let body = String::from_utf8_lossy(&buf[end + 4..]);
            let detail = ["errorCode", "errorDescription"]
                .iter()
                .filter_map(|t| {
                    let (_, rest) = body.split_once(&format!("<{t}>"))?;
                    Some(rest.split_once('<')?.0.trim().to_owned())
                })
                .collect::<Vec<_>>()
                .join(" ");
            let detail = if detail.is_empty() {
                String::new()
            } else {
                format!(" ({detail})")
            };
            return Err(io::Error::other(format!("HTTP {status} for {url}{detail}")));
        }
        return Ok(buf.split_off(end + 4));
    }
    Err(io::Error::other("too many redirects"))
}
