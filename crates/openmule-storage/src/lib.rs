//! Readers and writers for the data files eMule and aMule keep in their
//! `config/` directory and temp folders.
//!
//! Functions are pure (`&[u8]` in, `Vec<u8>` out) so they are trivially
//! testable; the engine owns file I/O and atomic replacement. Only [`known2_met`]
//! reads from an open file, as it can be too large to load whole.

pub mod collection;
pub mod credits;
pub mod friends_met;
pub mod ipfilter;
pub mod known2_met;
pub mod known_met;
pub mod part_met;
pub mod server_met;

pub use openmule_proto::{Error, Result};

use openmule_proto::io::Reader;
use openmule_proto::{Md4Hash, Writer};

/// Reads `hash u8[16], count u16, count * u8[16]` (the on-disk MD4 hash set).
pub(crate) fn read_hashset(r: &mut Reader<'_>) -> Result<(Md4Hash, Vec<Md4Hash>)> {
    let file = Md4Hash(r.array()?);
    let n = r.u16()? as usize;
    if n * 16 > r.remaining() {
        return Err(Error::Invalid("hash set larger than data"));
    }
    let parts = (0..n)
        .map(|_| r.array().map(Md4Hash))
        .collect::<Result<_>>()?;
    Ok((file, parts))
}

pub(crate) fn write_hashset(w: &mut Writer, file: &Md4Hash, parts: &[Md4Hash]) {
    w.bytes(&file.0).u16(parts.len() as u16);
    for p in parts {
        w.bytes(&p.0);
    }
}
