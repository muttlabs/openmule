//! AICH ("Advanced Intelligent Corruption Handling") SHA-1 hash tree.
//!
//! Leaves are SHA-1 hashes of [`EMBLOCKSIZE`] blocks *within each part*: block
//! boundaries restart at every [`PARTSIZE`] boundary, so the last block of a
//! part is shorter (143,360 bytes). Inner nodes are `SHA1(left || right)`.
//!
//! The tree shape mirrors eMule's `CAICHHashTree`: a node of `size` bytes with
//! base `B` (`PARTSIZE` if `size > PARTSIZE`, else `EMBLOCKSIZE`) covers
//! `ceil(size / B)` units; the left child gets `(units + is_left) / 2` units.
//! The root counts as a left branch.

use sha1::{Digest, Sha1};
use std::fmt;
use std::str::FromStr;

use crate::{EMBLOCKSIZE, Error, PARTSIZE};

/// A 20-byte SHA-1 AICH hash; rendered as 32 RFC 4648 base32 characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct AichHash(pub [u8; 20]);

const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

impl fmt::Display for AichHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 160 bits = exactly 32 base32 digits, no padding.
        let mut acc: u64 = 0;
        let mut bits = 0;
        for &b in &self.0 {
            acc = acc << 8 | u64::from(b);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                write!(f, "{}", B32[(acc >> bits) as usize & 31] as char)?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for AichHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AichHash({self})")
    }
}

impl FromStr for AichHash {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        if s.len() != 32 {
            return Err(Error::Invalid("AICH hash must be 32 base32 chars"));
        }
        let mut out = [0u8; 20];
        let (mut acc, mut bits, mut i) = (0u64, 0, 0);
        for c in s.bytes() {
            let v = B32
                .iter()
                .position(|&x| x == c.to_ascii_uppercase())
                .ok_or(Error::Invalid("base32 digit"))?;
            acc = acc << 5 | v as u64;
            bits += 5;
            if bits >= 8 {
                bits -= 8;
                out[i] = (acc >> bits) as u8;
                i += 1;
            }
        }
        Ok(Self(out))
    }
}

fn sha1_pair(l: &AichHash, r: &AichHash) -> AichHash {
    let mut h = Sha1::new();
    h.update(l.0);
    h.update(r.0);
    AichHash(h.finalize().into())
}

/// Computes the root of the AICH tree for a node of `size` bytes, consuming
/// leaf hashes left to right.
fn node_hash(size: u64, is_left: bool, leaves: &mut std::slice::Iter<'_, AichHash>) -> AichHash {
    if size <= EMBLOCKSIZE {
        return *leaves.next().expect("leaf count matches tree shape");
    }
    let base = if size > PARTSIZE {
        PARTSIZE
    } else {
        EMBLOCKSIZE
    };
    let units = size.div_ceil(base);
    let left = (units + u64::from(is_left)) / 2 * base;
    let l = node_hash(left, true, leaves);
    let r = node_hash(size - left, false, leaves);
    sha1_pair(&l, &r)
}

/// Streaming AICH hasher. Keeps one 20-byte hash per 180 KiB block in memory
/// (~110 KiB per GiB), enough to also serve recovery data later.
#[derive(Clone, Default)]
pub struct AichHasher {
    block: Sha1,
    in_block: u64,
    in_part: u64,
    size: u64,
    leaves: Vec<AichHash>,
}

impl AichHasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, mut data: &[u8]) {
        while !data.is_empty() {
            let room = (EMBLOCKSIZE - self.in_block).min(PARTSIZE - self.in_part);
            let take = room.min(data.len() as u64) as usize;
            self.block.update(&data[..take]);
            self.in_block += take as u64;
            self.in_part += take as u64;
            self.size += take as u64;
            data = &data[take..];
            if self.in_block == EMBLOCKSIZE || self.in_part == PARTSIZE {
                self.close_block();
                if self.in_part == PARTSIZE {
                    self.in_part = 0;
                }
            }
        }
    }

    fn close_block(&mut self) {
        let h = std::mem::take(&mut self.block).finalize();
        self.leaves.push(AichHash(h.into()));
        self.in_block = 0;
    }

    /// Leaf (block) hashes in file order.
    pub fn leaves(&self) -> &[AichHash] {
        &self.leaves
    }

    /// Returns the root ("master") hash. An empty input yields SHA-1 of nothing;
    /// eMule never computes AICH for empty files, so callers should not either.
    pub fn finish(self) -> AichHash {
        self.finish_with_leaves().0
    }

    /// The root and every block hash: what recovery answers are built from.
    pub fn finish_with_leaves(mut self) -> (AichHash, Vec<AichHash>) {
        if self.in_block > 0 || self.leaves.is_empty() {
            self.close_block();
        }
        let root = node_hash(self.size.max(1), true, &mut self.leaves.iter());
        (root, self.leaves)
    }
}

