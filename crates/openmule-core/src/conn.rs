//! Framed eD2K TCP connections with the optional obfuscation layer.

use std::io;

use openmule_proto::Md4Hash;
use openmule_proto::crypt::{self, Rc4};
use openmule_proto::io::{Reader, Writer};
use openmule_proto::packet::Packet;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

use crate::util::{random_bytes, random_u32};

pub struct ConnReader {
    half: OwnedReadHalf,
    buf: Vec<u8>,
    key: Option<Rc4>,
}

pub struct ConnWriter {
    half: OwnedWriteHalf,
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
        self.half.write_all(&data).await
    }
}

/// Outgoing connection. With `target` (the peer's user hash) the stream is obfuscated.
pub async fn connect(
    stream: TcpStream,
    target: Option<&Md4Hash>,
) -> io::Result<(ConnReader, ConnWriter)> {
    stream.set_nodelay(true)?;
    let (r, w) = stream.into_split();
    let mut rd = ConnReader {
        half: r,
        buf: Vec::new(),
        key: None,
    };
    let mut wr = ConnWriter { half: w, key: None };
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

/// Incoming connection: detects a plain or obfuscated stream.
pub async fn accept(stream: TcpStream, own: &Md4Hash) -> io::Result<(ConnReader, ConnWriter)> {
    stream.set_nodelay(true)?;
    let (r, w) = stream.into_split();
    let mut rd = ConnReader {
        half: r,
        buf: Vec::new(),
        key: None,
    };
    let mut wr = ConnWriter { half: w, key: None };
    let first = rd.exact(1).await?;
    if crypt::is_protocol_marker(first[0]) {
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
                let (mut r, mut w) = accept(s, &own).await.unwrap();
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
}
