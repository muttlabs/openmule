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
//!
//! Client→server TCP handshake (Diffie-Hellman over [`DH768_P`], g = 2):
//! ```text
//! C -> S : marker u8 | G^A (96) | padlen u8 | pad                 (plain)
//! S -> C : G^B (96)                                               (plain)
//!          magic u32 | supported u8 | preferred u8 | padlen u8 | pad   (RC4)
//! C -> S : magic u32 | method u8 | padlen u8 | pad                (RC4)
//! ```

use std::net::IpAddr;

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
    /// Key schedule followed by the 1024-byte discard eMule applies to TCP streams.
    pub fn new(key: &[u8]) -> Self {
        let mut rc4 = Self::new_no_discard(key);
        rc4.apply(&mut [0u8; 1024]);
        rc4
    }

    /// Key schedule only (UDP packets skip the discard).
    pub fn new_no_discard(key: &[u8]) -> Self {
        let mut s = [0u8; 256];
        for (i, v) in s.iter_mut().enumerate() {
            *v = i as u8;
        }
        let mut j = 0u8;
        for i in 0..256 {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
            s.swap(i, j as usize);
        }
        Self { s, x: 0, y: 0 }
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

/// The fixed 768-bit prime of the client↔server Diffie-Hellman handshake (g = 2).
pub const DH768_P: [u8; 96] = [
    0xF2, 0xBF, 0x52, 0xC5, 0x5F, 0x58, 0x7A, 0xDD, 0x53, 0x71, 0xA9, 0x36, 0xE8, 0x86, 0xEB, 0x3C,
    0x62, 0x17, 0xA3, 0x3E, 0xC3, 0x4C, 0xB4, 0x0D, 0xC7, 0x3A, 0x41, 0xA6, 0x43, 0xAF, 0xFC, 0xE7,
    0x21, 0xFC, 0x28, 0x63, 0x66, 0x53, 0x5B, 0xDB, 0xCE, 0x25, 0x9F, 0x22, 0x86, 0xDA, 0x4A, 0x91,
    0xB2, 0x07, 0xCB, 0xAA, 0x52, 0x55, 0xD4, 0xF6, 0x1C, 0xCE, 0xAE, 0xD4, 0x5A, 0xD5, 0xE0, 0x74,
    0x7D, 0xF7, 0x78, 0x18, 0x28, 0x10, 0x5F, 0x34, 0x0F, 0x76, 0x23, 0x87, 0xF8, 0x8B, 0x28, 0x91,
    0x42, 0xFB, 0x42, 0x68, 0x8F, 0x05, 0x15, 0x0F, 0x54, 0x8B, 0x5F, 0x43, 0x6A, 0xF7, 0x0D, 0xF3,
];

/// Client keys for a server connection from the DH secret (96 bytes, big
/// endian): `(send, receive)` = `MD5(secret | 34)`, `MD5(secret | 203)`.
pub fn server_session_keys(secret: &[u8; 96]) -> (Rc4, Rc4) {
    let key = |magic| {
        let mut d = [0u8; 97];
        d[..96].copy_from_slice(secret);
        d[96] = magic;
        Rc4::new(&Md5::digest(d))
    };
    (key(MAGIC_REQUESTER), key(MAGIC_SERVER))
}

/// Whether the first byte of a stream is a plain eD2K protocol marker.
pub fn is_protocol_marker(b: u8) -> bool {
    matches!(b, 0xE3 | 0xC5 | 0xD4)
}

/// Maps a random byte to a valid "not a protocol" marker.
pub fn semi_random_marker(r: u8) -> u8 {
    if is_protocol_marker(r) { 0x01 } else { r }
}

// ---------------------------------------------------------------- UDP

pub const MAGIC_UDP: u8 = 91;
pub const MAGIC_UDP_SYNC_CLIENT: u32 = 0x395F_2EC1;

/// Key an obfuscated Kad datagram is encrypted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KadKey {
    /// The receiver's node ID (wire layout bytes).
    NodeId([u8; 16]),
    /// The verify key the receiver gave us earlier.
    Receiver(u32),
}

fn is_udp_protocol(b: u8) -> bool {
    // eMule, Kad, Kad packed, two reserved values and packed eD2K.
    matches!(b, 0xC5 | 0xE5 | 0xE4 | 0xA3 | 0xB2 | 0xD4)
}

