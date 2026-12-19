//! eMule collections (`.emulecollection`): a named list of files to download
//! together. Binary form (version 1, or 2 for large files):
//!
//! ```text
//! u32 version, u32 header tag count, tags (FT_FILENAME = collection name,
//! FT_COLLECTIONAUTHOR, FT_COLLECTIONAUTHORKEY), u32 file count,
//! per file: u32 tag count, tags (FT_FILEHASH, FT_FILESIZE, FT_FILENAME, FT_AICH_HASH…)
//! [RSA signature of everything before it, when an author key is present]
//! ```
//! The text form is one `ed2k://` file link per line (`#` lines are comments).

use openmule_proto::Writer;
use openmule_proto::io::Reader;
use openmule_proto::link::{Ed2kLink, FileLink};
use openmule_proto::opcodes::ft;
use openmule_proto::tag::{self, Form, Tag, TagValue};

use crate::{Error, Result};

const VERSION_INITIAL: u32 = 1;
const VERSION_LARGEFILES: u32 = 2;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Collection {
    pub name: String,
    pub files: Vec<FileLink>,
}

/// Reads either form. shortcut: signed collections are read but their author
/// signature is not checked (eMule only uses it to show the author's name).
pub fn parse(data: &[u8]) -> Result<Collection> {
    binary(data).or_else(|_| text(data))
}

fn binary(data: &[u8]) -> Result<Collection> {
    let mut r = Reader::new(data);
    let v = r.u32()?;
    if v != VERSION_INITIAL && v != VERSION_LARGEFILES {
        return Err(Error::Unsupported(v as u8));
    }
    let mut c = Collection::default();
    for t in tag::read_list_u32(&mut r)? {
        if t.id_of() == Some(ft::FILENAME)
            && let Some(s) = t.as_str()
        {
            c.name = s.to_owned();
        }
    }
    let n = r.u32()?;
    if n as usize > r.remaining() / 4 {
        return Err(Error::Invalid("file count exceeds data"));
    }
    for _ in 0..n {
        let tags = tag::read_list_u32(&mut r)?;
        let get = |id| tags.iter().find(|t| t.id_of() == Some(id));
        let Some(TagValue::Hash(hash)) = get(ft::FILEHASH).map(|t| &t.value) else {
            continue;
        };
        c.files.push(FileLink {
            name: get(ft::FILENAME)
                .and_then(Tag::as_str)
                .unwrap_or_default()
                .to_owned(),
            size: get(ft::FILESIZE).and_then(Tag::as_u64).unwrap_or(0),
            hash: *hash,
            aich: get(ft::AICH_HASH)
                .and_then(Tag::as_str)
                .and_then(|s| s.parse().ok()),
            part_hashes: Vec::new(),
            sources: Vec::new(),
        });
    }
    Ok(c)
}

fn text(data: &[u8]) -> Result<Collection> {
    let text = std::str::from_utf8(data).map_err(|_| Error::Invalid("not a collection"))?;
    let files: Vec<FileLink> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| match l.parse::<Ed2kLink>() {
            Ok(Ed2kLink::File(f)) => Some(f),
            _ => None,
        })
        .collect();
    if files.is_empty() {
        return Err(Error::Invalid("no ed2k file links in the collection"));
    }
    Ok(Collection {
        name: String::new(),
        files,
    })
}

/// Writes the binary form (unsigned), as eMule does without an author key.
pub fn serialize(c: &Collection) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    let large = c.files.iter().any(|f| f.size > u64::from(u32::MAX));
    w.u32(if large {
        VERSION_LARGEFILES
    } else {
        VERSION_INITIAL
    });
    tag::write_list_u32(
        &mut w,
        &[Tag::id(ft::FILENAME, TagValue::Str(c.name.clone()))],
        Form::File,
    )?;
    w.u32(c.files.len() as u32);
    for f in &c.files {
        let mut tags = vec![
            Tag::id(ft::FILEHASH, TagValue::Hash(f.hash)),
            Tag::id(
                ft::FILESIZE,
                if f.size > u64::from(u32::MAX) {
                    TagValue::U64(f.size)
                } else {
                    TagValue::U32(f.size as u32)
                },
            ),
            Tag::id(ft::FILENAME, TagValue::Str(f.name.clone())),
        ];
        if let Some(a) = f.aich {
            tags.push(Tag::id(ft::AICH_HASH, TagValue::Str(a.to_string())));
        }
        tag::write_list_u32(&mut w, &tags, Form::File)?;
    }
    Ok(w.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openmule_proto::Md4Hash;

    fn file(name: &str, size: u64) -> FileLink {
        FileLink {
            name: name.into(),
            size,
            hash: Md4Hash::digest(name.as_bytes()),
            aich: None,
            part_hashes: Vec::new(),
            sources: Vec::new(),
        }
    }

    #[test]
    fn binary_and_text_forms() {
        let c = Collection {
            name: "Holiday".into(),
            files: vec![file("a.jpg", 1000), file("b.mkv", 5_000_000_000)],
        };
        assert_eq!(parse(&serialize(&c).unwrap()).unwrap(), c);
        let links = format!(
            "# my files\n{}\n\nnot a link\n{}\n",
            Ed2kLink::File(c.files[0].clone()),
            Ed2kLink::File(c.files[1].clone())
        );
        assert_eq!(parse(links.as_bytes()).unwrap().files, c.files);
        assert!(parse(b"\x07\0\0\0junk").is_err());
    }
}
