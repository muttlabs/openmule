//! What is inside a ZIP or RAR file, read from its headers: nothing is unpacked.
//! The files come from strangers, so every size and offset in them is checked.

use std::io::{Error, Read, Result, Seek, SeekFrom};

use serde::Serialize;

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// There are more than fit here.
    pub more: bool,
    /// The names themselves need a password.
    pub encrypted: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Entry {
    pub name: String,
    pub size: u64,
}

const MAX_ENTRIES: usize = 2000;
/// Longest header or directory read into memory.
const MAX_HEADER: u64 = 16 << 20;

fn bad() -> Error {
    Error::other("not a ZIP or RAR file, or damaged")
}

pub fn list<R: Read + Seek>(mut f: R) -> Result<Listing> {
    let mut magic = [0; 8];
    f.read_exact(&mut magic).map_err(|_| bad())?;
    if magic == *b"Rar!\x1a\x07\x01\x00" {
        rar5(f)
    } else if magic.starts_with(b"Rar!\x1a\x07\x00") {
        rar4(f)
    } else {
        zip(f)
    }
}

/// Reads little-endian numbers off the front of a slice.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n).ok_or_else(bad)?;
        self.0 = b;
        Ok(a)
    }
    fn le(&mut self, n: usize) -> Result<u64> {
        let b = self.take(n)?;
        Ok(b.iter().rev().fold(0, |v, x| v << 8 | u64::from(*x)))
    }
    /// RAR5's numbers: seven bits a byte, the top bit says more follow.
    fn vint(&mut self) -> Result<u64> {
        let mut v = 0;
        for i in 0..10 {
            let b = self.le(1)?;
            v |= (b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(bad())
    }
}

fn read_at<R: Read + Seek>(f: &mut R, at: u64, len: u64) -> Result<Vec<u8>> {
    if len > MAX_HEADER {
        return Err(bad());
    }
    f.seek(SeekFrom::Start(at))?;
    let mut v = vec![0; len as usize];
    f.read_exact(&mut v).map_err(|_| bad())?;
    Ok(v)
}

/// UTF-8, or Latin-1 for old tools that wrote something else.
fn text(b: &[u8]) -> String {
    std::str::from_utf8(b).map_or_else(
        |_| b.iter().map(|&c| c as char).collect(),
        ToOwned::to_owned,
    )
}

/// The central directory of a ZIP: a header for each file.
fn directory<R: Read + Seek>(mut f: R) -> Result<Vec<u8>> {
    let len = f.seek(SeekFrom::End(0))?;
    // The end record is last, before a comment of up to 64 KiB.
    let from = len.saturating_sub(22 + 0xffff + 20);
    let tail = read_at(&mut f, from, len - from)?;
    let end = tail
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or_else(bad)?;
    let mut b = Bytes(&tail[end..]);
    b.take(12)?;
    let (mut size, mut at) = (b.le(4)?, b.le(4)?);
    if at == 0xffff_ffff || size == 0xffff_ffff {
        // ZIP64: a locator just before points to the record with the long numbers.
        let loc = end.checked_sub(20).ok_or_else(bad)?;
        let mut b = Bytes(&tail[loc..]);
        if b.take(4)? != b"PK\x06\x07" {
            return Err(bad());
        }
        b.take(4)?;
        let rec = read_at(&mut f, b.le(8)?, 56)?;
        let mut b = Bytes(&rec);
        b.take(40)?;
        (size, at) = (b.le(8)?, b.le(8)?);
    }
    read_at(&mut f, at, size)
}

/// The files of a small ZIP kept in memory (a backup), checked; `max` bytes in all.
pub fn unzip(data: &[u8], max: u64) -> Result<Vec<(String, Vec<u8>)>> {
    let dir = directory(std::io::Cursor::new(data))?;
    let mut b = Bytes(&dir);
    let (mut out, mut left) = (Vec::new(), max);
    while b.0.starts_with(b"PK\x01\x02") {
        b.take(10)?;
        let method = b.le(2)?;
        b.take(4)?;
        let (crc, packed, size) = (b.le(4)?, b.le(4)?, b.le(4)?);
        let (name, extra, comment) = (b.le(2)?, b.le(2)?, b.le(2)?);
        b.take(8)?;
        let at = b.le(4)?;
        let name = text(b.take(name as usize)?);
        b.take((extra + comment) as usize)?;
        left = left.checked_sub(size).ok_or_else(bad)?;
        let mut f = Bytes(data.get(at as usize..).ok_or_else(bad)?);
        f.take(26)?;
        let skip = f.le(2)? + f.le(2)?;
        f.take(skip as usize)?;
        let packed = f.take(packed as usize)?;
        let mut file = Vec::new();
        match method {
            0 => file.extend(packed),
            8 => {
                flate2::read::DeflateDecoder::new(packed)
                    .take(size + 1)
                    .read_to_end(&mut file)?;
            }
            _ => return Err(bad()),
        }
        let mut sum = flate2::Crc::new();
        sum.update(&file);
        if file.len() as u64 != size || u64::from(sum.sum()) != crc {
            return Err(bad());
        }
        out.push((name, file));
    }
    Ok(out)
}

fn zip<R: Read + Seek>(f: R) -> Result<Listing> {
    let dir = directory(f)?;
    let mut b = Bytes(&dir);
    let mut out = Listing::default();
    while !b.0.is_empty() {
        if b.take(4)? != b"PK\x01\x02" {
            break; // a signature may follow the entries
        }
        b.take(20)?;
        let mut size = b.le(4)?;
        let (name, extra, comment) = (b.le(2)?, b.le(2)?, b.le(2)?);
        b.take(12)?;
        let name = text(b.take(name as usize)?);
        let mut x = Bytes(b.take(extra as usize)?);
        while size == 0xffff_ffff && x.0.len() >= 12 {
            let (id, n) = (x.le(2)?, x.le(2)?);
            let mut field = Bytes(x.take(n as usize)?);
            if id == 1 {
                size = field.le(8)?;
                break;
            }
        }
        b.take(comment as usize)?;
        if !push(&mut out, name, size) {
            break;
        }
    }
    Ok(out)
}

/// Adds a file (folders are skipped); false once there are enough.
fn push(out: &mut Listing, name: String, size: u64) -> bool {
    if name.ends_with('/') {
        return true;
    }
    if out.entries.len() == MAX_ENTRIES {
        out.more = true;
        return false;
    }
    out.entries.push(Entry { name, size });
    true
}

fn rar5<R: Read + Seek>(mut f: R) -> Result<Listing> {
    let len = f.seek(SeekFrom::End(0))?;
    let mut out = Listing::default();
    let mut at = 8;
    while at < len {
        // CRC and the header's length, itself up to three bytes long.
        let start = read_at(&mut f, at, (len - at).min(7))?;
        let mut b = Bytes(&start);
        b.take(4)?;
        let n = b.vint()?;
        let head_at = at + (start.len() - b.0.len()) as u64;
        let head = read_at(&mut f, head_at, n)?;
        let mut b = Bytes(&head);
        let (kind, flags) = (b.vint()?, b.vint()?);
        if flags & 1 != 0 {
            b.vint()?;
        }
        let data = if flags & 2 != 0 { b.vint()? } else { 0 };
        match kind {
            2 => {
                let file = b.vint()?;
                let size = b.vint()?;
                b.vint()?; // attributes
                b.take(if file & 2 != 0 { 4 } else { 0 } + if file & 4 != 0 { 4 } else { 0 })?;
                b.vint()?; // compression
                b.vint()?; // system
                let n = b.vint()?;
                let name = text(b.take(usize::try_from(n).map_err(|_| bad())?)?);
                // Bit 8: goes on from the volume before. Bit 1: a folder.
                if file & 1 == 0 && flags & 8 == 0 && !push(&mut out, name, size) {
                    break;
                }
            }
            4 => {
                out.encrypted = true;
                break;
            }
            5 => break,
            _ => {}
        }
        at = (head_at + n).checked_add(data).ok_or_else(bad)?;
    }
    Ok(out)
}

/// RAR4's Unicode names: what changes from the plain name in the old code page.
fn wide(plain: &[u8], packed: &[u8]) -> String {
    let mut b = packed.iter().copied();
    let high = u16::from(b.next().unwrap_or(0)) << 8;
    let mut out: Vec<u16> = Vec::new();
    'all: while let Some(flags) = b.next() {
        for shift in [6, 4, 2, 0] {
            let Some(low) = b.next() else { break 'all };
            match flags >> shift & 3 {
                0 => out.push(low.into()),
                1 => out.push(high | u16::from(low)),
                2 => out.push(u16::from(low) | u16::from(b.next().unwrap_or(0)) << 8),
                _ => {
                    let add = (low & 0x80 != 0).then(|| b.next().unwrap_or(0));
                    for _ in 0..(low & 0x7f) + 2 {
                        let Some(c) = plain.get(out.len()) else { break };
                        out.push(add.map_or((*c).into(), |a| high | u16::from(c.wrapping_add(a))));
                    }
                }
            }
        }
    }
    String::from_utf16_lossy(&out)
}

fn rar4<R: Read + Seek>(mut f: R) -> Result<Listing> {
    let len = f.seek(SeekFrom::End(0))?;
    let mut out = Listing::default();
    let mut at = 7;
    while at + 7 <= len {
        let start = read_at(&mut f, at, 7)?;
        let mut b = Bytes(&start);
        b.take(2)?;
        let (kind, flags, n) = (b.le(1)?, b.le(2)?, b.le(2)?);
        if n < 7 {
            return Err(bad());
        }
        let head = read_at(&mut f, at, n)?;
        let mut b = Bytes(&head[7..]);
        let mut data = if flags & 0x8000 != 0 { b.le(4)? } else { 0 };
        match kind {
            0x73 if flags & 0x80 != 0 => {
                out.encrypted = true;
                break;
            }
            0x74 => {
                let mut size = b.le(4)?;
                b.take(11)?; // system, CRC, time, version, method
                let name = b.le(2)?;
                b.take(4)?;
                if flags & 0x100 != 0 {
                    data |= b.le(4)? << 32;
                    size |= b.le(4)? << 32;
                }
                let name = b.take(name as usize)?;
                let folder = flags & 0xe0 == 0xe0;
                // Bit 1: goes on from the volume before.
                let name = match name.iter().position(|c| *c == 0) {
                    Some(end) if flags & 0x200 != 0 => wide(&name[..end], &name[end + 1..]),
                    _ => text(name),
                };
                let name = name.replace('\\', "/");
                if !folder && flags & 1 == 0 && !push(&mut out, name, size) {
                    break;
                }
            }
            0x7b => break,
            _ => {}
        }
        at = (at + n).checked_add(data).ok_or_else(bad)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn names(l: &Listing) -> Vec<(&str, u64)> {
        l.entries
            .iter()
            .map(|e| (e.name.as_str(), e.size))
            .collect()
    }

    /// Every cut and every changed byte gives an error or a listing, never a panic.
    fn abuse(data: &[u8]) {
        for i in 0..data.len() {
            let _ = list(Cursor::new(&data[..i]));
            for v in [0, 0x7f, 0xff] {
                let mut d = data.to_vec();
                d[i] = v;
                let _ = list(Cursor::new(d));
            }
        }
    }

    #[test]
    fn zip_names() {
        // Our own writer: what it makes, this reads.
        let mut z = Vec::new();
        let mut dir = Vec::new();
        for (name, size) in [("a/ñ.txt", 3u64), ("big.mkv", 6 << 30)] {
            dir.extend(crate::zip::central(name, 0, size, z.len() as u64));
            z.extend(crate::zip::local(name, size));
        }
        let at = z.len() as u64;
        z.extend(&dir);
        z.extend(crate::zip::end(2, at, dir.len() as u64));
        let l = list(Cursor::new(&z)).unwrap();
        assert_eq!(names(&l), [("a/ñ.txt", 3), ("big.mkv", 6 << 30)]);
        abuse(&z);
        assert!(list(Cursor::new(b"hello, this is no archive")).is_err());
    }

    #[test]
    fn rar_names() {
        let mut r5 = b"Rar!\x1a\x07\x01\x00".to_vec();
        r5.extend([0, 0, 0, 0, 3, 1, 0, 0]); // main header
        // A file of 300 bytes with 2 packed, then a folder.
        r5.extend([0, 0, 0, 0, 13, 2, 2, 2, 0, 0xac, 2, 0, 0, 0, 3]);
        r5.extend(b"x.y..");
        r5.extend([0, 0, 0, 0, 9, 2, 0, 1, 0, 0, 0, 0, 1, b'd']);
        r5.extend([0, 0, 0, 0, 3, 5, 0, 0]);
        assert_eq!(names(&list(Cursor::new(&r5)).unwrap()), [("x.y", 300)]);
        abuse(&r5);

        let mut r4 = b"Rar!\x1a\x07\x00".to_vec();
        r4.extend([0, 0, 0x73, 0, 0, 13, 0, 0, 0, 0, 0, 0, 0]);
        r4.extend([0, 0, 0x74, 0, 0x80, 36, 0, 2, 0, 0, 0, 44, 1, 0, 0]);
        r4.extend([0; 11]);
        r4.extend([4, 0, 0, 0, 0, 0]);
        r4.extend(b"a\\bc..");
        r4.extend([0, 0, 0x7b, 0, 0x40, 7, 0]);
        assert_eq!(names(&list(Cursor::new(&r4)).unwrap()), [("a/bc", 300)]);
        abuse(&r4);
        // 表だよ/a from a real file, then a run copied from the plain name.
        let packed = [0x88, 0x68, 0x68, 0x60, 0x30, 0x88, 0x30, b'/', 0xc0, 1];
        assert_eq!(wide(b"....abc", &packed), "表だよ/abc");
        r4[10] = 0x80; // the main header's flags
        assert!(list(Cursor::new(&r4)).unwrap().encrypted);
    }
}
