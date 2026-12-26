//! Framed eD2K TCP connections with the optional obfuscation layer.

use std::io;

use openmule_proto::Md4Hash;
use openmule_proto::crypt::{self, Rc4};
use openmule_proto::io::{Reader, Writer};
use openmule_proto::packet::Packet;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::util::{random_bytes, random_u32};

/// Longest a packet (10 KB at most in uploads) may take to go out.
const WRITE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

pub struct ConnReader {
    half: Box<dyn AsyncRead + Send + Unpin>,
    buf: Vec<u8>,
    key: Option<Rc4>,
}

pub struct ConnWriter {
    half: Box<dyn AsyncWrite + Send + Unpin>,
    key: Option<Rc4>,
}

fn invalid(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

impl ConnReader {
    /// Next packet (already decompressed). Cancel-safe: no data is lost if
    /// the future is dropped while waiting.
    pub async fn recv(&mut self) -> io::Result<Packet> {
        loop {
            if let Some((p, n)) = Packet::decode_tcp(&self.buf).map_err(invalid)? {
                self.buf.drain(..n);
                return p.unpack().map_err(invalid);
            }
            // Read into a scratch buffer so a cancelled read leaves `buf` untouched.
            let mut tmp = vec![0u8; 16 * 1024];
            let n = self.half.read(&mut tmp).await?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let start = self.buf.len();
            self.buf.extend_from_slice(&tmp[..n]);
            if let Some(k) = &mut self.key {
                k.apply(&mut self.buf[start..]);
            }
        }
    }

    async fn exact(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut v = vec![0; n];
        self.half.read_exact(&mut v).await?;
        if let Some(k) = &mut self.key {
            k.apply(&mut v);
        }
        Ok(v)
    }
}

impl ConnWriter {
    pub async fn send(&mut self, p: &Packet) -> io::Result<()> {
        tracing::trace!(
            "-> {:#04x}/{:#04x} ({} bytes)",
            p.proto,
            p.opcode,
            p.payload.len()
        );
        self.raw(p.encode_tcp()).await
    }

    async fn raw(&mut self, mut data: Vec<u8>) -> io::Result<()> {
        if let Some(k) = &mut self.key {
            k.apply(&mut data);
        }
        // A peer that stops reading would otherwise hold its session, and its slot, forever.
        tokio::time::timeout(WRITE_TIMEOUT, self.half.write_all(&data))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "peer stopped reading"))?
    }
}

/// Has the system check an idle connection, so one that died unseen (the computer slept, the
/// router forgot it) ends with an error a few minutes later instead of never.
pub fn keep_alive(stream: &TcpStream) -> io::Result<()> {
    let every = socket2::TcpKeepalive::new()
        .with_time(std::time::Duration::from_secs(60))
        .with_interval(std::time::Duration::from_secs(15));
    socket2::SockRef::from(stream).set_tcp_keepalive(&every)
}

/// Outgoing connection. With `target` (the peer's user hash) the stream is obfuscated.
pub async fn connect(
    stream: TcpStream,
    target: Option<&Md4Hash>,
) -> io::Result<(ConnReader, ConnWriter)> {
    stream.set_nodelay(true)?;
    let (r, w) = stream.into_split();
    let mut rd = ConnReader {
        half: Box::new(r),
        buf: Vec::new(),
        key: None,
    };
    let mut wr = ConnWriter {
        half: Box::new(w),
        key: None,
    };
    let Some(target) = target else {
        return Ok((rd, wr));
    };
    let random = random_u32();
    let (send, recv) = crypt::requester_keys(target, random);
    let [marker] = random_bytes();
    let mut hello = Writer::new();
    hello.u8(crypt::semi_random_marker(marker)).u32(random);
    wr.half.write_all(&hello.into_inner()).await?;
    wr.key = Some(send);
    let mut body = Writer::new();
    body.u32(crypt::MAGIC_SYNC)
        .u8(crypt::METHOD_OBFUSCATION)
        .u8(crypt::METHOD_OBFUSCATION)
        .u8(0);
    wr.raw(body.into_inner()).await?;
    rd.key = Some(recv);
    let head = rd.exact(6).await?;
    let mut r = Reader::new(&head);
    if r.u32().map_err(invalid)? != crypt::MAGIC_SYNC {
        return Err(invalid("obfuscation handshake failed"));
    }
    let _method = r.u8().map_err(invalid)?;
    let pad = r.u8().map_err(invalid)?;
    rd.exact(pad.into()).await?;
    Ok((rd, wr))
}