fn kad_rc4(key: &KadKey, random: u16) -> Rc4 {
    let mut d = Vec::with_capacity(18);
    match key {
        KadKey::NodeId(id) => d.extend_from_slice(id),
        KadKey::Receiver(k) => d.extend_from_slice(&k.to_le_bytes()),
    }
    d.extend_from_slice(&random.to_le_bytes());
    Rc4::new_no_discard(&Md5::digest(&d))
}

/// Obfuscates a Kad datagram (`packet` = plain `E4 op payload`).
/// `marker` and `random` come from the caller's RNG.
pub fn encrypt_kad(
    packet: &[u8],
    key: &KadKey,
    receiver_key: u32,
    sender_key: u32,
    marker: u8,
    random: u16,
) -> Vec<u8> {
    let mut m = (marker & !3)
        | if matches!(key, KadKey::Receiver(_)) {
            2
        } else {
            0
        };
    if is_udp_protocol(m) {
        m = if matches!(key, KadKey::Receiver(_)) {
            2
        } else {
            0
        };
    }
    let mut out = Vec::with_capacity(packet.len() + 16);
    out.push(m);
    out.extend_from_slice(&random.to_le_bytes());
    let start = out.len();
    out.extend_from_slice(&MAGIC_UDP_SYNC_CLIENT.to_le_bytes());
    out.push(0); // no padding
    out.extend_from_slice(&receiver_key.to_le_bytes());
    out.extend_from_slice(&sender_key.to_le_bytes());
    out.extend_from_slice(packet);
    kad_rc4(key, random).apply(&mut out[start..]);
    out
}

/// A decrypted Kad datagram: plain packet bytes plus the verify keys it carried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KadDatagram {
    pub packet: Vec<u8>,
    pub receiver_key: u32,
    pub sender_key: u32,
    pub key: Option<KadKey>,
}

/// Tries to de-obfuscate a datagram with our node ID and our verify key for
/// the sender. Plain datagrams are returned unchanged with `key: None`.
pub fn decrypt_kad(dgram: &[u8], own_id: [u8; 16], own_verify_key: u32) -> Option<KadDatagram> {
    if dgram.len() < 3 + 4 + 1 + 8 || is_udp_protocol(dgram[0]) {
        return Some(KadDatagram {
            packet: dgram.to_vec(),
            receiver_key: 0,
            sender_key: 0,
            key: None,
        });
    }
    let random = u16::from_le_bytes([dgram[1], dgram[2]]);
    let order = if dgram[0] & 2 != 0 {
        [KadKey::Receiver(own_verify_key), KadKey::NodeId(own_id)]
    } else {
        [KadKey::NodeId(own_id), KadKey::Receiver(own_verify_key)]
    };
    for key in order {
        let mut rc4 = kad_rc4(&key, random);
        let mut body = dgram[3..].to_vec();
        rc4.apply(&mut body[..4]);
        if u32::from_le_bytes(body[..4].try_into().expect("4 bytes")) != MAGIC_UDP_SYNC_CLIENT {
            continue;
        }
        rc4.apply(&mut body[4..]);
        let pad = (body[4] & 0x0F) as usize;
        let rest = body.get(5 + pad..)?;
        if rest.len() < 8 + 2 {
            return None;
        }
        return Some(KadDatagram {
            receiver_key: u32::from_le_bytes(rest[..4].try_into().expect("4 bytes")),
            sender_key: u32::from_le_bytes(rest[4..8].try_into().expect("4 bytes")),
            packet: rest[8..].to_vec(),
            key: Some(key),
        });
    }
    None
}

/// Key material: `hash | sender address | magic | random`, 23 bytes for IPv4 and 35 for
/// IPv6 (address in network order, as aMule and emule-qt do).
fn ed2k_udp_rc4(receiver: &Md4Hash, sender_ip: IpAddr, random: u16) -> Rc4 {
    let mut d = Vec::with_capacity(35);
    d.extend_from_slice(&receiver.0);
    match sender_ip {
        IpAddr::V4(ip) => d.extend_from_slice(&ip.octets()),
        IpAddr::V6(ip) => d.extend_from_slice(&ip.octets()),
    }
    d.push(MAGIC_UDP);
    d.extend_from_slice(&random.to_le_bytes());
    Rc4::new_no_discard(&Md5::digest(&d))
}

