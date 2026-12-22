//! `known.met`: every file the client has hashed (shared or downloaded), with
//! statistics; lets eMule skip rehashing unchanged files.
//!
//! ```text
//! u8   header (0x0E, or 0x0F = may contain 64-bit tags)
//! u32  record count
//! per record: u32 mtime (UTC), hash set (u8[16] hash, u16 n, n * u8[16]), u32 tag count, tags
//! ```
//! AICH hash sets are stored separately in `known2_64.met` (not handled here).

use openmule_proto::io::Reader;
use openmule_proto::opcodes::ft;
use openmule_proto::tag::{self, Form, Tag, TagValue};
use openmule_proto::{Md4Hash, Writer};

use crate::{Error, Result, read_hashset, write_hashset};

pub const HEADER: u8 = 0x0E;
pub const HEADER_I64TAGS: u8 = 0x0F;

#[derive(Debug, Clone, PartialEq)]
pub struct KnownFile {
    pub mtime: u32,
    pub hash: Md4Hash,
    pub part_hashes: Vec<Md4Hash>,
    pub tags: Vec<Tag>,
}

impl KnownFile {
    fn tag(&self, id: u8) -> Option<&Tag> {
        self.tags.iter().find(|t| t.id_of() == Some(id))
    }
    pub fn name(&self) -> Option<&str> {
        self.tag(ft::FILENAME).and_then(Tag::as_str)
    }
    /// File size; old files split it into `FILESIZE` + `FILESIZE_HI`.
    pub fn size(&self) -> Option<u64> {
        let lo = self.tag(ft::FILESIZE)?.as_u64()?;
        let hi = self.tag(ft::FILESIZE_HI).and_then(Tag::as_u64).unwrap_or(0);
        Some(hi << 32 | lo)
    }
    /// All-time uploaded bytes (`ATTRANSFERRED` + `ATTRANSFERREDHI`).
    pub fn all_time_uploaded(&self) -> u64 {
        let lo = self
            .tag(ft::ATTRANSFERRED)
            .and_then(Tag::as_u64)
            .unwrap_or(0);
        let hi = self
            .tag(ft::ATTRANSFERREDHI)
            .and_then(Tag::as_u64)
            .unwrap_or(0);
        hi << 32 | lo
    }

    pub fn set_all_time_uploaded(&mut self, bytes: u64) {
        self.tags
            .retain(|t| !matches!(t.id_of(), Some(ft::ATTRANSFERRED | ft::ATTRANSFERREDHI)));
        for (id, v) in [
            (ft::ATTRANSFERRED, bytes as u32),
            (ft::ATTRANSFERREDHI, (bytes >> 32) as u32),
        ] {
            self.tags.push(Tag::id(id, TagValue::U32(v)));
        }
    }
}

pub fn parse(data: &[u8]) -> Result<Vec<KnownFile>> {
    let mut r = Reader::new(data);
    let h = r.u8()?;
    if h != HEADER && h != HEADER_I64TAGS {
        return Err(Error::Unsupported(h));
    }
    let n = r.u32()? as usize;
    if n > r.remaining() / 26 {
        return Err(Error::Invalid("record count exceeds data"));
    }
    (0..n)
        .map(|_| {
            let mtime = r.u32()?;
            let (hash, part_hashes) = read_hashset(&mut r)?;
            Ok(KnownFile {
                mtime,
                hash,
                part_hashes,
                tags: tag::read_list_u32(&mut r)?,
            })
        })
        .collect()
}

pub fn serialize(files: &[KnownFile]) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    w.u8(HEADER_I64TAGS).u32(files.len() as u32);
    for f in files {
        w.u32(f.mtime);
        write_hashset(&mut w, &f.hash, &f.part_hashes);
        tag::write_list_u32(&mut w, &f.tags, Form::File)?;
    }
    Ok(w.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openmule_proto::tag::TagValue;

    #[test]
    fn roundtrip_and_accessors() {
        let f = KnownFile {
            mtime: 1_700_000_000,
            hash: Md4Hash::digest(b"file"),
            part_hashes: vec![Md4Hash::digest(b"a"), Md4Hash::digest(b"b")],
            tags: vec![
                Tag::id(ft::FILENAME, TagValue::Str("movie.mkv".into())),
                Tag::id(ft::FILESIZE, TagValue::U64(5 << 32 | 7)),
                Tag::id(ft::ATTRANSFERRED, TagValue::U32(10)),
                Tag::id(ft::ATTRANSFERREDHI, TagValue::U32(1)),
            ],
        };
        let back = parse(&serialize(std::slice::from_ref(&f)).unwrap()).unwrap();
        assert_eq!(back, [f]);
        assert_eq!(back[0].name(), Some("movie.mkv"));
        assert_eq!(back[0].size(), Some(5 << 32 | 7));
        assert_eq!(back[0].all_time_uploaded(), 1 << 32 | 10);
    }

    #[test]
    fn rejects_truncated() {
        let f = KnownFile {
            mtime: 1,
            hash: Md4Hash::default(),
            part_hashes: vec![],
            tags: vec![],
        };
        let bytes = serialize(&[f]).unwrap();
        assert!(parse(&bytes[..bytes.len() - 1]).is_err());
    }
}
