//! Minimal HTTP/1.0 GET for bootstrap files (`server.met`, `nodes.dat`, IP filters).
//! http:// and https:// (rustls with bundled Mozilla roots).

use std::io;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::timeout;
use tokio_rustls::rustls;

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

/// One request; returns the body of a successful response (empty for 202).
pub async fn request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> io::Result<Vec<u8>> {
    request_via("", None, method, url, headers, body).await
}

/// Like [`request`], through a proxy (see [`crate::proxy`]).
pub async fn request_via(
    proxy: &str,
    bind: Option<std::net::Ipv4Addr>,
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> io::Result<Vec<u8>> {
    let mut url = url.to_owned();
    let mut headers = headers;
    let mut first_host: Option<String> = None;
    for _ in 0..4 {
        // URLs come from links and servers: no spaces or line breaks into the request.
        if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(io::Error::other(format!("invalid URL: {url:?}")));
        }
        let (tls, rest) = match url.split_once("://") {
            Some(("http", r)) => (false, r),
            Some(("https", r)) => (true, r),
            _ => return Err(io::Error::other(format!("unsupported URL: {url}"))),
        };
        let (host, path) = rest
            .split_once('/')
            .map_or((rest, "/".to_owned()), |(h, p)| (h, format!("/{p}")));
        let (name, port) = match host.rsplit_once(':') {
            Some((h, p)) => (
                h,
                p.parse()
                    .map_err(|_| io::Error::other(format!("bad port in {url}")))?,
            ),
            None => (host, if tls { 443 } else { 80 }),
        };
        // Credentials only go to the host they were meant for, not where it redirects.
        if first_host.get_or_insert_with(|| host.to_owned()) != host {
            headers = &[];
        }
        let s = timeout(
            Duration::from_secs(15),
            crate::proxy::connect(proxy, bind, name, port),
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
        let exchange = async {
            if tls {
                let server = rustls::pki_types::ServerName::try_from(name.to_owned())
                    .map_err(|_| io::Error::other(format!("bad host in {url}")))?;
                let s = tls_connector().connect(server, s).await?;
                send_and_read(s, req.as_bytes(), body).await
            } else {
                send_and_read(s, req.as_bytes(), body).await
            }
        };
        let mut buf = timeout(Duration::from_secs(60), exchange).await??;
        let end = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| io::Error::other("bad HTTP response"))?;
        let head = String::from_utf8_lossy(&buf[..end]).into_owned();
        let header = |name: &str| {
            head.lines().find_map(|l| {
                l.split_once(':')
                    .filter(|(k, _)| k.eq_ignore_ascii_case(name))
                    .map(|(_, v)| v.trim())
            })
        };
        let status: u16 = head
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if (300..400).contains(&status) {
            let loc =
                header("location").ok_or_else(|| io::Error::other("redirect without location"))?;
            url = if loc.starts_with('/') {
                format!("{}://{host}{loc}", if tls { "https" } else { "http" })
            } else {
                loc.to_owned()
            };
            continue;
        }
        if status == 202 {
            return Ok(Vec::new());
        }
        if !(200..300).contains(&status) {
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
        let body = buf.split_off(end + 4);
        // Connections do get cut halfway. Not checked for plain addresses: some routers (UPnP)
        // announce a wrong length.
        if name.parse::<std::net::IpAddr>().is_err()
            && let Some(len) = header("content-length").and_then(|v| v.parse::<usize>().ok())
            && body.len() < len
        {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("only {} of {len} bytes came from {url}", body.len()),
            ));
        }
        return Ok(body);
    }
    Err(io::Error::other("too many redirects"))
}

/// Writes the request and reads the whole response (HTTP/1.0: the server closes).
async fn send_and_read<S: AsyncRead + AsyncWrite + Unpin>(
    mut s: S,
    head: &[u8],
    body: &[u8],
) -> io::Result<Vec<u8>> {
    s.write_all(head).await?;
    s.write_all(body).await?;
    s.flush().await?;
    let mut buf = Vec::new();
    match s.take(MAX_BODY as u64).read_to_end(&mut buf).await {
        // Many servers close TLS without close_notify; the caller checks the length.
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof && !buf.is_empty() => Ok(buf),
        r => r.map(|_| buf),
    }
}

fn tls_connector() -> tokio_rustls::TlsConnector {
    static CONFIG: std::sync::OnceLock<std::sync::Arc<rustls::ClientConfig>> =
        std::sync::OnceLock::new();
    // ring keeps the build lean (aws-lc needs cmake); fetching public lists does not
    // need its post-quantum key exchange.
    #[allow(deprecated)]
    let config = CONFIG.get_or_init(|| {
        let roots = rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.into(),
        };
        std::sync::Arc::new(
            rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .expect("ring supports the default TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth(),
        )
    });
    tokio_rustls::TlsConnector::from(config.clone())
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Needs the Internet: `cargo test -p openmule-core https -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn https_download() {
        let body = super::get("https://www.rust-lang.org/").await.unwrap();
        assert!(String::from_utf8_lossy(&body).contains("Rust"));
    }

    #[tokio::test]
    async fn cut_answers_are_errors() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://localhost:{}/", l.local_addr().unwrap().port());
        tokio::spawn(async move {
            for len in [5, 9] {
                let (mut s, _) = l.accept().await.unwrap();
                let _ = s.read(&mut [0; 1024]).await;
                let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {len}\r\n\r\nhello");
                s.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        assert_eq!(super::get(&url).await.unwrap(), b"hello");
        let e = super::get(&url).await.unwrap_err();
        assert!(e.to_string().starts_with("only 5 of 9 bytes"), "{e}");
    }

    #[tokio::test]
    async fn urls_cannot_inject_request_lines() {
        let e = super::get("http://127.0.0.1:9/a\r\nX-Evil: 1")
            .await
            .unwrap_err();
        assert!(e.to_string().starts_with("invalid URL"), "{e}");
    }
}
