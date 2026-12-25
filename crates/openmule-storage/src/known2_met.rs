//! `known2_64.met`: the AICH hash sets of shared files (eMule's format).
//!
//! ```text
//! u8 version (0x02)
//! per set: u8[20] master hash, u32 count, count * u8[20] block hashes
//! ```
//! eMule appends sets as files get hashed; a master hash may repeat.

//! The file takes ~110 KiB per shared GiB, so sets are found by offset and read on demand.

use std::io::{self, BufReader, Read, Seek, SeekFrom};

use openmule_proto::Writer;
use openmule_proto::aich::AichHash;

pub const VERSION: u8 = 0x02;

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

fn read_head(r: &mut impl Read) -> io::Result<(AichHash, u32)> {
    let (mut root, mut n) = ([0; 20], [0; 4]);
    r.read_exact(&mut root)?;
    r.read_exact(&mut n)?;
    Ok((AichHash(root), u32::from_le_bytes(n)))
}

/// The master hash and offset of every hash set, in file order, and where the last whole
/// set ends (a truncated tail is ignored, as eMule does).
pub fn index(file: impl Read + Seek) -> io::Result<(Vec<(AichHash, u64)>, u64)> {
    let mut r = BufReader::new(file);
    let len = r.seek(SeekFrom::End(0))?;
    r.rewind()?;
    let mut v = [0];
    r.read_exact(&mut v)?;
    if v[0] != VERSION {
        return Err(invalid("unknown known2_64.met version"));
    }
    let (mut out, mut at) = (Vec::new(), 1);
    while len - at >= 24 {
        let (root, n) = read_head(&mut r)?;
        let body = u64::from(n) * 20;
        if body > len - at - 24 {
            break;
        }
        r.seek_relative(body as i64)?;
        out.push((root, at));
        at += 24 + body;
    }
    Ok((out, at))
}

/// The block hashes of the set at `offset`, which must be the one of `root`.
pub fn read(mut file: impl Read + Seek, offset: u64, root: &AichHash) -> io::Result<Vec<AichHash>> {
    let len = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(offset))?;
    let (found, n) = read_head(&mut file)?;
    let body = u64::from(n) * 20;
    if found != *root || body > len.saturating_sub(offset + 24) {
        return Err(invalid("AICH hash set not where it was"));
    }
    let mut data = vec![0; body as usize];
    file.read_exact(&mut data)?;
    Ok(data.as_chunks().0.iter().map(|h| AichHash(*h)).collect())
}

/// The file header (write it once, when creating the file).
pub fn header() -> Vec<u8> {
    vec![VERSION]
}

/// One hash set, to append to the file.
pub fn entry(root: &AichHash, leaves: &[AichHash]) -> Vec<u8> {
    let mut w = Writer::new();
    w.bytes(&root.0).u32(leaves.len() as u32);
    for h in leaves {
        w.bytes(&h.0);
    }
    w.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn roundtrip_and_truncated_tail() {
        let a = (
            AichHash([1; 20]),
            vec![AichHash([2; 20]), AichHash([3; 20])],
        );
        let b = (AichHash([4; 20]), vec![AichHash([5; 20])]);
        let mut data = header();
        data.extend(entry(&a.0, &a.1));
        let second = data.len() as u64;
        data.extend(entry(&b.0, &b.1));
        let (sets, end) = index(Cursor::new(&data)).unwrap();
        assert_eq!(sets, [(a.0, 1), (b.0, second)]);
        assert_eq!(end, data.len() as u64);
        assert_eq!(read(Cursor::new(&data), 1, &a.0).unwrap(), a.1);
        assert_eq!(read(Cursor::new(&data), second, &b.0).unwrap(), b.1);
        // Another set there, or none at all.
        assert!(read(Cursor::new(&data), 1, &b.0).is_err());
        assert!(read(Cursor::new(&data), 9999, &b.0).is_err());
        data.truncate(data.len() - 5);
        assert_eq!(index(Cursor::new(&data)).unwrap(), (vec![(a.0, 1)], second));
        assert!(read(Cursor::new(&data), second, &b.0).is_err());
        assert!(index(Cursor::new([1])).is_err());
        assert!(index(Cursor::new([])).is_err());
    }
}
