//! Tagged values ("tags"): the typed key/value records used in packets,
//! met files and Kad.
//!
//! Three encodings exist:
//! - **file form** (met files): `type u8, name_len u16, name, value`; integers
//!   are stored as u32 or u64, strings may carry a UTF-8 BOM.
//! - **wire form** (eD2K packets to modern clients): like file form, but when
//!   the name is a single ID byte the type has bit 0x80 set and the name is one
//!   byte; short strings use the `STR1..STR16` types; integers use the
//!   smallest type.
//! - **Kad form**: `type u8, name_len u16, name, value`, smallest integer type.

use crate::io::{Reader, Writer};
use crate::{Error, Md4Hash, Result};

pub mod ty {
    pub const HASH: u8 = 0x01;
    pub const STRING: u8 = 0x02;
    pub const UINT32: u8 = 0x03;
    pub const FLOAT32: u8 = 0x04;
    pub const BOOL: u8 = 0x05;
    pub const BOOLARRAY: u8 = 0x06;
    pub const BLOB: u8 = 0x07;
    pub const UINT16: u8 = 0x08;
    pub const UINT8: u8 = 0x09;
    pub const BSOB: u8 = 0x0A;
    pub const UINT64: u8 = 0x0B;
    pub const STR1: u8 = 0x11;
    pub const STR16: u8 = 0x20;
}

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TagName {
    /// Single-byte well-known ID (`FT_*`, `ST_*`, `CT_*`, `TAG_*`).
    Id(u8),
    /// Free-form name; part.met gap tags use e.g. `"\x09" "0"`.
    Str(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TagValue {
    Hash(Md4Hash),
    Str(String),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    F32(f32),
    Blob(Vec<u8>),
    Bsob(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub name: TagName,
    pub value: TagValue,
}

/// How a tag is serialized; see the module docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    File,
    Wire,
    Kad,
}

/// Decodes an eD2K string: UTF-8 (with optional BOM), falling back to
/// Latin-1 for legacy ANSI-encoded data.
pub fn decode_str(b: &[u8]) -> String {
    if let Some(rest) = b.strip_prefix(UTF8_BOM) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    match std::str::from_utf8(b) {
        Ok(s) => s.to_owned(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

impl Tag {
    pub fn new(name: TagName, value: TagValue) -> Self {
        Self { name, value }
    }
    pub fn id(id: u8, value: TagValue) -> Self {
        Self::new(TagName::Id(id), value)
    }
    pub fn id_of(&self) -> Option<u8> {
        match self.name {
            TagName::Id(i) => Some(i),
            TagName::Str(_) => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self.value {
            TagValue::U8(v) => Some(v.into()),
            TagValue::U16(v) => Some(v.into()),
            TagValue::U32(v) => Some(v.into()),
            TagValue::U64(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            TagValue::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Reads one tag in file or wire form (both are accepted on input).
    pub fn read_ed2k(r: &mut Reader<'_>) -> Result<Self> {
        let mut t = r.u8()?;
        let name = if t & 0x80 != 0 {
            t &= 0x7F;
            TagName::Id(r.u8()?)
        } else {
            read_name(r)?
        };
        Ok(Self {
            name,
            value: read_value(r, t)?,
        })
    }

    /// Reads one tag in Kad form.
    pub fn read_kad(r: &mut Reader<'_>) -> Result<Self> {
        let t = r.u8()?;
        let name = read_name(r)?;
        Ok(Self {
            name,
            value: read_value(r, t)?,
        })
    }

    pub fn write(&self, w: &mut Writer, form: Form) -> Result<()> {
        // Integers: the file form only knows u32/u64; the others shrink to fit.
        let int = |v: u64| -> (u8, u64) {
            match form {
                Form::File if v <= u32::MAX.into() => (ty::UINT32, v),
                Form::File => (ty::UINT64, v),
                _ if v <= 0xFF => (ty::UINT8, v),
                _ if v <= 0xFFFF => (ty::UINT16, v),
                _ if v <= u32::MAX.into() => (ty::UINT32, v),
                _ => (ty::UINT64, v),
            }
        };
        let str_bytes = |s: &str| -> Vec<u8> {
            if form == Form::File && !s.is_ascii() {
                [UTF8_BOM, s.as_bytes()].concat()
            } else {
                s.as_bytes().to_vec()
            }
        };
        let (t, int_val) = match &self.value {
            TagValue::Hash(_) => (ty::HASH, 0),
            TagValue::Str(s) => {
                let n = s.len();
                if form == Form::Wire && (1..=16).contains(&n) {
                    (ty::STR1 + n as u8 - 1, 0)
                } else {
                    (ty::STRING, 0)
                }
            }
            TagValue::F32(_) => (ty::FLOAT32, 0),
            TagValue::Blob(_) => (ty::BLOB, 0),
            TagValue::Bsob(_) => (ty::BSOB, 0),
            _ => int(self.as_u64().expect("integer variant")),
        };
        match (&self.name, form) {
            (TagName::Id(id), Form::Wire) => {
                w.u8(t | 0x80).u8(*id);
            }
            (TagName::Id(id), _) => {
                w.u8(t).u16(1).u8(*id);
            }
            (TagName::Str(s), _) => {
                w.u8(t).str16(s)?;
            }
        }
        match &self.value {
            TagValue::Hash(h) => {
                w.bytes(&h.0);
            }
            TagValue::Str(s) if t != ty::STRING => {
                w.bytes(s.as_bytes());
            }
            TagValue::Str(s) => {
                w.str16(&str_bytes(s))?;
            }
            TagValue::F32(f) => {
                w.f32(*f);
            }
            TagValue::Blob(b) => {
                let n = u32::try_from(b.len()).map_err(|_| Error::TooLarge(b.len()))?;
                w.u32(n).bytes(b);
            }
            TagValue::Bsob(b) => {
                let n = u8::try_from(b.len()).map_err(|_| Error::TooLarge(b.len()))?;
                w.u8(n).bytes(b);
            }
            _ => match t {
                ty::UINT8 => drop(w.u8(int_val as u8)),
                ty::UINT16 => drop(w.u16(int_val as u16)),
                ty::UINT32 => drop(w.u32(int_val as u32)),
                _ => drop(w.u64(int_val)),
            },
        }
        Ok(())
    }
}

fn read_name(r: &mut Reader<'_>) -> Result<TagName> {
    let n = r.str16()?;
    Ok(match n {
        [id] => TagName::Id(*id),
        _ => TagName::Str(n.to_vec()),
    })
}

fn read_value(r: &mut Reader<'_>, t: u8) -> Result<TagValue> {
    Ok(match t {
        ty::HASH => TagValue::Hash(Md4Hash(r.array()?)),
        ty::STRING => TagValue::Str(decode_str(r.str16()?)),
        ty::UINT32 => TagValue::U32(r.u32()?),
        ty::UINT64 => TagValue::U64(r.u64()?),
        ty::UINT16 => TagValue::U16(r.u16()?),
        ty::UINT8 => TagValue::U8(r.u8()?),
        ty::FLOAT32 => TagValue::F32(r.f32()?),
        ty::BOOL => TagValue::U8(r.u8()?),
        ty::BOOLARRAY => {
            // Length in bits; eMule skips len/8 + 1 bytes.
            let bits = r.u16()? as usize;
            TagValue::Blob(r.bytes(bits / 8 + 1)?.to_vec())
        }
        ty::BLOB => {
            let n = r.u32()? as usize;
            TagValue::Blob(r.bytes(n)?.to_vec())
        }
        ty::BSOB => {
            let n = r.u8()? as usize;
            TagValue::Bsob(r.bytes(n)?.to_vec())
        }
        ty::STR1..=ty::STR16 => TagValue::Str(decode_str(r.bytes((t - ty::STR1 + 1) as usize)?)),
        other => return Err(Error::Unsupported(other)),
    })
}

/// Reads a `u32`-counted tag list (met files, most packets).
pub fn read_list_u32(r: &mut Reader<'_>) -> Result<Vec<Tag>> {
    let n = r.u32()?;
    // Each tag is at least 4 bytes: reject absurd counts before allocating.
    if n as usize > r.remaining() / 4 {
        return Err(Error::Invalid("tag count exceeds data"));
    }
    (0..n).map(|_| Tag::read_ed2k(r)).collect()
}

/// Writes a `u32`-counted tag list.
pub fn write_list_u32(w: &mut Writer, tags: &[Tag], form: Form) -> Result<()> {
    w.u32(tags.len() as u32);
    tags.iter().try_for_each(|t| t.write(w, form))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opcodes::ft;

    fn roundtrip(tag: &Tag, form: Form) -> Tag {
        let mut w = Writer::new();
        tag.write(&mut w, form).unwrap();
        let buf = w.into_inner();
        let mut r = Reader::new(&buf);
        let back = match form {
            Form::Kad => Tag::read_kad(&mut r).unwrap(),
            _ => Tag::read_ed2k(&mut r).unwrap(),
        };
        assert!(r.is_empty());
        back
    }

    #[test]
    fn wire_form_is_compact() {
        let t = Tag::id(ft::FILENAME, TagValue::Str("a.txt".into()));
        let mut w = Writer::new();
        t.write(&mut w, Form::Wire).unwrap();
        assert_eq!(
            w.buf,
            [
                0x80 | (ty::STR1 + 4),
                ft::FILENAME,
                b'a',
                b'.',
                b't',
                b'x',
                b't'
            ]
        );
        assert_eq!(roundtrip(&t, Form::Wire), t);
    }

    #[test]
    fn file_form_matches_emule_layout() {
        let t = Tag::id(ft::FILESIZE, TagValue::U8(5));
        let mut w = Writer::new();
        t.write(&mut w, Form::File).unwrap();
        assert_eq!(w.buf, [ty::UINT32, 1, 0, ft::FILESIZE, 5, 0, 0, 0]);
        assert_eq!(roundtrip(&t, Form::File).as_u64(), Some(5));
    }

    #[test]
    fn utf8_bom_in_files_only() {
        let t = Tag::new(
            TagName::Str(b"\x09\x30".to_vec()),
            TagValue::Str("ñandú".into()),
        );
        assert_eq!(roundtrip(&t, Form::File), t);
        assert_eq!(roundtrip(&t, Form::Kad), t);
        assert_eq!(decode_str(b"caf\xe9"), "café"); // Latin-1 fallback
    }

    #[test]
    fn all_types_roundtrip() {
        for v in [
            TagValue::Hash(Md4Hash::digest(b"x")),
            TagValue::U64(1 << 40),
            TagValue::U32(70_000),
            TagValue::F32(1.5),
            TagValue::Blob(vec![1, 2, 3]),
            TagValue::Bsob(vec![9; 10]),
        ] {
            let t = Tag::id(0x42, v);
            for form in [Form::File, Form::Wire, Form::Kad] {
                assert_eq!(roundtrip(&t, form).value, t.value, "{form:?}");
            }
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(Tag::read_ed2k(&mut Reader::new(&[0x7F, 1, 0, 1])).is_err());
        assert!(read_list_u32(&mut Reader::new(&[0xFF, 0xFF, 0xFF, 0xFF])).is_err());
    }
}
