use std::io::Write;
use std::ops::Range;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Writes `path` via a temporary file + rename so a crash never leaves it half written.
/// Owner-only on Unix: these files hold API tokens, the identity key and credits.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    // Its own temporary file: two writers of one path must not mix their data.
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("{n}.tmp"));
    // A leftover from a crash would keep its old mode.
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let res = opts.open(&tmp).and_then(|mut f| {
        f.write_all(data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    });
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Serde helper: hashes as lowercase hex strings.
pub fn ser_hash<S: serde::Serializer>(
    h: &openmule_proto::Md4Hash,
    s: S,
) -> Result<S::Ok, S::Error> {
    s.collect_str(h)
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("OS random source");
    b
}

pub fn random_u32() -> u32 {
    u32::from_le_bytes(random_bytes())
}

pub fn unix_now() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}

/// Sorted, non-overlapping half-open ranges of missing bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gaps(pub Vec<Range<u64>>);

impl Gaps {
    pub fn full(size: u64) -> Self {
        Self(if size > 0 { vec![0..size] } else { Vec::new() })
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn missing(&self) -> u64 {
        self.0.iter().map(|g| g.end - g.start).sum()
    }

    /// Marks `r` as received.
    pub fn fill(&mut self, r: Range<u64>) {
        let mut out = Vec::with_capacity(self.0.len() + 1);
        for g in self.0.drain(..) {
            if g.end <= r.start || g.start >= r.end {
                out.push(g);
                continue;
            }
            if g.start < r.start {
                out.push(g.start..r.start);
            }
            if g.end > r.end {
                out.push(r.end..g.end);
            }
        }
        self.0 = out;
    }

    /// Marks `r` as missing again (e.g. a corrupt part).
    pub fn add(&mut self, r: Range<u64>) {
        self.0.push(r);
        self.0.sort_by_key(|g| g.start);
        let mut out: Vec<Range<u64>> = Vec::with_capacity(self.0.len());
        for g in self.0.drain(..) {
            match out.last_mut() {
                Some(last) if g.start <= last.end => last.end = last.end.max(g.end),
                _ => out.push(g),
            }
        }
        self.0 = out;
    }

    /// Whether any byte of `r` is missing.
    pub fn intersects(&self, r: &Range<u64>) -> bool {
        self.0.iter().any(|g| g.start < r.end && g.end > r.start)
    }

    /// Missing sub-ranges of `r`.
    pub fn within(&self, r: Range<u64>) -> impl Iterator<Item = Range<u64>> + '_ {
        self.0
            .iter()
            .filter(move |g| g.start < r.end && g.end > r.start)
            .map(move |g| g.start.max(r.start)..g.end.min(r.end))
    }
}

/// Standard base64, for binary payloads in the JSON API (collections).
pub fn to_base64(b: &[u8]) -> String {
    use base64ct::Encoding;
    base64ct::Base64::encode_string(b)
}

pub fn from_base64(s: &str) -> Result<Vec<u8>, String> {
    use base64ct::Encoding;
    base64ct::Base64::decode_vec(s.trim()).map_err(|_| "invalid base64".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn atomic_writes_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("om-atomic-{}", random_u32()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("secret.toml");
        write_atomic(&p, b"a").unwrap();
        write_atomic(&p, b"b").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"b");
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn concurrent_atomic_writes_never_mix() {
        let dir = std::env::temp_dir().join(format!("om-atomic2-{}", random_u32()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("f.met");
        std::thread::scope(|s| {
            for b in 0..8u8 {
                let p = &p;
                s.spawn(move || write_atomic(p, &vec![b; 100_000]).unwrap());
            }
        });
        let got = std::fs::read(&p).unwrap();
        assert!(got.len() == 100_000 && got.iter().all(|b| *b == got[0]));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no leftovers");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fill_and_add() {
        let mut g = Gaps::full(100);
        g.fill(10..20);
        g.fill(0..5);
        assert_eq!(g.0, [5..10, 20..100]);
        assert!(g.intersects(&(8..12)) && !g.intersects(&(10..20)));
        g.add(8..30);
        assert_eq!(g.0, [5..100]);
        g.fill(0..100);
        assert!(g.is_empty());
        let g = Gaps(vec![5..10, 20..30]);
        assert_eq!(g.within(8..25).collect::<Vec<_>>(), [8..10, 20..25]);
    }
}
