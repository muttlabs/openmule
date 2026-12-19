//! `known2_64.met`: the AICH hash sets of shared files (eMule's format).
//!
//! ```text
//! u8 version (0x02)
//! per set: u8[20] master hash, u32 count, count * u8[20] block hashes
//! ```
//! eMule appends sets as files get hashed; a master hash may repeat.

use openmule_proto::Writer;
use openmule_proto::aich::AichHash;
use openmule_proto::io::Reader;

use crate::{Error, Result};

pub const VERSION: u8 = 0x02;

/// Every hash set, in file order (a truncated tail is ignored, as eMule does).
pub fn parse(data: &[u8]) -> Result<Vec<(AichHash, Vec<AichHash>)>> {
    let mut r = Reader::new(data);
    let v = r.u8()?;
    if v != VERSION {
        return Err(Error::Unsupported(v));
    }
    let mut out = Vec::new();
    while r.remaining() >= 24 {
        let root = AichHash(r.array()?);
        let n = r.u32()? as usize;
        if n.checked_mul(20).is_none_or(|need| need > r.remaining()) {
            break;
        }
        let leaves = (0..n)
            .map(|_| r.array().map(AichHash))
            .collect::<Result<_>>()?;
        out.push((root, leaves));
    }
    Ok(out)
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

    #[test]
    fn roundtrip_and_truncated_tail() {
        let a = (
            AichHash([1; 20]),
            vec![AichHash([2; 20]), AichHash([3; 20])],
        );
        let b = (AichHash([4; 20]), vec![AichHash([5; 20])]);
        let mut data = header();
        data.extend(entry(&a.0, &a.1));
        data.extend(entry(&b.0, &b.1));
        assert_eq!(parse(&data).unwrap(), [a.clone(), b]);
        data.truncate(data.len() - 5);
        assert_eq!(parse(&data).unwrap(), [a]);
        assert!(parse(&[1]).is_err());
    }
}
