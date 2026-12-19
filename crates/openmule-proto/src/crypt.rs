//! eMule protocol obfuscation ("crypt layer"): RC4 keyed by MD5.
//!
//! Client↔client TCP handshake (A = connecting side, B = accepting side):
//! ```text
//! A -> B : marker u8 (not E3/C5/D4) | random u32          (plain)
//!          magic u32 | method u8 | preferred u8 | padlen u8 | pad  (RC4)
//! B -> A : magic u32 | method u8 | padlen u8 | pad              (RC4)
//! ```
//! Keys: `MD5(target_user_hash | 34 | random)` encrypts A→B and
//! `MD5(target_user_hash | 203 | random)` encrypts B→A; the first 1024 bytes
//! of each keystream are discarded.

use md5::{Digest, Md5};

use crate::hash::Md4Hash;

pub const MAGIC_REQUESTER: u8 = 34;
pub const MAGIC_SERVER: u8 = 203;
pub const MAGIC_SYNC: u32 = 0x835E_6FC4;
/// The only defined method.
pub const METHOD_OBFUSCATION: u8 = 0;

/// RC4 stream state.
#[derive(Clone)]
pub struct Rc4 {
    s: [u8; 256],
    x: u8,
    y: u8,
}

impl Rc4 {
    /// Key schedule followed by the 1024-byte discard eMule applies.
    pub fn new(key: &[u8]) -> Self {
        let mut s = [0u8; 256];
        for (i, v) in s.iter_mut().enumerate() {
            *v = i as u8;
        }
        let mut j = 0u8;
        for i in 0..256 {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
            s.swap(i, j as usize);
        }
        let mut rc4 = Self { s, x: 0, y: 0 };
        rc4.apply(&mut [0u8; 1024]);
        rc4
    }

    pub fn apply(&mut self, buf: &mut [u8]) {
        for b in buf {
            self.x = self.x.wrapping_add(1);
            self.y = self.y.wrapping_add(self.s[self.x as usize]);
            self.s.swap(self.x as usize, self.y as usize);
            let k = self.s[self.s[self.x as usize].wrapping_add(self.s[self.y as usize]) as usize];
            *b ^= k;
        }
    }
}

/// `MD5(hash | magic | random)` as an RC4 stream.
pub fn client_key(user_hash: &Md4Hash, magic: u8, random: u32) -> Rc4 {
    let mut d = [0u8; 21];
    d[..16].copy_from_slice(&user_hash.0);
    d[16] = magic;
    d[17..].copy_from_slice(&random.to_le_bytes());
    Rc4::new(&Md5::digest(d))
}

/// Keys for the side that connects to `target`: `(send, receive)`.
pub fn requester_keys(target: &Md4Hash, random: u32) -> (Rc4, Rc4) {
    (
        client_key(target, MAGIC_REQUESTER, random),
        client_key(target, MAGIC_SERVER, random),
    )
}

/// Keys for the accepting side, keyed by our own user hash: `(send, receive)`.
pub fn responder_keys(own: &Md4Hash, random: u32) -> (Rc4, Rc4) {
    (
        client_key(own, MAGIC_SERVER, random),
        client_key(own, MAGIC_REQUESTER, random),
    )
}

/// Whether the first byte of a stream is a plain eD2K protocol marker.
pub fn is_protocol_marker(b: u8) -> bool {
    matches!(b, 0xE3 | 0xC5 | 0xD4)
}

/// Maps a random byte to a valid "not a protocol" marker.
pub fn semi_random_marker(r: u8) -> u8 {
    if is_protocol_marker(r) { 0x01 } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rc4_known_vector_after_discard_roundtrips() {
        // RFC 6229, 40-bit key 0x0102030405, keystream at offset 1024.
        let mut a = Rc4::new(&[1, 2, 3, 4, 5]);
        let mut ks = [0u8; 4];
        a.apply(&mut ks);
        assert_eq!(ks, [0x30, 0xab, 0xbc, 0xc7]);
    }

    #[test]
    fn handshake_keys_match() {
        let h = Md4Hash::digest(b"b");
        let (mut a_send, mut a_recv) = requester_keys(&h, 7);
        let (mut b_send, mut b_recv) = responder_keys(&h, 7);
        let mut m = *b"hello";
        a_send.apply(&mut m);
        b_recv.apply(&mut m);
        assert_eq!(&m, b"hello");
        b_send.apply(&mut m);
        a_recv.apply(&mut m);
        assert_eq!(&m, b"hello");
    }
}
