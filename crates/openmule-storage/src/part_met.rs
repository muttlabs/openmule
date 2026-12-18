//! `NNN.part.met`: metadata of an unfinished download (the data lives in `NNN.part`).
//!
//! ```text
//! u8   version (0xE0 normal, 0xE2 large file > 4 GB)
//! u32  mtime, hash set (u8[16] hash, u16 n, n * u8[16]), u32 tag count, tags
//! ```
//! Missing ranges are stored as pairs of tags named `"\x09<k>"` (gap start,
//! first missing byte) and `"\x0A<k>"` (gap end, first byte *not* missing).
//! The legacy eDonkey layouts (0xE1 and "new old style") are not supported.

use std::ops::Range;

use openmule_proto::io::Reader;
use openmule_proto::opcodes::ft;
use openmule_proto::tag::{self, Form, Tag, TagName, TagValue};
use openmule_proto::{Md4Hash, Writer};

use crate::{Error, Result, read_hashset, write_hashset};

pub const VERSION: u8 = 0xE0;
pub const VERSION_LARGEFILE: u8 = 0xE2;

#[derive(Debug, Clone, PartialEq)]
pub struct PartMet {
    pub version: u8,
    pub mtime: u32,
    pub hash: Md4Hash,
    pub part_hashes: Vec<Md4Hash>,
    /// All tags except gap tags (name, size, priority, statistics, AICH, ...).
    pub tags: Vec<Tag>,
    /// Missing byte ranges, sorted, half-open.
    pub gaps: Vec<Range<u64>>,
}

impl PartMet {
    fn tag(&self, id: u8) -> Option<&Tag> {
        self.tags.iter().find(|t| t.id_of() == Some(id))
    }
    pub fn name(&self) -> Option<&str> {
        self.tag(ft::FILENAME).and_then(Tag::as_str)
    }
    pub fn size(&self) -> Option<u64> {
        self.tag(ft::FILESIZE).and_then(Tag::as_u64)
    }
    pub fn missing_bytes(&self) -> u64 {
        self.gaps.iter().map(|g| g.end - g.start).sum()
    }
}

fn gap_key(t: &Tag) -> Option<(u8, u32)> {
    let TagName::Str(n) = &t.name else {
        return None;
    };
    let (&kind, digits) = n.split_first()?;
    if kind != ft::GAPSTART && kind != ft::GAPEND {
        return None;
    }
    Some((kind, std::str::from_utf8(digits).ok()?.parse().ok()?))
}

pub fn parse(data: &[u8]) -> Result<PartMet> {
    let mut r = Reader::new(data);
    let version = r.u8()?;
    if version != VERSION && version != VERSION_LARGEFILE {
        return Err(Error::Unsupported(version));
    }
    let mtime = r.u32()?;
    let (hash, part_hashes) = read_hashset(&mut r)?;
    let mut tags = Vec::new();
    let mut gaps = std::collections::BTreeMap::<u32, (Option<u64>, Option<u64>)>::new();
    for t in tag::read_list_u32(&mut r)? {
        match (gap_key(&t), t.as_u64()) {
            (Some((kind, k)), Some(v)) => {
                let e = gaps.entry(k).or_default();
                if kind == ft::GAPSTART {
                    e.0 = Some(v)
                } else {
                    e.1 = Some(v)
                }
            }
            _ => tags.push(t),
        }
    }
    let mut gaps: Vec<Range<u64>> = gaps
        .into_values()
        .map(|g| match g {
            (Some(s), Some(e)) if s < e => Ok(s..e),
            _ => Err(Error::Invalid("incomplete or inverted gap")),
        })
        .collect::<Result<_>>()?;
    gaps.sort_by_key(|g| g.start);
    Ok(PartMet {
        version,
        mtime,
        hash,
        part_hashes,
        tags,
        gaps,
    })
}

pub fn serialize(p: &PartMet) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    w.u8(p.version).u32(p.mtime);
    write_hashset(&mut w, &p.hash, &p.part_hashes);
    let gap_tag = |kind: u8, k: usize, v: u64| {
        let name = [&[kind][..], k.to_string().as_bytes()].concat();
        Tag::new(TagName::Str(name), TagValue::U64(v))
    };
    let mut all = p.tags.clone();
    for (k, g) in p.gaps.iter().enumerate() {
        all.push(gap_tag(ft::GAPSTART, k, g.start));
        all.push(gap_tag(ft::GAPEND, k, g.end));
    }
    tag::write_list_u32(&mut w, &all, Form::File)?;
    Ok(w.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_gaps() {
        let p = PartMet {
            version: VERSION,
            mtime: 42,
            hash: Md4Hash::digest(b"x"),
            part_hashes: vec![],
            tags: vec![
                Tag::id(ft::FILENAME, TagValue::Str("ubuntu.iso".into())),
                Tag::id(ft::FILESIZE, TagValue::U32(1000)),
            ],
            gaps: vec![0..100, 500..1000],
        };
        let back = parse(&serialize(&p).unwrap()).unwrap();
        assert_eq!(back.gaps, p.gaps);
        assert_eq!(back.name(), Some("ubuntu.iso"));
        assert_eq!(back.size(), Some(1000));
        assert_eq!(back.missing_bytes(), 600);
    }

    #[test]
    fn rejects_unpaired_gap() {
        let mut w = Writer::new();
        w.u8(VERSION).u32(0);
        write_hashset(&mut w, &Md4Hash::default(), &[]);
        let lone = Tag::new(TagName::Str(b"\x090".to_vec()), TagValue::U32(5));
        tag::write_list_u32(&mut w, &[lone], Form::File).unwrap();
        assert!(parse(&w.into_inner()).is_err());
    }
}
