//! Several files as one ZIP, written while it is sent and stored as they are: films and
//! music don't shrink, and the total is known beforehand, so the browser shows progress.

use std::io::Error;
use std::path::PathBuf;

use axum::body::Bytes;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;

pub struct File {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

const MAX32: u64 = 0xffff_ffff;

fn put(v: &mut Vec<u8>, n: u64, bytes: usize) {
    v.extend(&n.to_le_bytes()[..bytes]);
}

/// The part both headers share: version, flags (sizes come after the data, UTF-8 name),
/// stored, no date.
fn common(v: &mut Vec<u8>, long: bool) {
    put(v, if long { 45 } else { 20 }, 2);
    put(v, 0x0808, 2);
    put(v, 0, 2);
    put(v, 0, 2);
    put(v, 0x21, 2); // 1 January 1980, the first there is
}

pub fn local(name: &str, size: u64) -> Vec<u8> {
    let long = size >= MAX32;
    let mut v = b"PK\x03\x04".to_vec();
    common(&mut v, long);
    put(&mut v, 0, 4);
    put(&mut v, if long { MAX32 << 32 | MAX32 } else { 0 }, 8);
    put(&mut v, name.len() as u64, 2);
    put(&mut v, if long { 20 } else { 0 }, 2);
    v.extend(name.as_bytes());
    if long {
        // Tells readers that the sizes after the data take eight bytes.
        put(&mut v, 1, 2);
        put(&mut v, 16, 2);
        v.extend([0; 16]);
    }
    v
}

fn after(crc: u32, size: u64) -> Vec<u8> {
    let mut v = b"PK\x07\x08".to_vec();
    put(&mut v, crc.into(), 4);
    let n = if size >= MAX32 { 8 } else { 4 };
    put(&mut v, size, n);
    put(&mut v, size, n);
    v
}

pub fn central(name: &str, crc: u32, size: u64, at: u64) -> Vec<u8> {
    let (long, far) = (size >= MAX32, at >= MAX32);
    let mut extra = Vec::new();
    if long {
        put(&mut extra, size, 8);
        put(&mut extra, size, 8);
    }
    if far {
        put(&mut extra, at, 8);
    }
    if !extra.is_empty() {
        let mut head = Vec::new();
        put(&mut head, 1, 2);
        put(&mut head, extra.len() as u64, 2);
        extra.splice(0..0, head);
    }
    let mut v = b"PK\x01\x02".to_vec();
    put(&mut v, 45, 2);
    common(&mut v, long || far);
    put(&mut v, crc.into(), 4);
    put(&mut v, size.min(MAX32), 4);
    put(&mut v, size.min(MAX32), 4);
    put(&mut v, name.len() as u64, 2);
    put(&mut v, extra.len() as u64, 2);
    v.extend([0; 10]);
    put(&mut v, at.min(MAX32), 4);
    v.extend(name.as_bytes());
    v.extend(extra);
    v
}

/// The end of the archive: `count` entries whose directory of `size` bytes is at `at`.
/// `count` stays under 65535 (see `MAX_FILES`).
pub fn end(count: u64, at: u64, size: u64) -> Vec<u8> {
    let mut v = Vec::new();
    if at >= MAX32 {
        v.extend(b"PK\x06\x06");
        put(&mut v, 44, 8);
        put(&mut v, 45, 2);
        put(&mut v, 45, 2);
        put(&mut v, 0, 8);
        put(&mut v, count, 8);
        put(&mut v, count, 8);
        put(&mut v, size, 8);
        put(&mut v, at, 8);
        v.extend(b"PK\x06\x07");
        put(&mut v, 0, 4);
        put(&mut v, at + size, 8);
        put(&mut v, 1, 4);
    }
    v.extend(b"PK\x05\x06");
    put(&mut v, 0, 4);
    put(&mut v, count, 2);
    put(&mut v, count, 2);
    put(&mut v, size, 4);
    put(&mut v, at.min(MAX32), 4);
    put(&mut v, 0, 2);
    v
}

/// The archive's exact length.
pub fn len(files: &[File]) -> u64 {
    let (mut at, mut dir) = (0, 0);
    for f in files {
        dir += central(&f.name, 0, f.size, at).len() as u64;
        at += (local(&f.name, f.size).len() + after(0, f.size).len()) as u64 + f.size;
    }
    at + dir + end(files.len() as u64, at, dir).len() as u64
}

/// Gives equal names a number, as two files with one name overwrite each other.
pub fn unique_names(files: &mut [File]) {
    let mut seen = std::collections::HashSet::new();
    for f in files {
        let (stem, ext) = match f.name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
            _ => (f.name.clone(), String::new()),
        };
        let mut n = 1;
        while !seen.insert(f.name.to_lowercase()) {
            n += 1;
            f.name = format!("{stem} ({n}){ext}");
        }
    }
}