/// Obfuscates an eD2K client datagram (`C5 op payload`) for the client whose user hash
/// is `receiver`; `sender_ip` is our public address. Marker and random come from the caller.
pub fn encrypt_ed2k_udp(
    packet: &[u8],
    receiver: &Md4Hash,
    sender_ip: IpAddr,
    marker: u8,
    random: u16,
) -> Vec<u8> {
    let m = if is_udp_protocol(marker | 1) {
        1
    } else {
        marker | 1
    };
    let mut out = Vec::with_capacity(packet.len() + 8);
    out.push(m);
    out.extend_from_slice(&random.to_le_bytes());
    let start = out.len();
    out.extend_from_slice(&MAGIC_UDP_SYNC_CLIENT.to_le_bytes());
    out.push(0); // no padding
    out.extend_from_slice(packet);
    ed2k_udp_rc4(receiver, sender_ip, random).apply(&mut out[start..]);
    out
}

/// De-obfuscates an eD2K client datagram sent to us (`own` = our user hash) from
/// `sender_ip`. `None` if it is not one.
pub fn decrypt_ed2k_udp(dgram: &[u8], own: &Md4Hash, sender_ip: IpAddr) -> Option<Vec<u8>> {
    if dgram.len() < 3 + 4 + 1 + 2 || is_udp_protocol(dgram[0]) {
        return None;
    }
    let random = u16::from_le_bytes([dgram[1], dgram[2]]);
    let mut rc4 = ed2k_udp_rc4(own, sender_ip, random);
    let mut body = dgram[3..].to_vec();
    rc4.apply(&mut body);
    if u32::from_le_bytes(body[..4].try_into().expect("4 bytes")) != MAGIC_UDP_SYNC_CLIENT {
        return None;
    }
    let pad = (body[4] & 0x0F) as usize;
    body.get(5 + pad..).map(<[u8]>::to_vec)
}

/// Server-way UDP obfuscation (`EncryptSendServer`): keyed by the server's UDP key for
/// our address, `0x6B` toward the server, `0xA5` from it.
const MAGIC_UDP_SYNC_SERVER: u32 = 0x13EF_24D5;
const MAGIC_UDP_CLIENTSERVER: u8 = 0x6B;
const MAGIC_UDP_SERVERCLIENT: u8 = 0xA5;

fn server_udp_rc4(key: u32, magic: u8, random: u16) -> Rc4 {
    let mut d = [0u8; 7];
    d[..4].copy_from_slice(&key.to_le_bytes());
    d[4] = magic;
    d[5..].copy_from_slice(&random.to_le_bytes());
    Rc4::new_no_discard(&Md5::digest(d))
}

/// Obfuscates a server UDP packet (`E3 op payload`) the server way; `to_server` picks the
/// direction (a client sends `true`).
pub fn encrypt_server_udp(packet: &[u8], key: u32, random: u16, to_server: bool) -> Vec<u8> {
    let magic = if to_server {
        MAGIC_UDP_CLIENTSERVER
    } else {
        MAGIC_UDP_SERVERCLIENT
    };
    let mut out = Vec::with_capacity(packet.len() + 8);
    out.push(0x01); // any marker but 0xE3
    out.extend_from_slice(&random.to_le_bytes());
    out.extend_from_slice(&MAGIC_UDP_SYNC_SERVER.to_le_bytes());
    out.push(0); // no padding
    out.extend_from_slice(packet);
    server_udp_rc4(key, magic, random).apply(&mut out[3..]);
    out
}

/// De-obfuscates a server-way datagram; `from_server` is the direction it travelled.
pub fn decrypt_server_udp(dgram: &[u8], key: u32, from_server: bool) -> Option<Vec<u8>> {
    if dgram.len() < 3 + 4 + 1 + 2 || dgram[0] == 0xE3 || key == 0 {
        return None;
    }
    let magic = if from_server {
        MAGIC_UDP_SERVERCLIENT
    } else {
        MAGIC_UDP_CLIENTSERVER
    };
    let random = u16::from_le_bytes([dgram[1], dgram[2]]);
    let mut body = dgram[3..].to_vec();
    server_udp_rc4(key, magic, random).apply(&mut body);
    if u32::from_le_bytes(body[..4].try_into().expect("4 bytes")) != MAGIC_UDP_SYNC_SERVER {
        return None;
    }
    let pad = (body[4] & 0x0F) as usize;
    body.get(5 + pad..)
        .filter(|b| !b.is_empty())
        .map(<[u8]>::to_vec)
}

