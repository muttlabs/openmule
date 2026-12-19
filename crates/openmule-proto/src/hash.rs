//! MD4 file identity ("ed2k hash").
//!
//! A file is split into parts of [`PARTSIZE`] bytes and each part is MD4-hashed.
//! - Files smaller than one part: the file hash is the MD4 of the data and the
//!   part hash set is empty.
//! - Otherwise there are `size / PARTSIZE + 1` part hashes (when the size is an
//!   exact multiple, the last one is the MD4 of zero bytes, an eMule quirk every
//!   client must reproduce), and the file hash is the MD4 of the concatenated
//!   part hashes.

use md4::{Digest, Md4};
use std::fmt;
use std::str::FromStr;

use crate::{Error, PARTSIZE};

/// A 16-byte MD4 digest: file hashes, part hashes and user hashes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Md4Hash(pub [u8; 16]);

impl Md4Hash {
    pub fn digest(data: &[u8]) -> Self {
        Self(Md4::digest(data).into())
    }
    pub fn is_zero(&self) -> bool {
        self.0 == [0; 16]
    }
}

impl fmt::Display for Md4Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&crate::to_hex(&self.0))
    }
}

impl fmt::Debug for Md4Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Md4Hash({self})")
    }
}

impl FromStr for Md4Hash {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        crate::from_hex(s).map(Self)
    }
}

/// The file hash plus its part hash set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHashes {
    pub file: Md4Hash,
    pub parts: Vec<Md4Hash>,
}

/// Number of part hashes the hash set of a file of `size` bytes contains.
pub fn part_hash_count(size: u64) -> u64 {
    let n = size / PARTSIZE;
    n + u64::from(n > 0)
}

/// File hash derived from a part hash set (used to verify received hash sets).
pub fn hash_from_parts(parts: &[Md4Hash]) -> Md4Hash {
    let mut h = Md4::new();
    for p in parts {
        h.update(p.0);
    }
    Md4Hash(h.finalize().into())
}

/// Streaming ed2k hasher; feed data in any chunk sizes.
#[derive(Clone, Default)]
pub struct Ed2kHasher {
    part: Md4,
    in_part: u64,
    parts: Vec<Md4Hash>,
}

impl Ed2kHasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, mut data: &[u8]) {
        while !data.is_empty() {
            let take = (PARTSIZE - self.in_part).min(data.len() as u64) as usize;
            self.part.update(&data[..take]);
            self.in_part += take as u64;
            data = &data[take..];
            if self.in_part == PARTSIZE {
                let done = std::mem::take(&mut self.part).finalize();
                self.parts.push(Md4Hash(done.into()));
                self.in_part = 0;
            }
        }
    }

    pub fn finish(mut self) -> FileHashes {
        let last = Md4Hash(self.part.finalize().into());
        if self.parts.is_empty() {
            return FileHashes {
                file: last,
                parts: Vec::new(),
            };
        }
        self.parts.push(last);
        FileHashes {
            file: hash_from_parts(&self.parts),
            parts: self.parts,
        }
    }
}

/// Hashes a whole reader (e.g. a file) with a 1 MiB buffer.
pub fn hash_reader(mut r: impl std::io::Read) -> std::io::Result<FileHashes> {
    let mut h = Ed2kHasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return Ok(h.finish()),
            Ok(n) => h.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Like [`hash_reader`], also building the AICH tree: `(md4, root, block hashes)`.
pub fn hash_reader_aich(
    mut r: impl std::io::Read,
) -> std::io::Result<(
    FileHashes,
    crate::aich::AichHash,
    Vec<crate::aich::AichHash>,
)> {
    let mut h = Ed2kHasher::new();
    let mut a = crate::aich::AichHasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match r.read(&mut buf) {
            Ok(0) => {
                let (root, leaves) = a.finish_with_leaves();
                return Ok((h.finish(), root, leaves));
            }
            Ok(n) => {
                h.update(&buf[..n]);
                a.update(&buf[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(data: &[u8]) -> FileHashes {
        let mut h = Ed2kHasher::new();
        // Odd chunk size to exercise part boundaries.
        for c in data.chunks(65_537) {
            h.update(c);
        }
        h.finish()
    }

    #[test]
    fn md4_rfc1320_vectors() {
        assert_eq!(
            Md4Hash::digest(b"").to_string(),
            "31d6cfe0d16ae931b73c59d7e0c089c0"
        );
        assert_eq!(
            Md4Hash::digest(b"abc").to_string(),
            "a448017aaf21d8525fc10ae87aa6729d"
        );
        assert_eq!(
            Md4Hash::digest(b"message digest").to_string(),
            "d9130a8164549fe818874806e1c7014b"
        );
    }

    #[test]
    fn small_file_has_no_part_hashes() {
        let h = hash(b"abc");
        assert!(h.parts.is_empty());
        assert_eq!(h.file, Md4Hash::digest(b"abc"));
        assert_eq!(part_hash_count(3), 0);
    }

    #[test]
    fn exact_part_multiple_appends_empty_hash() {
        // Well-known reference value: 9,728,000 zero bytes hash to
        // fc21d9af828f92a8df64beac3357425d with eMule's hashing.
        let data = vec![0u8; PARTSIZE as usize];
        let h = hash(&data);
        assert_eq!(h.parts.len(), 2);
        assert_eq!(h.parts[0].to_string(), "d7def262a127cd79096a108e7a9fc138");
        assert_eq!(h.parts[1], Md4Hash::digest(b""));
        assert_eq!(h.file.to_string(), "fc21d9af828f92a8df64beac3357425d");
        assert_eq!(part_hash_count(PARTSIZE), 2);
    }

    #[test]
    fn multi_part_file() {
        let data: Vec<u8> = (0..PARTSIZE as usize + 1000).map(|i| i as u8).collect();
        let h = hash(&data);
        assert_eq!(h.parts.len(), 2);
        assert_eq!(h.parts[0], Md4Hash::digest(&data[..PARTSIZE as usize]));
        assert_eq!(h.parts[1], Md4Hash::digest(&data[PARTSIZE as usize..]));
        assert_eq!(h.file, hash_from_parts(&h.parts));
        assert_eq!(hash_reader(&data[..]).unwrap(), h);
    }

    #[test]
    fn hex_roundtrip() {
        let h: Md4Hash = "31D6CFE0D16AE931B73C59D7E0C089C0".parse().unwrap();
        assert_eq!(h, Md4Hash::digest(b""));
        assert!("xyz".parse::<Md4Hash>().is_err());
    }
}