/// Leaf (block) hashes per full part: ceil(PARTSIZE / EMBLOCKSIZE).
const BLOCKS_PER_PART: u64 = PARTSIZE.div_ceil(EMBLOCKSIZE);

/// Files above eMule's old 4 GB limit use 32-bit hash identifiers.
const OLD_MAX_FILE_SIZE: u64 = 4_290_048_000;

fn leaf_index(offset: u64) -> usize {
    (offset / PARTSIZE * BLOCKS_PER_PART + offset % PARTSIZE / EMBLOCKSIZE) as usize
}

/// Child nodes of the node at `start..start+size`: `(start, size, is_left)`.
fn children(start: u64, size: u64, is_left: bool) -> [(u64, u64, bool); 2] {
    let base = if size > PARTSIZE {
        PARTSIZE
    } else {
        EMBLOCKSIZE
    };
    let left = (size.div_ceil(base) + u64::from(is_left)) / 2 * base;
    [(start, left, true), (start + left, size - left, false)]
}

/// Number of blocks in part `part` of a `size`-byte file (0 if out of range).
pub fn part_blocks(size: u64, part: u64) -> usize {
    let start = part * PARTSIZE;
    if start >= size {
        return 0;
    }
    (size - start).min(PARTSIZE).div_ceil(EMBLOCKSIZE) as usize
}

/// Recovery data for one part (the body of `OP_AICHANSWER` after hash, part
/// and master hash): the sibling hashes on the path from the root to the part,
/// then the part's block hashes, each with its tree identifier. `leaves` are
/// all block hashes of the file. Mirrors eMule's `CreatePartRecoveryData`.
pub fn recovery_data(size: u64, leaves: &[AichHash], part: u64) -> Option<Vec<u8>> {
    let target = part * PARTSIZE..(part * PARTSIZE + PARTSIZE).min(size);
    if target.start >= size || size <= EMBLOCKSIZE || leaves.len() != leaf_index(size - 1) + 1 {
        return None;
    }
    let wide = size > OLD_MAX_FILE_SIZE;
    let mut out: Vec<(u32, AichHash)> = Vec::new();
    let hash_of = |start: u64, size: u64, left: bool| {
        node_hash(size, left, &mut leaves[leaf_index(start)..].iter())
    };
    // Walk down to the part, writing each sibling first (eMule's order).
    let (mut start, mut len, mut left, mut ident) = (0, size, true, 1u32);
    while start != target.start || len != target.end - target.start {
        let [l, r] = children(start, len, left);
        let (go, other, go_bit, other_bit) = if target.start < l.0 + l.1 {
            (l, r, 1, 0)
        } else {
            (r, l, 0, 1)
        };
        out.push((ident << 1 | other_bit, hash_of(other.0, other.1, other.2)));
        (start, len, left, ident) = (go.0, go.1, go.2, ident << 1 | go_bit);
    }
    // Then every block of the part, left to right.
    fn blocks(
        start: u64,
        size: u64,
        left: bool,
        ident: u32,
        leaves: &[AichHash],
        out: &mut Vec<(u32, AichHash)>,
    ) {
        if size <= EMBLOCKSIZE {
            out.push((ident, leaves[leaf_index(start)]));
            return;
        }
        for (s, n, l) in children(start, size, left) {
            blocks(s, n, l, ident << 1 | u32::from(l), leaves, out);
        }
    }
    blocks(start, len, left, ident, leaves, &mut out);
    let mut w = crate::io::Writer::new();
    if wide {
        w.u16(0);
    }
    w.u16(out.len() as u16);
    for (id, h) in &out {
        if wide {
            w.u32(*id);
        } else {
            w.u16(*id as u16);
        }
        w.bytes(&h.0);
    }
    if !wide {
        w.u16(0);
    }
    Some(w.into_inner())
}

