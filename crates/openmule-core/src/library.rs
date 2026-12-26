//! Shared files: folder scanning and hashing, cached in `known.met`.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use openmule_proto::aich::AichHash;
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
    /// AICH master hash; the block hashes live in the engine (known2_64.met).
    #[serde(serialize_with = "ser_aich")]
    pub aich: Option<AichHash>,
    /// Modification time when hashed; another one means the file changed since.
    #[serde(skip)]
    pub mtime: u32,
}

fn ser_aich<S: serde::Serializer>(a: &Option<AichHash>, s: S) -> Result<S::Ok, S::Error> {
    match a {
        Some(h) => s.serialize_str(&h.to_string()),
        None => s.serialize_none(),
    }
}

/// How old a file's modification time must be before it is hashed.
const SETTLE: std::time::Duration = std::time::Duration::from_secs(2);

pub(crate) fn mtime(p: &Path) -> u32 {
    std::fs::metadata(p).map_or(0, |m| mtime_of(&m))
}

pub(crate) fn mtime_of(m: &std::fs::Metadata) -> u32 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}

/// Folders that systems and NAS boxes keep in the root of a disk or share: recycle bins,
/// thumbnails and the like. The user shares a disk, not what they deleted from it.
const SYSTEM_DIRS: [&str; 7] = [
    "$RECYCLE.BIN",
    "RECYCLER",
    "System Volume Information",
    "lost+found",
    "#recycle",
    "@Recycle",
    "@eaDir",
];

/// Regular, non-hidden files under `dirs` (recursively), skipping `exclude`, system folders
/// and the unfinished downloads of other clients.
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
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || SYSTEM_DIRS.iter().any(|s| name.eq_ignore_ascii_case(s)) {
                continue;
            }
            let part = name.strip_suffix(".bak").unwrap_or(&name);
            if part.ends_with(".part.met")
                || (part.ends_with(".part") && d.join(format!("{part}.met")).exists())
            {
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

/// Builds the shared file entry for `path`, reusing the hashes `known` finds for its
/// name, size and modification time when its AICH set is in `aich_sets`; hashes the
/// file otherwise (slow). A fresh AICH set is returned to store; [`remember`] that file.
pub fn share(
    path: &Path,
    known: impl FnOnce(&str, u64, u32) -> Option<KnownFile>,
    aich_sets: &std::collections::HashSet<AichHash>,
) -> std::io::Result<(SharedFile, Option<Vec<AichHash>>)> {
    // Modification times count in seconds (two on FAT): a file written in the same tick
    // as we look at it could change again without its time moving, so we wait until its
    // time is in the past. A later write then always gets a later time.
    let meta = loop {
        let meta = std::fs::metadata(path)?;
        match meta.modified().map(|t| t.elapsed()) {
            Ok(Ok(age)) if age < SETTLE => std::thread::sleep(SETTLE - age),
            _ => break meta,
        }
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = meta.len();
    let mt = mtime_of(&meta);
    if let Some(k) = known(&name, size, mt)
        && let Some(aich) = known_aich(&k).filter(|a| aich_sets.contains(a))
    {
        return Ok((
            SharedFile {
                hash: k.hash,
                path: path.to_owned(),
                name,
                size,
                uploaded: k.all_time_uploaded(),
                requests: 0,
                accepted: 0,
                priority: known_priority(&k),
                part_hashes: k.part_hashes,
                aich: Some(aich),
                mtime: mt,
            },
            None,
        ));
    }
    let (h, aich, leaves) = hash::hash_reader_aich(std::fs::File::open(path)?)?;
    Ok((
        SharedFile {
            hash: h.file,
            path: path.to_owned(),
            name,
            size,
            part_hashes: h.parts,
            uploaded: 0,
            requests: 0,
            accepted: 0,
            priority: Priority::Auto,
            aich: Some(aich),
            mtime: mt,
        },
        Some(leaves),
    ))
}

/// The entry of `known` for a file with this name, size and modification time.
pub fn find<'a>(
    known: &'a mut [KnownFile],
    name: &str,
    size: u64,
    mtime: u32,
) -> Option<&'a mut KnownFile> {
    known
        .iter_mut()
        .find(|k| k.mtime == mtime && k.size() == Some(size) && k.name() == Some(name))
}

/// Records a file just hashed in `known`, and gives it the statistics and settings an
/// entry without AICH (eMule before 0.44, or our own older runs) had for it.
pub fn remember(known: &mut Vec<KnownFile>, f: &mut SharedFile) {
    let entry = match find(known, &f.name, f.size, f.mtime) {
        Some(k) if k.hash == f.hash => k,
        _ => {
            let size_tag = if f.size > u64::from(u32::MAX) {
                TagValue::U64(f.size)
            } else {
                TagValue::U32(f.size as u32)
            };
            known.push(KnownFile {
                mtime: f.mtime,
                hash: f.hash,
                part_hashes: f.part_hashes.clone(),
                tags: vec![
                    Tag::id(ft::FILENAME, TagValue::Str(f.name.clone())),
                    Tag::id(ft::FILESIZE, size_tag),
                ],
            });
            known.last_mut().expect("just pushed")
        }
    };
    entry.tags.retain(|t| t.id_of() != Some(ft::AICH_HASH));
    if let Some(a) = f.aich {
        entry
            .tags
            .push(Tag::id(ft::AICH_HASH, TagValue::Str(a.to_string())));
    }
    f.uploaded = entry.all_time_uploaded();
    f.priority = known_priority(entry);
}

fn known_priority(k: &KnownFile) -> Priority {
    k.tags
        .iter()
        .find(|t| t.id_of() == Some(ft::ULPRIORITY))
        .and_then(Tag::as_u64)
        .map_or(Priority::Auto, Priority::from_met)
}

/// The AICH master hash a known.met entry carries (base32 string tag).
fn known_aich(k: &KnownFile) -> Option<AichHash> {
    k.tags
        .iter()
        .find(|t| t.id_of() == Some(ft::AICH_HASH))
        .and_then(Tag::as_str)
        .and_then(|s| s.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rewrite_right_after_hashing_moves_the_mtime() {
        let dir = std::env::temp_dir().join(format!("om-settle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fresh.bin");
        std::fs::write(&path, b"first").unwrap();
        let (f, _) = share(&path, |_, _, _| None, &Default::default()).unwrap();
        std::fs::write(&path, b"other").unwrap();
        assert_ne!(mtime(&path), f.mtime, "same-second rewrite went unseen");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_files_skips_hidden_and_excluded() {
        let root = std::env::temp_dir().join(format!("om-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let temp = root.join("temp");
        for d in [
            root.join("a/b"),
            root.join(".hidden"),
            root.join("$Recycle.Bin/S-1"),
            root.join("emule"),
            temp.clone(),
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        for f in [
            "one.txt",
            "a/b/two.txt",
            ".dot",
            ".hidden/x.txt",
            "temp/001.part",
            "$Recycle.Bin/S-1/deleted.txt",
            "emule/002.part",
            "emule/002.part.met",
            "emule/002.part.met.bak",
            "emule/mine.part",
        ] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        let got = list_files(&[root.clone(), root.clone()], &temp);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            got,
            ["a/b/two.txt", "emule/mine.part", "one.txt"].map(|f| root.join(f))
        );
    }
}
