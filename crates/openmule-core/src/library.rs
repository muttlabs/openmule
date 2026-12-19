//! Shared files: folder scanning and hashing, cached in `known.met`.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use openmule_proto::opcodes::ft;
use openmule_proto::tag::{Tag, TagValue};
use openmule_proto::{Md4Hash, hash};
use openmule_storage::known_met::KnownFile;
use serde::Serialize;

use crate::Priority;

#[derive(Debug, Clone, Serialize)]
pub struct SharedFile {
    #[serde(serialize_with = "crate::util::ser_hash")]
    pub hash: Md4Hash,
    #[serde(skip)]
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    #[serde(skip)]
    pub part_hashes: Vec<Md4Hash>,
    pub uploaded: u64,
    pub requests: u32,
    pub accepted: u32,
    /// Upload priority (persisted in known.met).
    pub priority: Priority,
}

fn mtime(p: &Path) -> u32 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}

/// Regular, non-hidden files under `dirs` (recursively), skipping `exclude`.
pub fn list_files(dirs: &[PathBuf], exclude: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = dirs.to_vec();
    while let Some(d) = stack.pop() {
        if d == exclude {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(p),
                Ok(t) if t.is_file() => out.push(p),
                _ => {}
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Builds the shared file entry for `path`, reusing `known` hashes when the
/// name, size and modification time match; hashes the file otherwise (slow).
pub fn share(path: &Path, known: &mut Vec<KnownFile>) -> std::io::Result<SharedFile> {
    let meta = std::fs::metadata(path)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = meta.len();
    let mt = mtime(path);
    if let Some(k) = known
        .iter()
        .find(|k| k.mtime == mt && k.size() == Some(size) && k.name() == Some(&name))
    {
        return Ok(SharedFile {
            hash: k.hash,
            path: path.to_owned(),
            name,
            size,
            part_hashes: k.part_hashes.clone(),
            uploaded: k.all_time_uploaded(),
            requests: 0,
            accepted: 0,
            priority: k
                .tags
                .iter()
                .find(|t| t.id_of() == Some(ft::ULPRIORITY))
                .and_then(Tag::as_u64)
                .map_or(Priority::Auto, Priority::from_met),
        });
    }
    let h = hash::hash_reader(std::fs::File::open(path)?)?;
    let size_tag = if size > u64::from(u32::MAX) {
        TagValue::U64(size)
    } else {
        TagValue::U32(size as u32)
    };
    known.push(KnownFile {
        mtime: mt,
        hash: h.file,
        part_hashes: h.parts.clone(),
        tags: vec![
            Tag::id(ft::FILENAME, TagValue::Str(name.clone())),
            Tag::id(ft::FILESIZE, size_tag),
        ],
    });
    Ok(SharedFile {
        hash: h.file,
        path: path.to_owned(),
        name,
        size,
        part_hashes: h.parts,
        uploaded: 0,
        requests: 0,
        accepted: 0,
        priority: Priority::Auto,
    })
}
