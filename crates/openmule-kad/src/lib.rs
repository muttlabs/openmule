//! Kademlia as spoken by eMule/aMule ("Kad2", protocol version 0x0a).
//!
//! Node and target IDs are 128-bit numbers compared by XOR distance. File IDs
//! are MD4 file hashes and keyword IDs are MD4 hashes of the lower-cased UTF-8
//! keyword, both interpreted as big-endian numbers.

pub mod nodes_dat;
pub mod packet;
pub mod routing;

use std::fmt;

use openmule_proto::Md4Hash;
use openmule_proto::io::{Reader, Writer};

pub use openmule_proto::{Error, Result};

/// Highest Kad protocol version we implement (eMule 0.50a+ / aMule 2.3+).
pub const KADEMLIA_VERSION: u8 = 0x0a;
/// Bucket size ("K") used by eMule's routing zones.
pub const K: usize = 10;

/// 128-bit Kad ID.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct KadId(pub u128);

impl KadId {
    /// File hashes and keyword hashes map to IDs big-endian.
    pub fn from_md4(h: &Md4Hash) -> Self {
        Self(u128::from_be_bytes(h.0))
    }

    pub fn to_md4(&self) -> Md4Hash {
        Md4Hash(self.0.to_be_bytes())
    }

    /// ID of a search keyword: MD4 of its lower-cased UTF-8 form.
    pub fn from_keyword(word: &str) -> Self {
        Self::from_md4(&Md4Hash::digest(word.to_lowercase().as_bytes()))
    }

    pub fn distance(&self, other: &KadId) -> KadId {
        KadId(self.0 ^ other.0)
    }

    /// Bit `i` counted from the most significant bit (eMule `GetBitNumber`).
    pub fn bit(&self, i: u32) -> bool {
        i < 128 && (self.0 >> (127 - i)) & 1 == 1
    }

    /// Wire/file layout: four little-endian u32 words, most significant first.
    pub fn read(r: &mut Reader<'_>) -> Result<Self> {
        let mut v = 0u128;
        for _ in 0..4 {
            v = v << 32 | u128::from(r.u32()?);
        }
        Ok(Self(v))
    }

    pub fn write(&self, w: &mut Writer) {
        for i in (0..4).rev() {
            w.u32((self.0 >> (32 * i)) as u32);
        }
    }
}

impl fmt::Display for KadId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032X}", self.0)
    }
}

impl fmt::Debug for KadId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "KadId({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_layout_is_le_words_msw_first() {
        let id = KadId(0x00112233_44556677_8899AABB_CCDDEEFF);
        let mut w = Writer::new();
        id.write(&mut w);
        assert_eq!(&w.buf[..4], [0x33, 0x22, 0x11, 0x00]);
        assert_eq!(KadId::read(&mut Reader::new(&w.buf)).unwrap(), id);
    }

    #[test]
    fn distance_and_bits() {
        let a = KadId(1 << 127);
        assert!(a.bit(0) && !a.bit(1) && !a.bit(200));
        assert_eq!(a.distance(&a), KadId(0));
        assert_eq!(KadId::from_keyword("Linux"), KadId::from_keyword("linux"));
        let h = Md4Hash::digest(b"");
        assert_eq!(
            KadId::from_md4(&h).to_string(),
            "31D6CFE0D16AE931B73C59D7E0C089C0"
        );
    }
}