/// Outgoing obfuscated connection to a server (Diffie-Hellman handshake).
pub async fn connect_server(stream: TcpStream) -> io::Result<(ConnReader, ConnWriter)> {
    use rsa::BigUint;
    stream.set_nodelay(true)?;
    let (r, w) = stream.into_split();
    let mut rd = ConnReader {
        half: Box::new(r),
        buf: Vec::new(),
        key: None,
    };
    let mut wr = ConnWriter {
        half: Box::new(w),
        key: None,
    };
    let p = BigUint::from_bytes_be(&crypt::DH768_P);
    let a = BigUint::from_bytes_be(&random_bytes::<16>());
    let [marker, pad] = random_bytes();
    let mut hello = Writer::new();
    hello
        .u8(crypt::semi_random_marker(marker))
        .bytes(&be96(&BigUint::from(2u8).modpow(&a, &p)))
        .u8(pad % 16)
        .bytes(&random_bytes::<16>()[..usize::from(pad % 16)]);
    wr.half.write_all(&hello.into_inner()).await?;
    let gb = rd.exact(96).await?;
    let secret = be96(&BigUint::from_bytes_be(&gb).modpow(&a, &p));
    let (send, recv) = crypt::server_session_keys(&secret);
    rd.key = Some(recv);
    let head = rd.exact(7).await?;
    let mut r = Reader::new(&head);
    if r.u32().map_err(invalid)? != crypt::MAGIC_SYNC {
        return Err(invalid("server obfuscation handshake failed"));
    }
    let (_supported, _preferred) = (r.u8().map_err(invalid)?, r.u8().map_err(invalid)?);
    let pad = r.u8().map_err(invalid)?;
    rd.exact(pad.into()).await?;
    wr.key = Some(send);
    let mut body = Writer::new();
    body.u32(crypt::MAGIC_SYNC)
        .u8(crypt::METHOD_OBFUSCATION)
        .u8(0);
    wr.raw(body.into_inner()).await?;
    Ok((rd, wr))
}

/// `n` as exactly 96 big-endian bytes (`n` < the 768-bit prime).
fn be96(n: &rsa::BigUint) -> [u8; 96] {
    let b = n.to_bytes_be();
    let mut out = [0u8; 96];
    out[96 - b.len()..].copy_from_slice(&b);
    out
}

/// Incoming connection: detects a plain or obfuscated stream.
/// With `plain_ok` false, unobfuscated streams are refused.
/// A plain eD2K packet stream over any transport (NAT-T streams are TLS-protected already).
pub fn plain(
    rd: impl AsyncRead + Send + Unpin + 'static,
    wr: impl AsyncWrite + Send + Unpin + 'static,
) -> (ConnReader, ConnWriter) {
    (
        ConnReader {
            half: Box::new(rd),
            buf: Vec::new(),
            key: None,
        },
        ConnWriter {
            half: Box::new(wr),
            key: None,
        },
    )
}

pub async fn accept(
    stream: TcpStream,
    own: &Md4Hash,
    plain_ok: bool,
) -> io::Result<(ConnReader, ConnWriter)> {
    stream.set_nodelay(true)?;
    let (r, w) = stream.into_split();
    accept_io(r, w, own, plain_ok).await
}

