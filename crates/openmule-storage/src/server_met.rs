//! `server.met`: the known eD2K server list.
//!
//! ```text
//! u8   version (0xE0; 0x0E accepted)
//! u32  server count
//! per server: u8[4] IPv4 (network order), u16 port, u32 tag count, tags (file form)
//! ```

use std::net::Ipv4Addr;

use openmule_proto::Writer;
use openmule_proto::io::Reader;
use openmule_proto::opcodes::st;
use openmule_proto::tag::{self, Form, Tag};

use crate::{Error, Result};

pub const VERSION: u8 = 0xE0;
const VERSION_OLD: u8 = 0x0E;

#[derive(Debug, Clone, PartialEq)]
pub struct ServerEntry {
    pub ip: Ipv4Addr,
    pub port: u16,
    /// Name, description, user/file counts, UDP flags, obfuscation ports, ...
    pub tags: Vec<Tag>,
}

impl ServerEntry {
    fn tag(&self, id: u8) -> Option<&Tag> {
        self.tags.iter().find(|t| t.id_of() == Some(id))
    }
    pub fn name(&self) -> Option<&str> {
        self.tag(st::SERVERNAME).and_then(Tag::as_str)
    }
    pub fn description(&self) -> Option<&str> {
        self.tag(st::DESCRIPTION).and_then(Tag::as_str)
    }
    /// Dynamic-IP servers store their host name here; `ip` is then 0.0.0.0.
    pub fn dyn_ip(&self) -> Option<&str> {
        self.tag(st::DYNIP).and_then(Tag::as_str)
    }
    pub fn fail_count(&self) -> u64 {
        self.tag(st::FAIL).and_then(Tag::as_u64).unwrap_or(0)
    }
    /// A numeric tag (UDP flags, obfuscation ports, ...), 0 when absent.
    pub fn number(&self, id: u8) -> u64 {
        self.tag(id).and_then(Tag::as_u64).unwrap_or(0)
    }
    /// Sets a numeric tag; 0 removes it.
    pub fn set_number(&mut self, id: u8, v: u32) {
        self.tags.retain(|t| t.id_of() != Some(id));
        if v != 0 {
            self.tags
                .push(Tag::id(id, openmule_proto::tag::TagValue::U32(v)));
        }
    }
}

pub fn parse(data: &[u8]) -> Result<Vec<ServerEntry>> {
    let mut r = Reader::new(data);
    let v = r.u8()?;
    if v != VERSION && v != VERSION_OLD {
        return Err(Error::Unsupported(v));
    }
    let n = r.u32()? as usize;
    if n > r.remaining() / 10 {
        return Err(Error::Invalid("server count exceeds data"));
    }
    (0..n)
        .map(|_| {
            Ok(ServerEntry {
                ip: Ipv4Addr::from(r.array::<4>()?),
                port: r.u16()?,
                tags: tag::read_list_u32(&mut r)?,
            })
        })
        .collect()
}

pub fn serialize(servers: &[ServerEntry]) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    w.u8(VERSION).u32(servers.len() as u32);
    for s in servers {
        w.bytes(&s.ip.octets()).u16(s.port);
        tag::write_list_u32(&mut w, &s.tags, Form::File)?;
    }
    Ok(w.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openmule_proto::tag::TagValue;

    #[test]
    fn roundtrip() {
        let servers = vec![ServerEntry {
            ip: Ipv4Addr::new(91, 208, 184, 143),
            port: 4232,
            tags: vec![
                Tag::id(st::SERVERNAME, TagValue::Str("Example Server".into())),
                Tag::id(st::FAIL, TagValue::U32(2)),
            ],
        }];
        let bytes = serialize(&servers).unwrap();
        assert_eq!(&bytes[..9], [0xE0, 1, 0, 0, 0, 91, 208, 184, 143]);
        let back = parse(&bytes).unwrap();
        assert_eq!(back, servers);
        assert_eq!(back[0].name(), Some("Example Server"));
        assert_eq!(back[0].fail_count(), 2);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&[0x42]).is_err());
        assert!(parse(&[0xE0, 0xFF, 0xFF, 0xFF, 0xFF]).is_err());
        assert!(parse(&[0xE0, 1, 0, 0, 0, 1, 2, 3]).is_err());
    }
}
