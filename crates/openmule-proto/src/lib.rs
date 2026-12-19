//! eD2K wire format primitives shared by every openmule component.
//!
//! Byte layouts follow eMule (0.72a community) and aMule (3.x); see
//! `docs/protocol/` for the prose description and upstream references.

pub mod aich;
pub mod crypt;
pub mod hash;
pub mod io;
pub mod link;
pub mod msg;
pub mod opcodes;
pub mod packet;
pub mod tag;

pub use aich::{AichHash, AichHasher};
pub use hash::{Ed2kHasher, FileHashes, Md4Hash};
pub use io::{Reader, Writer};

/// eD2K part ("chunk") size: the unit of MD4 part hashes and of source availability.
pub const PARTSIZE: u64 = 9_728_000;
/// eMule block size: the unit of block requests and of AICH leaf hashes (180 KiB).
pub const EMBLOCKSIZE: u64 = 184_320;
/// Largest file the network supports (256 GiB, eMule's `MAX_EMULE_FILE_SIZE`).
pub const MAX_FILE_SIZE: u64 = 0x40_0000_0000;
/// Files above this size need 64-bit size tags / `_I64` opcodes.
pub const OLD_MAX_FILE_SIZE: u64 = 4_290_048_000;

/// Errors produced while decoding wire or file data.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("unexpected end of data (needed {needed} more bytes)")]
    Eof { needed: usize },
    #[error("invalid data: {0}")]
    Invalid(&'static str),
    #[error("unsupported version or type 0x{0:02x}")]
    Unsupported(u8),
    #[error("packet too large: {0} bytes")]
    TooLarge(usize),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Lower-case hex encoding (no dependency needed for 16/20-byte hashes).
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn from_hex<const N: usize>(s: &str) -> Result<[u8; N]> {
    let s = s.as_bytes();
    if s.len() != N * 2 {
        return Err(Error::Invalid("hex length"));
    }
    let nib = |c: u8| match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        b'A'..=b'F' => Ok(c - b'A' + 10),
        _ => Err(Error::Invalid("hex digit")),
    };
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = nib(s[2 * i])? << 4 | nib(s[2 * i + 1])?;
    }
    Ok(out)
}
