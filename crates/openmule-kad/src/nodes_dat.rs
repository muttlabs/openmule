//! `nodes.dat`: saved Kad contacts used to bootstrap.
//!
//! ```text
//! v0:  u32 count, count * (id u128, ip u32, udp u16, tcp u16, type u8)
//! v1+: u32 0, u32 version, u32 count, count * (id, ip, udp, tcp, kad_version u8,
//!      [v2+: udp_key u32, udp_key_ip u32, verified u8])
//! v3:  u32 0, u32 3, u32 edition, then as v2; edition 1 = bootstrap file:
//!      u32 count,
//!      count * (id, ip, udp, tcp, kad_version u8)   (exactly 25 bytes each)
//! ```
//! IPs are stored as host-order u32 (little-endian on disk), unlike server.met.

use std::net::Ipv4Addr;

use openmule_proto::io::{Reader, Writer};

use crate::{Error, KadId, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub id: KadId,
    pub ip: Ipv4Addr,
    pub udp_port: u16,
    pub tcp_port: u16,
    /// Kad protocol version of the contact (0 when unknown, v0 files).
    pub version: u8,
    /// Obfuscation key we got from this contact, valid only for `udp_key_ip`.
    pub udp_key: Option<(u32, Ipv4Addr)>,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodesDat {
    /// File format version (0..=3).
    pub version: u32,
    /// A bootstrap-only file: contacts are seeds, not part of a routing table.
    pub bootstrap: bool,
    pub contacts: Vec<Contact>,
}

fn base(r: &mut Reader<'_>) -> Result<(KadId, Ipv4Addr, u16, u16)> {
    Ok((
        KadId::read(r)?,
        Ipv4Addr::from(r.u32()?),
        r.u16()?,
        r.u16()?,
    ))
}

pub fn parse(data: &[u8]) -> Result<NodesDat> {
    let mut r = Reader::new(data);
    let mut count = r.u32()?;
    let mut version = 0;
    let mut bootstrap = false;
    if count == 0 {
        version = r.u32()?;
        if !(1..=3).contains(&version) {
            return Err(Error::Invalid("unknown nodes.dat version"));
        }
        if version == 3 {
            bootstrap = r.u32()? == 1; // v3 always carries an "edition" field
        }
        count = r.u32()?;
    }
    let rec = match version {
        0 | 1 => 25,
        _ if bootstrap => 25,
        _ => 34,
    };
    if count as usize > r.remaining() / rec {
        return Err(Error::Invalid("contact count exceeds data"));
    }
    let mut contacts = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (id, ip, udp_port, tcp_port) = base(&mut r)?;
        let mut c = Contact {
            id,
            ip,
            udp_port,
            tcp_port,
            version: 0,
            udp_key: None,
            verified: false,
        };
        if version == 0 {
            let kind = r.u8()?;
            if kind >= 4 {
                continue; // eMule drops contacts of type >= 4
            }
        } else {
            c.version = r.u8()?;
        }
        if version >= 2 && !bootstrap {
            let (key, key_ip) = (r.u32()?, Ipv4Addr::from(r.u32()?));
            c.udp_key = (key != 0 && !key_ip.is_unspecified()).then_some((key, key_ip));
            c.verified = r.u8()? != 0;
        }
        contacts.push(c);
    }
    Ok(NodesDat {
        version,
        bootstrap,
        contacts,
    })
}

/// Writes the current (v2) format, as eMule 0.49b+ does.
pub fn serialize(contacts: &[Contact]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(0).u32(2).u32(contacts.len() as u32);
    for c in contacts {
        c.id.write(&mut w);
        let (key, key_ip) = c.udp_key.unwrap_or((0, Ipv4Addr::UNSPECIFIED));
        w.u32(c.ip.into())
            .u16(c.udp_port)
            .u16(c.tcp_port)
            .u8(c.version)
            .u32(key)
            .u32(key_ip.into())
            .u8(c.verified.into());
    }
    w.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact(n: u8) -> Contact {
        Contact {
            id: KadId(u128::from(n) << 100),
            ip: Ipv4Addr::new(80, 1, 2, n),
            udp_port: 4672,
            tcp_port: 4662,
            version: 9,
            udp_key: Some((0xDEADBEEF, Ipv4Addr::new(1, 1, 1, 1))),
            verified: true,
        }
    }

    #[test]
    fn v2_roundtrip() {
        let cs = vec![contact(1), contact(2)];
        let bytes = serialize(&cs);
        assert_eq!(bytes.len(), 12 + 2 * 34);
        let n = parse(&bytes).unwrap();
        assert_eq!((n.version, n.bootstrap), (2, false));
        assert_eq!(n.contacts, cs);
    }

    #[test]
    fn v0_and_bootstrap() {
        let mut w = Writer::new();
        w.u32(2);
        for kind in [1u8, 4] {
            KadId(7).write(&mut w);
            w.u32(0x01020304).u16(1).u16(2).u8(kind);
        }
        let n = parse(&w.buf).unwrap();
        assert_eq!(n.contacts.len(), 1, "type 4 contact dropped");
        assert_eq!(n.contacts[0].ip, Ipv4Addr::new(1, 2, 3, 4));

        let mut w = Writer::new();
        w.u32(0).u32(3).u32(1).u32(1);
        KadId(9).write(&mut w);
        w.u32(5).u16(1).u16(2).u8(8);
        let n = parse(&w.buf).unwrap();
        assert!(n.bootstrap);
        assert_eq!(n.contacts[0].version, 8);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&[0, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(parse(&[0xFF, 0xFF, 0, 0]).is_err());
    }
}