/// eMule's per-IP verify key (`CPrefs::GetUDPVerifyKey`): derived from a
/// private random secret so it can be checked without storing state.
pub fn udp_verify_key(secret: u32, ip_host_order: u32) -> u32 {
    let buf = (u64::from(secret) << 32 | u64::from(ip_host_order)).to_le_bytes();
    let d = Md5::digest(buf);
    let w = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().expect("4 bytes"));
    ((w(0) ^ w(4) ^ w(8) ^ w(12)) % 0xFFFF_FFFE) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_udp_roundtrip() {
        let pkt = [0xE3, 0xA6, 1, 2, 3, 4, 5, 6, 7, 8];
        let enc = encrypt_server_udp(&pkt, 0xDEAD_BEEF, 4321, true);
        assert_ne!(enc[0], 0xE3);
        assert_eq!(decrypt_server_udp(&enc, 0xDEAD_BEEF, false).unwrap(), pkt);
        assert!(decrypt_server_udp(&enc, 0xDEAD_BEEF, true).is_none());
        assert!(decrypt_server_udp(&enc, 1, false).is_none());
        let back = encrypt_server_udp(&pkt, 7, 9, false);
        assert_eq!(decrypt_server_udp(&back, 7, true).unwrap(), pkt);
    }

    #[test]
    fn ed2k_udp_roundtrip() {
        let peer = Md4Hash::digest(b"peer");
        let ip: IpAddr = [1, 2, 3, 4].into();
        let pkt = [0xC5, 0x90, 1, 2, 3];
        let enc = encrypt_ed2k_udp(&pkt, &peer, ip, 0xC4, 777);
        assert!(!is_udp_protocol(enc[0]) && enc[0] & 1 == 1);
        assert_eq!(decrypt_ed2k_udp(&enc, &peer, ip).unwrap(), pkt);
        assert!(decrypt_ed2k_udp(&enc, &peer, [1, 2, 3, 5].into()).is_none());
        assert!(decrypt_ed2k_udp(&pkt, &peer, ip).is_none());
        let v6: IpAddr = "2001:4860::1".parse().unwrap();
        let enc = encrypt_ed2k_udp(&pkt, &peer, v6, 0xC4, 777);
        assert_eq!(decrypt_ed2k_udp(&enc, &peer, v6).unwrap(), pkt);
        assert!(decrypt_ed2k_udp(&enc, &peer, "2001:4860::2".parse().unwrap()).is_none());
    }

    #[test]
    fn rc4_known_vector_after_discard_roundtrips() {
        // RFC 6229, 40-bit key 0x0102030405, keystream at offset 1024.
        let mut a = Rc4::new(&[1, 2, 3, 4, 5]);
        let mut ks = [0u8; 4];
        a.apply(&mut ks);
        assert_eq!(ks, [0x30, 0xab, 0xbc, 0xc7]);
    }

    #[test]
    fn kad_datagram_roundtrip() {
        let pkt = [0xE4, 0x60];
        let id = [7u8; 16];
        let enc = encrypt_kad(&pkt, &KadKey::NodeId(id), 0, 1234, 0x55, 999);
        assert!(!is_udp_protocol(enc[0]));
        let dec = decrypt_kad(&enc, id, 42).unwrap();
        assert_eq!((dec.packet.as_slice(), dec.sender_key), (&pkt[..], 1234));
        let enc = encrypt_kad(&pkt, &KadKey::Receiver(42), 77, 0, 0x55, 1);
        let dec = decrypt_kad(&enc, id, 42).unwrap();
        assert_eq!((dec.packet.as_slice(), dec.receiver_key), (&pkt[..], 77));
        assert_eq!(decrypt_kad(&pkt, id, 42).unwrap().key, None);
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