/// Checks recovery data for `part` against the trusted `root` and returns
/// the part's block hashes in order, or `None` if anything does not add up.
pub fn read_recovery(size: u64, root: &AichHash, part: u64, data: &[u8]) -> Option<Vec<AichHash>> {
    let target = part * PARTSIZE..(part * PARTSIZE + PARTSIZE).min(size);
    if target.start >= size {
        return None;
    }
    let mut r = crate::io::Reader::new(data);
    let mut map = std::collections::HashMap::new();
    let mut n = r.u16().ok()?;
    let wide = n == 0;
    if wide {
        n = r.u16().ok()?;
    }
    for _ in 0..n {
        let id = if wide {
            r.u32().ok()?
        } else {
            u32::from(r.u16().ok()?)
        };
        let h = AichHash(r.array().ok()?);
        if id <= 1 || map.insert(id, h).is_some() {
            return None; // the master hash is never taken from a peer
        }
    }
    // Recompute the root: nodes off the path come from the data, the part's
    // blocks too, and everything on the path is hashed from its children.
    fn hash(
        start: u64,
        size: u64,
        left: bool,
        ident: u32,
        target: &std::ops::Range<u64>,
        map: &std::collections::HashMap<u32, AichHash>,
        found: &mut Vec<AichHash>,
    ) -> Option<AichHash> {
        let end = start + size;
        let inside = target.start <= start && end <= target.end;
        if end <= target.start || start >= target.end || (inside && size <= EMBLOCKSIZE) {
            let h = map.get(&ident).copied()?;
            if inside {
                found.push(h);
            }
            return Some(h);
        }
        if size <= EMBLOCKSIZE || ident >= 1 << 30 {
            return None;
        }
        let [l, r] = children(start, size, left);
        let lh = hash(l.0, l.1, true, ident << 1 | 1, target, map, found)?;
        let rh = hash(r.0, r.1, false, ident << 1, target, map, found)?;
        Some(sha1_pair(&lh, &rh))
    }
    let mut found = Vec::new();
    let got = hash(0, size, true, 1, &target, &map, &mut found)?;
    (got == *root && found.len() == part_blocks(size, part)).then_some(found)
}

/// SHA-1 of one block, to compare with recovered block hashes.
pub fn block_hash(data: &[u8]) -> AichHash {
    AichHash(Sha1::digest(data).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aich(data: &[u8]) -> AichHash {
        let mut h = AichHasher::new();
        for c in data.chunks(100_003) {
            h.update(c);
        }
        h.finish()
    }

    fn sha1(d: &[u8]) -> AichHash {
        AichHash(Sha1::digest(d).into())
    }

    /// Literal port of eMule's recursive tree over raw data, used as an oracle.
    fn oracle(data: &[u8], is_left: bool) -> AichHash {
        let size = data.len() as u64;
        if size <= EMBLOCKSIZE {
            return sha1(data);
        }
        let base = if size > PARTSIZE {
            PARTSIZE
        } else {
            EMBLOCKSIZE
        };
        let blocks = size.div_ceil(base);
        let left = ((blocks + u64::from(is_left)) / 2 * base) as usize;
        sha1_pair(&oracle(&data[..left], true), &oracle(&data[left..], false))
    }

    #[test]
    fn single_block_is_plain_sha1() {
        assert_eq!(aich(b"abc"), sha1(b"abc"));
        assert_eq!(
            sha1(b"abc").to_string(),
            "VGMT4NSHA2AWVOR6EVYXQUGCNSONBWE5" // base32 of a9993e36...9cd0d89d
        );
    }

    #[test]
    fn matches_oracle_across_part_boundaries() {
        for size in [
            EMBLOCKSIZE + 1,
            3 * EMBLOCKSIZE,
            PARTSIZE,
            PARTSIZE + 1,
            2 * PARTSIZE + 5 * EMBLOCKSIZE + 7,
        ] {
            let data: Vec<u8> = (0..size).map(|i| (i * 31 % 251) as u8).collect();
            assert_eq!(aich(&data), oracle(&data, true), "size {size}");
        }
    }

    #[test]
    fn part_restarts_blocks() {
        let data = vec![7u8; PARTSIZE as usize + 10];
        let mut h = AichHasher::new();
        h.update(&data);
        // Part 1 closes 52 full blocks + 1 short one; the 10-byte tail is still open.
        assert_eq!(h.leaves().len(), 53);
    }

    #[test]
    fn recovery_data_roundtrip() {
        let size = 3 * PARTSIZE + 4 * EMBLOCKSIZE + 99;
        let data: Vec<u8> = (0..size).map(|i| (i * 7 % 253) as u8).collect();
        let mut h = AichHasher::new();
        h.update(&data);
        let (root, leaves_all) = h.finish_with_leaves();
        for part in 0..4 {
            let rec = recovery_data(size, &leaves_all, part).unwrap();
            let blocks = read_recovery(size, &root, part, &rec).unwrap();
            let first = leaf_index(part * PARTSIZE);
            assert_eq!(
                blocks,
                leaves_all[first..first + blocks.len()],
                "part {part}"
            );
            // A wrong root or a flipped hash is refused.
            assert!(read_recovery(size, &sha1(b"x"), part, &rec).is_none());
            let mut bad = rec.clone();
            let last = bad.len() - 3;
            bad[last] ^= 1;
            assert!(read_recovery(size, &root, part, &bad).is_none());
        }
        assert!(recovery_data(size, &leaves_all, 4).is_none());
    }

    #[test]
    fn base32_roundtrip() {
        let h = sha1(b"openmule");
        assert_eq!(h.to_string().parse::<AichHash>().unwrap(), h);
        assert!("short".parse::<AichHash>().is_err());
    }
}
