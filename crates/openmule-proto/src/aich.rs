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
    pub fn finish(mut self) -> AichHash {
        if self.in_block > 0 || self.leaves.is_empty() {
            self.close_block();
        }
        node_hash(self.size.max(1), true, &mut self.leaves.iter())
    }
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
        let blocks = size / base + u64::from(size % base != 0);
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
    fn base32_roundtrip() {
        let h = sha1(b"openmule");
        assert_eq!(h.to_string().parse::<AichHash>().unwrap(), h);
        assert!("short".parse::<AichHash>().is_err());
    }
}
