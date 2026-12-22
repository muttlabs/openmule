//! Secure User Identification: eMule's RSA-384 identity that proves a client owns its
//! user hash, so nobody can claim someone else's credits. Keys are interchangeable with
//! eMule's `cryptkey.dat` (base64 PKCS#8); public keys travel as X.509 DER.

use std::path::Path;

use base64ct::{Base64, Encoding};
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey};
use rsa::{Pkcs1v15Sign, RsaPrivateKey, RsaPublicKey};
use sha1::{Digest, Sha1};

/// eMule's `RSAKEYSIZE`.
const KEY_BITS: usize = 384;
/// eMule's `MAXPUBKEYSIZE`.
pub const MAX_KEY_LEN: usize = 80;

/// `OP_SECIDENTSTATE` requests.
pub const SIGNATURE_NEEDED: u8 = 1;
pub const KEY_AND_SIGNATURE_NEEDED: u8 = 2;
/// Which IP a v2 signature covers (`CRYPT_CIP_*`): the verifier's or the signer's.
pub const CIP_REMOTE: u8 = 10;
pub const CIP_LOCAL: u8 = 20;

/// SHA-1 DigestInfo prefix for PKCS#1 v1.5 (Crypto++'s RSASSA_PKCS1v15_SHA).
fn scheme() -> Pkcs1v15Sign {
    Pkcs1v15Sign {
        hash_len: Some(20),
        prefix: Box::new([
            0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04,
            0x14,
        ]),
    }
}

pub struct Identity {
    key: RsaPrivateKey,
    /// Our public key as peers receive it.
    pub public: Vec<u8>,
}

impl Identity {
    /// Loads `cryptkey.dat` from `dir`, creating it on first use.
    pub fn load(dir: &Path) -> std::io::Result<Self> {
        let path = dir.join("cryptkey.dat");
        let key = match std::fs::read_to_string(&path) {
            Ok(text) => {
                let clean: String = text.split_whitespace().collect();
                let der = Base64::decode_vec(&clean).map_err(std::io::Error::other)?;
                RsaPrivateKey::from_pkcs8_der(&der).map_err(std::io::Error::other)?
            }
            // Any other error must not replace the identity peers know us by.
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            Err(_) => {
                let key = RsaPrivateKey::new(&mut rsa::rand_core::OsRng, KEY_BITS)
                    .map_err(std::io::Error::other)?;
                let der = key.to_pkcs8_der().map_err(std::io::Error::other)?;
                crate::util::write_atomic(&path, Base64::encode_string(der.as_bytes()).as_bytes())?;
                key
            }
        };
        let public = RsaPublicKey::from(&key)
            .to_public_key_der()
            .map_err(std::io::Error::other)?
            .into_vec();
        Ok(Self { key, public })
    }

    /// Signs the peer's public key and its challenge (`OP_SIGNATURE`). `ip` is the v2
    /// address and its kind.
    pub fn sign(&self, their_key: &[u8], challenge: u32, ip: Option<(u32, u8)>) -> Vec<u8> {
        let digest = Sha1::digest(message(their_key, challenge, ip));
        self.key.sign(scheme(), &digest).unwrap_or_default()
    }
}

/// Checks a peer's signature over our public key and the challenge we sent.
pub fn verify(
    their_key: &[u8],
    sig: &[u8],
    our_key: &[u8],
    challenge: u32,
    ip: Option<(u32, u8)>,
) -> bool {
    let Ok(key) = RsaPublicKey::from_public_key_der(their_key) else {
        return false;
    };
    let digest = Sha1::digest(message(our_key, challenge, ip));
    key.verify(scheme(), &digest, sig).is_ok()
}

fn message(key: &[u8], challenge: u32, ip: Option<(u32, u8)>) -> Vec<u8> {
    let mut m = key.to_vec();
    m.extend_from_slice(&challenge.to_le_bytes());
    if let Some((ip, kind)) = ip {
        m.extend_from_slice(&ip.to_le_bytes());
        m.push(kind);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_persist_and_signatures_verify() {
        let dir = std::env::temp_dir().join(format!("om-sui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = Identity::load(&dir).unwrap();
        assert!(a.public.len() <= MAX_KEY_LEN, "{}", a.public.len());
        let again = Identity::load(&dir).unwrap();
        assert_eq!(a.public, again.public);
        let b_dir = dir.join("b");
        std::fs::create_dir_all(&b_dir).unwrap();
        let b = Identity::load(&b_dir).unwrap();
        // A signs B's key with B's challenge; B checks it.
        let ip = Some((0x0403_0201, CIP_LOCAL));
        let sig = a.sign(&b.public, 1234, ip);
        assert!(verify(&a.public, &sig, &b.public, 1234, ip));
        assert!(!verify(&a.public, &sig, &b.public, 1235, ip));
        assert!(!verify(&b.public, &sig, &b.public, 1234, ip));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
