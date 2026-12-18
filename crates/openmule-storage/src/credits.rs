//! `clients.met`: the credit system database (bytes exchanged per user hash)
//! and the score ratio eMule derives from it.
//!
//! ```text
//! u8  version (0x12; 0x11 = pre-0.29a records without the public key)
//! u32 count
//! per record: u8[16] user hash, u32 uploaded_lo, u32 downloaded_lo, u32 last_seen,
//!             u32 uploaded_hi, u32 downloaded_hi, u16 reserved,
//!             [v0x12 only: u8 key_size, u8[80] secure-ident public key]
//! ```

use openmule_proto::io::Reader;
use openmule_proto::{Md4Hash, Writer};

use crate::{Error, Result};

pub const VERSION: u8 = 0x12;
pub const VERSION_29: u8 = 0x11;
const MAX_PUBKEY: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credit {
    pub user_hash: Md4Hash,
    /// Bytes we uploaded to this user.
    pub uploaded: u64,
    /// Bytes we downloaded from this user.
    pub downloaded: u64,
    pub last_seen: u32,
    /// RSA public key used by Secure User Identification (may be empty).
    pub public_key: Vec<u8>,
}

impl Credit {
    /// eMule's score modifier in `[1.0, 10.0]` (`CClientCredits::GetScoreRatio`),
    /// for a client whose secure identity is verified or not required.
    pub fn score_ratio(&self) -> f32 {
        let dl = self.downloaded as f32;
        if self.downloaded < 1_048_576 {
            return 1.0;
        }
        let r1 = if self.uploaded > 0 {
            dl * 2.0 / self.uploaded as f32
        } else {
            10.0
        };
        let r2 = (dl / 1_048_576.0 + 2.0).sqrt();
        let r3 = if self.downloaded < 9_646_899 {
            (dl - 1_048_576.0) / 8_598_323.0 * 2.34 + 1.0
        } else {
            10.0
        };
        r1.min(r2).min(r3).clamp(1.0, 10.0)
    }
}

pub fn parse(data: &[u8]) -> Result<Vec<Credit>> {
    let mut r = Reader::new(data);
    let v = r.u8()?;
    let rec = match v {
        VERSION => 16 + 4 * 5 + 2 + 1 + MAX_PUBKEY,
        VERSION_29 => 16 + 4 * 5 + 2,
        _ => return Err(Error::Unsupported(v)),
    };
    let n = r.u32()? as usize;
    if n.checked_mul(rec).is_none_or(|need| need > r.remaining()) {
        return Err(Error::Invalid("record count exceeds data"));
    }
    (0..n)
        .map(|_| {
            let user_hash = Md4Hash(r.array()?);
            let (ul, dl, seen, uh, dh) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
            r.skip(2)?;
            let mut public_key = Vec::new();
            if v == VERSION {
                let len = (r.u8()? as usize).min(MAX_PUBKEY);
                public_key = r.bytes(MAX_PUBKEY)?[..len].to_vec();
            }
            Ok(Credit {
                user_hash,
                uploaded: u64::from(uh) << 32 | u64::from(ul),
                downloaded: u64::from(dh) << 32 | u64::from(dl),
                last_seen: seen,
                public_key,
            })
        })
        .collect()
}

pub fn serialize(credits: &[Credit]) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    w.u8(VERSION).u32(credits.len() as u32);
    for c in credits {
        if c.public_key.len() > MAX_PUBKEY {
            return Err(Error::Invalid("public key longer than 80 bytes"));
        }
        let mut key = [0u8; MAX_PUBKEY];
        key[..c.public_key.len()].copy_from_slice(&c.public_key);
        w.bytes(&c.user_hash.0)
            .u32(c.uploaded as u32)
            .u32(c.downloaded as u32)
            .u32(c.last_seen)
            .u32((c.uploaded >> 32) as u32)
            .u32((c.downloaded >> 32) as u32)
            .u16(0)
            .u8(c.public_key.len() as u8)
            .bytes(&key);
    }
    Ok(w.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credit(up: u64, down: u64) -> Credit {
        Credit {
            user_hash: Md4Hash::digest(b"u"),
            uploaded: up,
            downloaded: down,
            last_seen: 0,
            public_key: vec![],
        }
    }

    #[test]
    fn roundtrip() {
        let mut c = credit(1 << 33, 12345);
        c.public_key = vec![1, 2, 3];
        let bytes = serialize(std::slice::from_ref(&c)).unwrap();
        assert_eq!(bytes.len(), 5 + 119);
        assert_eq!(parse(&bytes).unwrap(), [c]);
    }

    #[test]
    fn score_ratio_matches_emule() {
        assert_eq!(credit(0, 1000).score_ratio(), 1.0); // below 1 MiB
        assert_eq!(credit(0, 200 << 20).score_ratio(), 10.0); // capped
        // 100 MiB down, 100 MiB up: min(2.0, sqrt(102), 10) = 2.0
        assert!((credit(100 << 20, 100 << 20).score_ratio() - 2.0).abs() < 1e-6);
        // 9.2 MB down, nothing up: the linear ramp gives ~3.34.
        let r = credit(0, 9_646_898).score_ratio();
        assert!((r - 3.34).abs() < 0.01, "{r}");
    }

    #[test]
    fn rejects_truncated() {
        assert!(parse(&[VERSION, 1, 0, 0, 0, 0]).is_err());
    }
}