/// The answering side of a stream: plain, or the obfuscation handshake if the peer starts one.
pub async fn accept_io(
    r: impl AsyncRead + Send + Unpin + 'static,
    w: impl AsyncWrite + Send + Unpin + 'static,
    own: &Md4Hash,
    plain_ok: bool,
) -> io::Result<(ConnReader, ConnWriter)> {
    let (mut rd, mut wr) = plain(r, w);
    let first = rd.exact(1).await?;
    if crypt::is_protocol_marker(first[0]) {
        if !plain_ok {
            return Err(invalid("plain connection refused: obfuscation is required"));
        }
        rd.buf = first;
        return Ok((rd, wr));
    }
    let random = u32::from_le_bytes(rd.exact(4).await?.try_into().expect("4 bytes"));
    let (send, recv) = crypt::responder_keys(own, random);
    rd.key = Some(recv);
    let head = rd.exact(7).await?;
    let mut r = Reader::new(&head);
    if r.u32().map_err(invalid)? != crypt::MAGIC_SYNC {
        return Err(invalid("not an eD2K stream"));
    }
    r.skip(2).map_err(invalid)?; // supported + preferred method
    let pad = r.u8().map_err(invalid)?;
    rd.exact(pad.into()).await?;
    wr.key = Some(send);
    let mut resp = Writer::new();
    resp.u32(crypt::MAGIC_SYNC)
        .u8(crypt::METHOD_OBFUSCATION)
        .u8(0);
    wr.raw(resp.into_inner()).await?;
    Ok((rd, wr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_peer_that_stops_reading_is_dropped() {
        let (ours, _theirs) = tokio::io::duplex(16);
        let mut wr = ConnWriter {
            half: Box::new(ours),
            key: None,
        };
        let err = wr.raw(vec![0; 100]).await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    }
    use openmule_proto::opcodes::proto;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn obfuscated_and_plain_roundtrip() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let own = Md4Hash::digest(b"server side");
        let srv = tokio::spawn(async move {
            for _ in 0..2 {
                let (s, _) = l.accept().await.unwrap();
                let (mut r, mut w) = accept(s, &own, true).await.unwrap();
                let p = r.recv().await.unwrap();
                w.send(&p).await.unwrap();
            }
        });
        for target in [Some(own), None] {
            let s = TcpStream::connect(addr).await.unwrap();
            let (mut r, mut w) = connect(s, target.as_ref()).await.unwrap();
            let p = Packet::new(proto::EDONKEY, 0x42, b"payload".to_vec());
            w.send(&p).await.unwrap();
            assert_eq!(r.recv().await.unwrap(), p);
        }
        srv.await.unwrap();
    }

    #[tokio::test]
    async fn plain_streams_can_be_refused() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let own = Md4Hash::digest(b"strict side");
        let srv = tokio::spawn(async move {
            let mut ok = Vec::new();
            for _ in 0..2 {
                let (s, _) = l.accept().await.unwrap();
                ok.push(accept(s, &own, false).await.is_ok());
            }
            ok
        });
        for target in [Some(own), None] {
            let s = TcpStream::connect(addr).await.unwrap();
            let (_r, mut w) = connect(s, target.as_ref()).await.unwrap();
            let _ = w.send(&Packet::new(proto::EDONKEY, 0x42, vec![1])).await;
        }
        assert_eq!(srv.await.unwrap(), [true, false]);
    }

    /// A minimal server side of the DH handshake, as eMule servers run it.
    #[tokio::test]
    async fn server_obfuscation_roundtrip() {
        use rsa::BigUint;
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut head = [0u8; 98];
            s.read_exact(&mut head).await.unwrap();
            assert!(!crypt::is_protocol_marker(head[0]));
            let mut pad = vec![0; head[97].into()];
            s.read_exact(&mut pad).await.unwrap();
            let p = BigUint::from_bytes_be(&crypt::DH768_P);
            let b = BigUint::from(0x1234_5678_9abc_def0_u64);
            let secret = be96(&BigUint::from_bytes_be(&head[1..97]).modpow(&b, &p));
            let (mut send, mut recv) = crypt::server_session_keys(&secret);
            std::mem::swap(&mut send, &mut recv); // the server side
            let mut out = be96(&BigUint::from(2u8).modpow(&b, &p)).to_vec();
            let mut body = Writer::new();
            body.u32(crypt::MAGIC_SYNC).u8(0).u8(0).u8(2).bytes(&[7, 7]);
            let mut body = body.into_inner();
            send.apply(&mut body);
            out.extend(body);
            s.write_all(&out).await.unwrap();
            let mut reply = [0u8; 6];
            s.read_exact(&mut reply).await.unwrap();
            recv.apply(&mut reply);
            assert_eq!(reply[..4], crypt::MAGIC_SYNC.to_le_bytes());
            let mut rd = ConnReader {
                half: Box::new(s.into_split().0),
                buf: Vec::new(),
                key: Some(recv),
            };
            rd.recv().await.unwrap()
        });
        let (_r, mut w) = connect_server(TcpStream::connect(addr).await.unwrap())
            .await
            .unwrap();
        let p = Packet::new(proto::EDONKEY, 0x01, b"login".to_vec());
        w.send(&p).await.unwrap();
        assert_eq!(srv.await.unwrap(), p);
    }
}
