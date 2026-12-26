//! `emfriends.met`: the friends list.
//!
//! ```text
//! u8  header (0x0E)
//! u32 count
//! per record: u8[16] user hash, u32 IP, u16 port, u32 last_seen, u32 last_chatted,
//!             tag list (0x01 name; 0x02 friend slot in aMule, Kad ID in eMule)
//! ```

use std::net::Ipv4Addr;

use openmule_proto::io::Reader;
use openmule_proto::tag::{self, Form, Tag, TagValue};
use openmule_proto::{Md4Hash, Writer};

use crate::{Error, Result};

const HEADER: u8 = 0x0E;
const NAME: u8 = 0x01;
const SLOT: u8 = 0x02;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    pub user_hash: Md4Hash,
    /// Where they were last seen; unspecified and 0 if unknown.
    pub ip: Ipv4Addr,
    pub port: u16,
    pub last_seen: u32,
    pub last_chatted: u32,
    pub name: String,
    /// They always get the next upload slot.
    pub slot: bool,
}

pub fn parse(data: &[u8]) -> Result<Vec<Friend>> {
    let mut r = Reader::new(data);
    match r.u8()? {
        HEADER => {}
        v => return Err(Error::Unsupported(v)),
    }
    let n = r.u32()? as usize;
    if n > r.remaining() / 34 {
        return Err(Error::Invalid("record count exceeds data"));
    }
    (0..n)
        .map(|_| {
            let user_hash = Md4Hash(r.array()?);
            let ip = Ipv4Addr::from(r.array::<4>()?);
            let (port, last_seen, last_chatted) = (r.u16()?, r.u32()?, r.u32()?);
            let tags = tag::read_list_u32(&mut r)?;
            // The name comes twice: with a byte-order mark and, for old versions, without.
            let name = tags.iter().find(|t| t.id_of() == Some(NAME));
            Ok(Friend {
                user_hash,
                ip,
                port,
                last_seen,
                last_chatted,
                name: name.and_then(Tag::as_str).unwrap_or_default().to_owned(),
                slot: (tags.iter())
                    .any(|t| t.id_of() == Some(SLOT) && t.as_u64().is_some_and(|v| v != 0)),
            })
        })
        .collect()
}

pub fn serialize(friends: &[Friend]) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    w.u8(HEADER).u32(friends.len() as u32);
    for f in friends {
        w.bytes(&f.user_hash.0)
            .bytes(&f.ip.octets())
            .u16(f.port)
            .u32(f.last_seen)
            .u32(f.last_chatted);
        let mut tags = vec![Tag::id(NAME, TagValue::Str(f.name.clone()))];
        if f.slot {
            tags.push(Tag::id(SLOT, TagValue::U8(1)));
        }
        tag::write_list_u32(&mut w, &tags, Form::File)?;
    }
    Ok(w.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let f = |n: u8, slot| Friend {
            user_hash: Md4Hash([n; 16]),
            ip: Ipv4Addr::new(203, 0, 113, n),
            port: 4662,
            last_seen: 1,
            last_chatted: 2,
            name: "Zoë".into(),
            slot,
        };
        let list = [f(1, true), f(2, false)];
        let data = serialize(&list).unwrap();
        assert_eq!(parse(&data).unwrap(), list);
        assert!(parse(&data[..data.len() - 1]).is_err());
        assert!(parse(&[HEADER, 255, 255, 255, 255]).is_err());
    }

    /// As eMule writes it: the name twice, and a Kad ID under the friend slot's tag.
    #[test]
    fn reads_emules_own() {
        let mut d = vec![HEADER, 1, 0, 0, 0];
        d.extend([7; 16]);
        d.extend([1, 2, 3, 4, 0x36, 0x12, 9, 0, 0, 0, 8, 0, 0, 0, 3, 0, 0, 0]);
        d.extend(b"\x02\x01\x00\x01\x06\x00\xEF\xBB\xBFBob");
        d.extend(b"\x02\x01\x00\x01\x03\x00Bob");
        d.extend(b"\x01\x01\x00\x02");
        d.extend([5; 16]);
        let f = &parse(&d).unwrap()[0];
        assert_eq!((f.name.as_str(), f.port, f.slot), ("Bob", 4662, false));
        assert_eq!(f.ip, Ipv4Addr::new(1, 2, 3, 4));
    }
}
