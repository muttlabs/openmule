//! Packet framing.
//!
//! TCP: `proto u8 | size u32 (opcode + payload) | opcode u8 | payload`.
//! UDP: `proto u8 | opcode u8 | payload` (one datagram per packet).
//! `PACKED` / `KADEMLIA_PACKED` payloads are zlib streams that inflate to the
//! payload of the matching uncompressed protocol.

use std::io::Read;

use flate2::Compression;
use flate2::read::{ZlibDecoder, ZlibEncoder};

use crate::opcodes::proto;
use crate::{Error, Result};

/// Upper bound for one packet, matching eMule's receive buffer.
pub const MAX_PACKET_SIZE: usize = 2_000_000;
const TCP_HEADER: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub proto: u8,
    pub opcode: u8,
    pub payload: Vec<u8>,
}

fn known_tcp_proto(p: u8) -> bool {
    matches!(p, proto::EDONKEY | proto::EMULE | proto::PACKED)
}

impl Packet {
    pub fn new(proto: u8, opcode: u8, payload: Vec<u8>) -> Self {
        Self {
            proto,
            opcode,
            payload,
        }
    }

    pub fn encode_tcp(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(TCP_HEADER + self.payload.len());
        out.push(self.proto);
        out.extend_from_slice(&(self.payload.len() as u32 + 1).to_le_bytes());
        out.push(self.opcode);
        out.extend_from_slice(&self.payload);
        out
    }

    /// Decodes one TCP packet from the front of `buf`.
    /// Returns `Ok(None)` when more bytes are needed, else the packet and the
    /// number of bytes consumed.
    pub fn decode_tcp(buf: &[u8]) -> Result<Option<(Packet, usize)>> {
        if buf.len() < TCP_HEADER {
            return Ok(None);
        }
        if !known_tcp_proto(buf[0]) {
            return Err(Error::Unsupported(buf[0]));
        }
        let size = u32::from_le_bytes(buf[1..5].try_into().expect("4 bytes")) as usize;
        if size == 0 {
            return Err(Error::Invalid("zero-length packet"));
        }
        if size > MAX_PACKET_SIZE {
            return Err(Error::TooLarge(size));
        }
        let total = 5 + size;
        if buf.len() < total {
            return Ok(None);
        }
        Ok(Some((
            Packet::new(buf[0], buf[5], buf[TCP_HEADER..total].to_vec()),
            total,
        )))
    }

    pub fn encode_udp(&self) -> Vec<u8> {
        [&[self.proto, self.opcode][..], &self.payload].concat()
    }

    pub fn decode_udp(dgram: &[u8]) -> Result<Packet> {
        match dgram {
            [p, op, rest @ ..] => Ok(Packet::new(*p, *op, rest.to_vec())),
            _ => Err(Error::Eof {
                needed: 2 - dgram.len(),
            }),
        }
    }

    /// Inflates a packed packet in place; a no-op for other protocols.
    pub fn unpack(mut self) -> Result<Self> {
        let target = match self.proto {
            proto::PACKED => proto::EMULE,
            proto::KADEMLIA_PACKED => proto::KADEMLIA,
            _ => return Ok(self),
        };
        let mut out = Vec::new();
        // Bounded read: a decompression bomb stops at MAX_PACKET_SIZE + 1.
        ZlibDecoder::new(&self.payload[..])
            .take(MAX_PACKET_SIZE as u64 + 1)
            .read_to_end(&mut out)
            .map_err(|_| Error::Invalid("bad zlib stream"))?;
        if out.len() > MAX_PACKET_SIZE {
            return Err(Error::TooLarge(out.len()));
        }
        self.proto = target;
        self.payload = out;
        Ok(self)
    }

    /// Compresses an eMule/Kad packet when that makes it smaller (as eMule does).
    pub fn pack(self) -> Self {
        let target = match self.proto {
            proto::EMULE => proto::PACKED,
            proto::KADEMLIA => proto::KADEMLIA_PACKED,
            _ => return self,
        };
        let mut z = Vec::new();
        ZlibEncoder::new(&self.payload[..], Compression::best())
            .read_to_end(&mut z)
            .expect("in-memory compression cannot fail");
        if z.len() < self.payload.len() {
            Packet::new(target, self.opcode, z)
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tcp_roundtrip_and_partial() {
        let p = Packet::new(proto::EDONKEY, 0x01, vec![1, 2, 3]);
        let bytes = p.encode_tcp();
        assert_eq!(bytes, [0xE3, 4, 0, 0, 0, 0x01, 1, 2, 3]);
        assert_eq!(Packet::decode_tcp(&bytes[..5]).unwrap(), None);
        assert_eq!(Packet::decode_tcp(&bytes[..8]).unwrap(), None);
        let mut two = bytes.clone();
        two.extend_from_slice(&bytes);
        let (q, n) = Packet::decode_tcp(&two).unwrap().unwrap();
        assert_eq!((q, n), (p, 9));
    }

    #[test]
    fn tcp_rejects_bad_headers() {
        assert_eq!(
            Packet::decode_tcp(&[0x42, 1, 0, 0, 0, 0]),
            Err(Error::Unsupported(0x42))
        );
        assert!(Packet::decode_tcp(&[0xE3, 0xFF, 0xFF, 0xFF, 0x7F, 0]).is_err());
        assert!(Packet::decode_tcp(&[0xE3, 0, 0, 0, 0, 0]).is_err());
    }

    #[test]
    fn pack_unpack() {
        let p = Packet::new(proto::EMULE, 0x40, vec![0; 4096]);
        let packed = p.clone().pack();
        assert_eq!(packed.proto, proto::PACKED);
        assert!(packed.payload.len() < 100);
        assert_eq!(packed.unpack().unwrap(), p);
        // Incompressible payloads stay as they are.
        let tiny = Packet::new(proto::EMULE, 1, vec![7]);
        assert_eq!(tiny.clone().pack(), tiny);
        assert!(
            Packet::new(proto::PACKED, 1, vec![1, 2, 3])
                .unpack()
                .is_err()
        );
    }

    #[test]
    fn udp_roundtrip() {
        let p = Packet::new(proto::KADEMLIA, 0x60, vec![]);
        assert_eq!(Packet::decode_udp(&p.encode_udp()).unwrap(), p);
        assert!(Packet::decode_udp(&[0xE4]).is_err());
    }
}