/// Writes the archive to `tx`; an error (or nobody listening) ends it early.
pub async fn write(files: Vec<File>, tx: mpsc::Sender<Result<Bytes, Error>>) {
    if let Err(Some(e)) = write_all(files, &tx).await {
        let _ = tx.send(Err(e)).await;
    }
}

/// `Err(None)`: the browser left.
async fn write_all(
    files: Vec<File>,
    tx: &mpsc::Sender<Result<Bytes, Error>>,
) -> Result<(), Option<Error>> {
    let send = async |b: Vec<u8>| tx.send(Ok(b.into())).await.map_err(|_| None);
    let (mut at, mut dir) = (0, Vec::new());
    let count = files.len() as u64;
    for f in files {
        let head = local(&f.name, f.size);
        let start = at;
        at += head.len() as u64;
        send(head).await?;
        let mut data = tokio::fs::File::open(&f.path).await?.take(f.size);
        let mut crc = flate2::Crc::new();
        loop {
            let mut buf = Vec::with_capacity(256 << 10);
            if data.read_buf(&mut buf).await? == 0 {
                break;
            }
            crc.update(&buf);
            send(buf).await?;
        }
        if data.limit() > 0 {
            return Err(Some(Error::other(format!("{} got shorter", f.name))));
        }
        let tail = after(crc.sum(), f.size);
        at += f.size + tail.len() as u64;
        send(tail).await?;
        dir.extend(central(&f.name, crc.sum(), f.size, start));
    }
    let tail = end(count, at, dir.len() as u64);
    dir.extend(tail);
    send(dir).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_length_is_exact() {
        let path = std::env::temp_dir().join(format!("om-zip-{}", std::process::id()));
        std::fs::write(&path, b"hello").unwrap();
        let file = |name: &str| File {
            path: path.clone(),
            name: name.into(),
            size: 5,
        };
        let mut files = vec![file("a.txt"), file("A.txt"), file("ñ")];
        unique_names(&mut files);
        assert_eq!(files[1].name, "A (2).txt");
        let want = len(&files);
        let (tx, mut rx) = mpsc::channel(64);
        write(files, tx).await;
        let mut all = Vec::new();
        while let Some(b) = rx.recv().await {
            all.extend(b.unwrap());
        }
        let _ = std::fs::remove_file(&path);
        assert_eq!(all.len() as u64, want);
        let l = crate::archive::list(std::io::Cursor::new(&all)).unwrap();
        assert_eq!(l.entries.len(), 3);
        let out = crate::archive::unzip(&all, 15).unwrap();
        assert_eq!(out[1], ("A (2).txt".into(), b"hello".to_vec()));
        assert!(crate::archive::unzip(&all, 14).is_err(), "too big");
        let i = all.windows(5).position(|w| w == b"hello").unwrap();
        all[i] = b'j';
        assert!(crate::archive::unzip(&all, 15).is_err(), "damaged");
        // Past 4 GB everything needs its long form.
        let mut big = [file("a"), file("b")];
        big[0].size = 5 << 30;
        let sizes = 5 * (1 << 30) + 5;
        let heads = (30 + 1 + 20 + 24) + (30 + 1 + 16);
        let dir = (46 + 1 + 20) + (46 + 1 + 12);
        assert_eq!(len(&big), sizes + heads + dir + 56 + 20 + 22);
    }
}
