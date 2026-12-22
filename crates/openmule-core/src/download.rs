//! An unfinished download: `NNN.part` (data) + `NNN.part.met` (metadata),
//! the same layout eMule and aMule use, so temp folders can be migrated.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::SocketAddrV4;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Instant;

use openmule_proto::aich::{self, AichHash};
use openmule_proto::hash::{hash_from_parts, part_hash_count};
use openmule_proto::opcodes::ft;
use openmule_proto::tag::{Tag, TagName, TagValue};

/// part.met tag with the category name (eMule keeps unknown named tags).
const CATEGORY_TAG: &[u8] = b"openmule_category";
use openmule_proto::{EMBLOCKSIZE, Md4Hash, PARTSIZE};
use openmule_storage::part_met::{self, PartMet};
use serde::Serialize;

use crate::Priority;
use crate::util::{Gaps, unix_now, write_atomic};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    /// Not contacted yet / waiting for the next attempt.
    Idle,
    Connecting,
    /// Asked for the file, waiting for the answer.
    Asking,
    /// In the remote upload queue.
    Queued,
    Downloading,
    /// Has no part we still need.
    NoNeededParts,
    /// Unreachable or refused; retried later.
    Failed,
}

/// How a download picks its next part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChunkSelection {
    /// Finish started parts, then the rarest: completes parts quickly to share them.
    #[default]
    Rarest,
    /// Always the rarest part, started or not: spreads rare parts across the network.
    Spread,
    /// In file order: for watching while downloading.
    Sequential,
}

#[derive(Debug, Clone)]
pub struct Source {
    pub client_id: u32,
    pub port: u16,
    /// Server the low-ID source is connected to (callback goes through it).
    pub server: Option<SocketAddrV4>,
    pub user_hash: Option<Md4Hash>,
    /// Known by its IPv6 alone (server sentinel, Kad `ip6`): dialed there.
    pub ipv6: Option<std::net::Ipv6Addr>,
    pub obfuscation: bool,
    pub state: SourceState,
    pub next_try: Instant,
    pub queue_rank: u16,
    pub software: String,
    /// Parts the source has (`None` = complete file).
    pub parts: Option<Vec<bool>>,
    pub failures: u32,
    /// Firewalled Kad source: its buddy's UDP address and buddy ID.
    pub buddy: Option<(SocketAddrV4, [u8; 16])>,
    /// Firewalled Kad source that speaks NAT-T: its Kad UDP endpoint, met through its buddy.
    pub kad_addr: Option<SocketAddrV4>,
    /// Endpoints earlier Kad records of the source named, newest first (at most 3):
    /// nodes hand out stale records for hours after a restart.
    pub kad_former: Vec<SocketAddrV4>,
    /// Firewalled Kad source with an open UDP port (type 6): its IP; we ask it over UDP
    /// (`udp_port`) to connect to us.
    pub direct: Option<std::net::Ipv4Addr>,
    /// The source's eD2K UDP port and UDP version (reasks need both).
    pub udp_port: u16,
    pub udp_version: u32,
    /// A UDP reask is waiting for its answer since then.
    pub reask_sent: Option<Instant>,
    /// UDP reasks to this source went unanswered: use TCP.
    pub udp_failed: bool,
}

impl Source {
    pub fn new(client_id: u32, port: u16) -> Self {
        Self {
            client_id,
            port,
            server: None,
            user_hash: None,
            ipv6: None,
            obfuscation: false,
            state: SourceState::Idle,
            next_try: Instant::now(),
            queue_rank: 0,
            software: String::new(),
            parts: None,
            failures: 0,
            buddy: None,
            kad_addr: None,
            kad_former: Vec::new(),
            direct: None,
            udp_port: 0,
            udp_version: 0,
            reask_sent: None,
            udp_failed: false,
        }
    }
}

impl Source {
    /// Takes the Kad endpoint the latest record names, keeping the one it replaces.
    pub fn set_kad_addr(&mut self, a: Option<SocketAddrV4>) {
        if let Some(old) = self.kad_addr.filter(|o| Some(*o) != a) {
            self.kad_former.retain(|f| *f != old && Some(*f) != a);
            self.kad_former.insert(0, old);
            self.kad_former.truncate(3);
        }
        self.kad_addr = a;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Downloading,
    Paused,
    /// Verifying / moving to the incoming folder.
    Completing,
    Complete,
    Error,
}

pub struct Download {
    pub hash: Md4Hash,
    pub name: String,
    pub size: u64,
    pub part_hashes: Vec<Md4Hash>,
    pub gaps: Gaps,
    /// Byte ranges another session is fetching right now.
    pub reserved: Vec<Range<u64>>,
    pub status: Status,
    pub met_path: PathBuf,
    pub data_path: PathBuf,
    /// Keyed by (client id, port).
    pub sources: HashMap<(u32, u16), Source>,
    pub corrupted_parts: u32,
    pub dirty: bool,
    pub added: u32,
    pub error: Option<String>,
    /// Bytes received since the engine last computed the rate.
    pub rate_bytes: u64,
    pub rate: u64,
    pub last_source_ask: Option<Instant>,
    /// Complete parts whose hash is being checked off the engine lock.
    pub verifying: Vec<u64>,
    pub priority: Priority,
    /// Fetch the first and last parts, then the rest in order, so the file
    /// can be previewed (played) while it downloads.
    pub preview: bool,
    /// Category name ("" = none).
    pub category: String,
    /// Trusted AICH master hash (from the link, or agreed on by many sources).
    pub aich: Option<AichHash>,
    /// Master hashes sources reported, by IP, until one is trusted.
    pub aich_votes: HashMap<std::net::IpAddr, AichHash>,
    /// Corrupt parts to repair with AICH recovery data; `true` = asked.
    pub aich_pending: std::collections::BTreeMap<u64, bool>,
    /// Who sent each AICH block (by start offset) of unverified parts.
    pub senders: HashMap<u64, Vec<std::net::IpAddr>>,
}

/// eMule trusts a source-reported AICH hash once this many IPs report one…
const AICH_MIN_VOTES: usize = 10;
/// …and at least this share of them agree.
const AICH_MIN_PERCENT: usize = 92;

impl Download {
    pub fn part_count(&self) -> u64 {
        self.size.div_ceil(PARTSIZE).max(1)
    }

    pub fn part_range(&self, i: u64) -> Range<u64> {
        i * PARTSIZE..((i + 1) * PARTSIZE).min(self.size)
    }

    /// Whether a part hash set is needed and still missing.
    pub fn needs_hashset(&self) -> bool {
        part_hash_count(self.size) > 0 && self.part_hashes.is_empty()
    }

    pub fn set_hashset(&mut self, parts: Vec<Md4Hash>) -> bool {
        if parts.len() as u64 != part_hash_count(self.size) || hash_from_parts(&parts) != self.hash
        {
            return false;
        }
        self.part_hashes = parts;
        // Nothing could be checked before: the caller checks what we already have.
        self.verifying = (0..self.part_count())
            .filter(|&i| !self.gaps.intersects(&self.part_range(i)))
            .collect();
        self.dirty = true;
        true
    }

    /// Complete parts, for `OP_FILESTATUS`.
    pub fn part_status(&self) -> Vec<bool> {
        (0..self.part_count())
            .map(|i| !self.gaps.intersects(&self.part_range(i)) && !self.verifying.contains(&i))
            .collect()
    }

    /// Every byte is here and every part checked.
    pub fn is_done(&self) -> bool {
        self.gaps.is_empty() && self.verifying.is_empty() && !self.needs_hashset()
    }

    /// The hash part `i` must match: the file hash for one-part files, else the
    /// hash set entry (`None` while the hash set is missing).
    pub fn expected_hash(&self, i: u64) -> Option<Md4Hash> {
        if part_hash_count(self.size) == 0 {
            Some(self.hash)
        } else {
            self.part_hashes.get(i as usize).copied()
        }
    }

    /// Marks `start..end` as received; returns the parts this completed.
    pub fn fill(&mut self, start: u64, end: u64) -> Vec<u64> {
        let first = start / PARTSIZE;
        let last = (end - 1) / PARTSIZE;
        let before: Vec<bool> = (first..=last)
            .map(|i| self.gaps.intersects(&self.part_range(i)))
            .collect();
        self.gaps.fill(start..end);
        self.dirty = true;
        (first..=last)
            .zip(before)
            .filter(|&(i, was_missing)| was_missing && !self.gaps.intersects(&self.part_range(i)))
            .map(|(i, _)| i)
            .collect()
    }

    /// A source told us the file's AICH master hash; returns true when that
    /// makes a hash trusted.
    pub fn aich_vote(&mut self, ip: std::net::IpAddr, h: AichHash) -> bool {
        if self.aich.is_some() {
            return false;
        }
        self.aich_votes.insert(ip, h);
        let n = self.aich_votes.len();
        let agree = self.aich_votes.values().filter(|&&v| v == h).count();
        if n >= AICH_MIN_VOTES && agree * 100 >= n * AICH_MIN_PERCENT {
            self.aich = Some(h);
            self.dirty = true;
            return true;
        }
        false
    }

    /// Notes that `ip` sent `range`, for the corruption black box.
    pub fn record_sender(&mut self, range: Range<u64>, ip: std::net::IpAddr) {
        let mut b = aich_block_start(range.start);
        while b < range.end {
            let v = self.senders.entry(b).or_default();
            if !v.contains(&ip) {
                v.push(ip);
            }
            b = (b + EMBLOCKSIZE).min((b / PARTSIZE + 1) * PARTSIZE);
        }
    }

    /// Bytes each sender contributed to `part`, as (in intact blocks, in
    /// damaged ones), given the intact blocks recovery found. Forgets the part.
    pub fn blame(
        &mut self,
        part: u64,
        good: &[Range<u64>],
    ) -> HashMap<std::net::IpAddr, (u64, u64)> {
        let r = self.part_range(part);
        let mut out: HashMap<_, (u64, u64)> = HashMap::new();
        let mut b = r.start;
        while b < r.end {
            let end = (b + EMBLOCKSIZE).min(r.end);
            let ok = good.iter().any(|g| g.start == b);
            for ip in self.senders.remove(&b).unwrap_or_default() {
                let e = out.entry(ip).or_default();
                if ok { e.0 += end - b } else { e.1 += end - b }
            }
            b = end;
        }
        out
    }

    /// Records a part check's result; a corrupt part is missing again.
    pub fn verified(&mut self, i: u64, good: bool) {
        self.verifying.retain(|&x| x != i);
        if good {
            self.aich_pending.remove(&i);
            let r = self.part_range(i);
            self.senders.retain(|s, _| !r.contains(s));
        } else {
            self.gaps.add(self.part_range(i));
            self.corrupted_parts += 1;
            self.dirty = true;
            if self.aich.is_some() {
                self.aich_pending.entry(i).or_insert(false);
            }
        }
    }

    /// Up to `n` new blocks to request from a source with `avail` parts
    /// (`None` = all); `own` are the blocks this source already has pending.
    /// Order: with `preview`, the first and last parts, then the file in order;
    /// otherwise as `mode` says.
    /// When every missing block is taken (endgame), blocks another source is
    /// still fetching are requested a second time so a slow source cannot
    /// hold up the end of the file.
    pub fn pick_blocks(
        &mut self,
        avail: Option<&[bool]>,
        own: &[Range<u64>],
        n: usize,
        mode: ChunkSelection,
    ) -> Vec<Range<u64>> {
        let count = self.part_count();
        let parts: Vec<u64> = (0..count)
            .filter(|&i| avail.is_none_or(|a| a.get(i as usize).copied().unwrap_or(false)))
            .filter(|&i| self.gaps.intersects(&self.part_range(i)))
            .collect();
        let rarity = |i: u64| {
            self.sources
                .values()
                .filter(|s| {
                    s.parts
                        .as_ref()
                        .is_none_or(|p| p.get(i as usize) == Some(&true))
                })
                .count()
        };
        // A small last part does not hold a whole index: take the one before too.
        let tail = if self.size - self.part_range(count - 1).start < PARTSIZE / 3 {
            count.saturating_sub(2)
        } else {
            count - 1
        };
        let key = |&i: &u64| {
            if self.preview {
                return (i != 0 && i < tail, 0, i);
            }
            match mode {
                ChunkSelection::Rarest | ChunkSelection::Spread => (false, rarity(i), i),
                ChunkSelection::Sequential => (false, 0, i),
            }
        };
        // Rarest first, but parts already started go before. Counting sources is slow in a
        // big file, so the untouched parts are sorted only when the started ones run out.
        let (mut first, mut rest): (Vec<u64>, Vec<u64>) = parts.iter().partition(|&&i| {
            let r = self.part_range(i);
            let missing: u64 = self.gaps.within(r.clone()).map(|g| g.end - g.start).sum();
            self.preview || mode != ChunkSelection::Rarest || missing < r.end - r.start
        });
        first.sort_by_cached_key(key);
        let mut out = Vec::new();
        for i in 0..parts.len() {
            if i == first.len() {
                rest.sort_by_cached_key(key);
            }
            let i = *first.get(i).unwrap_or_else(|| &rest[i - first.len()]);
            let gaps: Vec<_> = self.gaps.within(self.part_range(i)).collect();
            for g in gaps {
                let mut start = g.start;
                while start < g.end && out.len() < n {
                    if let Some(r) = self
                        .reserved
                        .iter()
                        .find(|r| r.start <= start && start < r.end)
                    {
                        start = r.end;
                        continue;
                    }
                    let next_res = self
                        .reserved
                        .iter()
                        .filter(|r| r.start > start)
                        .map(|r| r.start)
                        .min();
                    let end = (start + EMBLOCKSIZE)
                        .min(g.end)
                        .min(next_res.unwrap_or(u64::MAX));
                    out.push(start..end);
                    self.reserved.push(start..end);
                    start = end;
                }
                if out.len() == n {
                    return out;
                }
            }
        }
        if out.is_empty() && own.is_empty() {
            let dup: Vec<_> = self
                .reserved
                .iter()
                .filter(|r| self.reserved.iter().filter(|x| x == r).count() == 1)
                .filter(|r| self.gaps.intersects(r))
                .filter(|r| parts.iter().any(|&i| self.part_range(i).contains(&r.start)))
                .take(n)
                .cloned()
                .collect();
            self.reserved.extend(dup.iter().cloned());
            out = dup;
        }
        out
    }

    /// Releases one reservation of `r` (endgame can hold two).
    pub fn unreserve(&mut self, r: &Range<u64>) {
        if let Some(i) = self.reserved.iter().position(|x| x == r) {
            self.reserved.swap_remove(i);
        }
    }

    /// Writes received data; returns the parts that just became complete.
    #[cfg(test)]
    pub fn write(&mut self, start: u64, data: &[u8]) -> std::io::Result<Vec<u64>> {
        let end = start + data.len() as u64;
        if end > self.size {
            return Err(std::io::Error::other("block beyond end of file"));
        }
        if !self.gaps.intersects(&(start..end)) {
            return Ok(Vec::new());
        }
        let mut f = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.data_path)?;
        f.seek(SeekFrom::Start(start))?;
        f.write_all(data)?;
        Ok(self.fill(start, end))
    }

    pub fn met(&self) -> PartMet {
        let tags = vec![
            Tag::id(ft::FILENAME, TagValue::Str(self.name.clone())),
            Tag::id(
                ft::FILESIZE,
                if self.size > u64::from(u32::MAX) {
                    TagValue::U64(self.size)
                } else {
                    TagValue::U32(self.size as u32)
                },
            ),
            Tag::id(ft::PARTFILENAME, TagValue::Str(file_name(&self.data_path))),
            Tag::id(
                ft::STATUS,
                TagValue::U32(u32::from(self.status == Status::Paused)),
            ),
            Tag::id(ft::DLPRIORITY, TagValue::U8(self.priority.to_met())),
        ];
        let mut tags = tags;
        if let Some(a) = self.aich {
            tags.push(Tag::id(ft::AICH_HASH, TagValue::Str(a.to_string())));
        }
        if !self.category.is_empty() {
            tags.push(Tag::new(
                TagName::Str(CATEGORY_TAG.into()),
                TagValue::Str(self.category.clone()),
            ));
        }
        if self.preview {
            tags.push(Tag::id(ft::DL_PREVIEW, TagValue::U32(1)));
        }
        PartMet {
            version: if self.size > u64::from(u32::MAX) {
                part_met::VERSION_LARGEFILE
            } else {
                part_met::VERSION
            },
            mtime: unix_now(),
            hash: self.hash,
            part_hashes: self.part_hashes.clone(),
            tags,
            gaps: {
                // Unchecked parts are saved as missing, so a crash never trusts them.
                let mut g = self.gaps.clone();
                for &i in &self.verifying {
                    g.add(self.part_range(i));
                }
                g.0
            },
        }
    }

    pub fn met_bytes(&self) -> std::io::Result<Vec<u8>> {
        part_met::serialize(&self.met()).map_err(std::io::Error::other)
    }

    pub fn save(&mut self) -> std::io::Result<()> {
        write_atomic(&self.met_path, &self.met_bytes()?)?;
        self.dirty = false;
        Ok(())
    }

    /// Creates `NNN.part(.met)` in `temp` for a new download.
    pub fn create(temp: &Path, hash: Md4Hash, name: &str, size: u64) -> std::io::Result<Self> {
        std::fs::create_dir_all(temp)?;
        // Creating the .part claims its number: downloads added at the same time can't pick
        // the same one (a check for the file first would let them).
        let mut n = 1;
        let data_path = loop {
            let p = temp.join(format!("{n:03}.part"));
            // A .part.met alone (its data lost) keeps its number too.
            if !p.with_extension("part.met").exists() {
                match File::options().write(true).create_new(true).open(&p) {
                    Ok(_) => break p,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e),
                }
            }
            n += 1;
        };
        let mut d = Self::from_parts(
            hash,
            name.to_owned(),
            size,
            Vec::new(),
            Gaps::full(size),
            data_path,
        );
        d.added = unix_now();
        d.save()?;
        Ok(d)
    }

    pub fn load(met_path: &Path) -> Result<Self, String> {
        let data = std::fs::read(met_path).map_err(|e| e.to_string())?;
        let met = part_met::parse(&data).map_err(|e| e.to_string())?;
        let size = met.size().ok_or("part.met without size")?;
        let name = met.name().unwrap_or("unnamed").to_owned();
        let data_path = met_path.with_extension(""); // NNN.part.met -> NNN.part
        let paused = met
            .tags
            .iter()
            .any(|t| t.id_of() == Some(ft::STATUS) && t.as_u64() == Some(1));
        let mut d = Self::from_parts(
            met.hash,
            name,
            size,
            met.part_hashes,
            Gaps(met.gaps),
            data_path,
        );
        if paused {
            d.status = Status::Paused;
        }
        let tag = |id| met.tags.iter().find(|t| t.id_of() == Some(id));
        d.aich = tag(ft::AICH_HASH)
            .and_then(Tag::as_str)
            .and_then(|s| s.parse().ok());
        d.category = met
            .tags
            .iter()
            .find(|t| t.name == TagName::Str(CATEGORY_TAG.into()))
            .and_then(Tag::as_str)
            .unwrap_or_default()
            .to_owned();
        d.preview = tag(ft::DL_PREVIEW)
            .and_then(Tag::as_u64)
            .is_some_and(|v| v & 1 != 0);
        if let Some(p) = tag(ft::DLPRIORITY) {
            d.priority = Priority::from_met(p.as_u64().unwrap_or(5));
        }
        Ok(d)
    }

    fn from_parts(
        hash: Md4Hash,
        name: String,
        size: u64,
        part_hashes: Vec<Md4Hash>,
        gaps: Gaps,
        data_path: PathBuf,
    ) -> Self {
        Self {
            hash,
            name,
            size,
            part_hashes,
            gaps,
            reserved: Vec::new(),
            status: Status::Downloading,
            met_path: data_path.with_extension("part.met"),
            data_path,
            sources: HashMap::new(),
            corrupted_parts: 0,
            dirty: false,
            added: 0,
            error: None,
            rate_bytes: 0,
            rate: 0,
            last_source_ask: None,
            verifying: Vec::new(),
            priority: Priority::Auto,
            preview: false,
            category: String::new(),
            aich: None,
            aich_votes: HashMap::new(),
            aich_pending: Default::default(),
            senders: HashMap::new(),
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Strips path separators and control characters a remote name could carry.
pub fn sanitize_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    // Windows drops trailing dots and spaces, and a leading dot hides the file.
    let mut s = s
        .trim()
        .trim_start_matches('.')
        .trim_end_matches(['.', ' '])
        .to_owned();
    // Keep within the usual 255-byte file name limit, extension included.
    while s.len() > 240 {
        let cut = s.rsplit_once('.').filter(|(_, e)| e.len() <= 16);
        let (stem, ext) = cut.map_or((s.as_str(), ""), |(a, e)| (a, e));
        let mut stem = stem.to_owned();
        stem.pop();
        s = if ext.is_empty() {
            stem
        } else {
            format!("{stem}.{ext}")
        };
    }
    // Device names Windows will not create a file under, whatever the extension.
    let base = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    if reserved {
        s.insert(0, '_');
    }
    if s.is_empty() { "unnamed".into() } else { s }
}

/// `dir/name`, or `dir/name (n).ext` if it already exists.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .expect("free name")
}

/// Writes a received block to the part file (blocking I/O; run off the engine lock).
pub fn write_block(path: &Path, start: u64, data: &[u8]) -> std::io::Result<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    f.seek(SeekFrom::Start(start))?;
    f.write_all(data)
}

/// Whether `range` of the file at `path` hashes to `expected` (blocking I/O).
/// Start of the AICH block holding `offset` (blocks restart at each part).
fn aich_block_start(offset: u64) -> u64 {
    let part = offset / PARTSIZE * PARTSIZE;
    part + (offset - part) / EMBLOCKSIZE * EMBLOCKSIZE
}

/// Hashes each AICH block of a part on disk against `blocks` (from recovery
/// data) and returns the ranges that are intact.
pub fn good_blocks(
    path: &Path,
    part: Range<u64>,
    blocks: &[AichHash],
) -> std::io::Result<Vec<Range<u64>>> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(part.start))?;
    let mut buf = vec![0; (part.end - part.start) as usize];
    f.read_exact(&mut buf)?;
    Ok(buf
        .chunks(EMBLOCKSIZE as usize)
        .zip(blocks)
        .enumerate()
        .filter(|(_, (data, h))| aich::block_hash(data) == **h)
        .map(|(i, _)| {
            let s = part.start + i as u64 * EMBLOCKSIZE;
            s..(s + EMBLOCKSIZE).min(part.end)
        })
        .collect())
}

pub fn check_part(path: &Path, range: Range<u64>, expected: Md4Hash) -> std::io::Result<bool> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(range.start))?;
    let mut buf = vec![0; (range.end - range.start) as usize];
    f.read_exact(&mut buf)?;
    Ok(Md4Hash::digest(&buf) == expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_three_former_kad_endpoints() {
        let mut s = Source::new(7, 4662);
        let at = |p| SocketAddrV4::new([1, 2, 3, 4].into(), p);
        for p in [1, 2, 2, 3, 4, 5] {
            s.set_kad_addr(Some(at(p)));
        }
        assert_eq!(s.kad_addr, Some(at(5)));
        assert_eq!(s.kad_former, [at(4), at(3), at(2)]);
        s.set_kad_addr(Some(at(3)));
        assert_eq!(s.kad_former, [at(5), at(4), at(2)]);
    }

    #[test]
    fn downloads_added_at_once_get_their_own_files() {
        let dir = std::env::temp_dir().join(format!("om-dl-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // A .part.met without its data keeps its number.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("001.part.met"), b"").unwrap();
        let paths: Vec<_> = (0..16u8)
            .map(|i| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    Download::create(&dir, Md4Hash([i; 16]), "r", 1000)
                        .unwrap()
                        .data_path
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect();
        let unique: std::collections::HashSet<_> = paths.iter().collect();
        assert_eq!(unique.len(), 16);
        assert!(!unique.contains(&dir.join("001.part")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn blocks_are_reserved_and_bounded_by_parts() {
        let dir = std::env::temp_dir().join(format!("om-dl-{}", std::process::id()));
        let size = PARTSIZE + 1000;
        let mut d = Download::create(&dir, Md4Hash::default(), "x", size).unwrap();
        let a = d.pick_blocks(None, &[], 3, ChunkSelection::Rarest);
        assert_eq!(a[0], 0..EMBLOCKSIZE);
        let b = d.pick_blocks(Some(&[false, true]), &[], 3, ChunkSelection::Rarest);
        assert_eq!(b, [PARTSIZE..size]);
        assert!(
            d.pick_blocks(Some(&[false, true]), &b, 3, ChunkSelection::Rarest)
                .is_empty()
        );
        // Endgame: an idle source doubles a block someone else is fetching, once.
        assert_eq!(
            d.pick_blocks(Some(&[false, true]), &[], 3, ChunkSelection::Rarest),
            b
        );
        assert!(
            d.pick_blocks(Some(&[false, true]), &[], 3, ChunkSelection::Rarest)
                .is_empty()
        );
        d.unreserve(&b[0]);
        assert_eq!(d.reserved.iter().filter(|r| **r == b[0]).count(), 1);
        d.unreserve(&b[0]);
        // Writing the end part completes part 1.
        assert_eq!(d.write(PARTSIZE, &[0; 1000]).unwrap(), [1]);
        d.priority = Priority::High;
        d.category = "Movies".into();
        d.save().unwrap();
        let again = Download::load(&d.met_path).unwrap();
        assert_eq!(again.size, size);
        assert_eq!(again.priority, Priority::High);
        assert_eq!(again.category, "Movies");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preview_takes_first_and_last_parts_then_in_order() {
        let dir = std::env::temp_dir().join(format!("om-dlp-{}", std::process::id()));
        let size = 4 * PARTSIZE;
        let mut d = Download::create(&dir, Md4Hash::default(), "p", size).unwrap();
        d.preview = true;
        let starts = |v: Vec<Range<u64>>| v[0].start / PARTSIZE;
        // Fill the reservations part by part: 0, 3, then 1, 2.
        let mut order = Vec::new();
        for _ in 0..4 {
            let n = PARTSIZE.div_ceil(EMBLOCKSIZE) as usize;
            order.push(starts(d.pick_blocks(None, &[], n, ChunkSelection::Rarest)));
        }
        assert_eq!(order, [0, 3, 1, 2]);
        d.save().unwrap();
        assert!(Download::load(&d.met_path).unwrap().preview);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chunk_selection_modes() {
        let dir = std::env::temp_dir().join(format!("om-dlc-{}", std::process::id()));
        let mut d = Download::create(&dir, Md4Hash::default(), "c", 3 * PARTSIZE).unwrap();
        // Part 2 is the rarest; part 0 has been started.
        for (i, parts) in [[true, true, false], [true, true, true], [true, true, false]]
            .iter()
            .enumerate()
        {
            let mut s = Source::new(i as u32 + 0x0100_0000, 4662);
            s.parts = Some(parts.to_vec());
            d.sources.insert((s.client_id, s.port), s);
        }
        d.gaps.fill(0..EMBLOCKSIZE);
        let first = |d: &mut Download, m| {
            let b = d.pick_blocks(None, &[], 1, m);
            d.reserved.clear();
            b[0].start / PARTSIZE
        };
        assert_eq!(first(&mut d, ChunkSelection::Rarest), 0);
        assert_eq!(first(&mut d, ChunkSelection::Spread), 2);
        assert_eq!(first(&mut d, ChunkSelection::Sequential), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn blame_splits_bytes_by_block_verdict() {
        let dir = std::env::temp_dir().join(format!("om-dlb-{}", std::process::id()));
        let mut d = Download::create(&dir, Md4Hash::default(), "b", PARTSIZE).unwrap();
        let (a, b) = ("10.0.0.1".parse().unwrap(), "10.0.0.2".parse().unwrap());
        d.record_sender(0..2 * EMBLOCKSIZE, a);
        d.record_sender(2 * EMBLOCKSIZE..3 * EMBLOCKSIZE + 5, b);
        // Block 2 is damaged; blocks 0, 1 and 3 are intact.
        let good: Vec<_> = [0, 1, 3]
            .iter()
            .map(|&i| i * EMBLOCKSIZE..(i + 1) * EMBLOCKSIZE)
            .collect();
        let blame = d.blame(0, &good);
        assert_eq!(blame[&a], (2 * EMBLOCKSIZE, 0));
        assert_eq!(blame[&b], (EMBLOCKSIZE, EMBLOCKSIZE));
        assert!(d.senders.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unchecked_parts_stay_missing() {
        let dir = std::env::temp_dir().join(format!("om-dlv-{}", std::process::id()));
        let data = vec![7u8; 1000];
        let mut d = Download::create(&dir, Md4Hash::digest(&data), "y", 1000).unwrap();
        write_block(&d.data_path, 0, &data).unwrap();
        assert_eq!(d.fill(0, 1000), [0]);
        d.verifying.push(0);
        assert!(!d.is_done() && d.part_status() == [false]);
        assert_eq!(d.met().gaps, [0..1000]);
        let h = d.expected_hash(0).unwrap();
        d.verified(0, check_part(&d.data_path, 0..1000, h).unwrap());
        assert!(d.is_done() && d.met().gaps.is_empty());
        d.gaps.add(0..1000);
        d.fill(0, 1000);
        d.verifying.push(0);
        d.verified(0, false);
        assert_eq!(d.corrupted_parts, 1);
        assert!(!d.is_done());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nothing_is_done_before_its_hashset() {
        let dir = std::env::temp_dir().join(format!("om-dlh-{}", std::process::id()));
        let parts = vec![Md4Hash::digest(b"1"), Md4Hash::digest(b"2")];
        let size = PARTSIZE + 10;
        let mut d = Download::create(&dir, hash_from_parts(&parts), "z", size).unwrap();
        d.fill(0, size);
        assert!(!d.is_done(), "nothing checked it");
        assert!(!d.set_hashset(vec![Md4Hash::default(); 2]));
        assert!(d.set_hashset(parts));
        assert_eq!(d.verifying, [0, 1]);
        assert!(!d.is_done());
        d.verified(0, true);
        d.verified(1, true);
        assert!(d.is_done());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_are_sanitized() {
        assert_eq!(sanitize_name("../a/b:c"), "_a_b_c");
        assert_eq!(sanitize_name(""), "unnamed");
        assert_eq!(sanitize_name(".."), "unnamed");
        assert_eq!(sanitize_name("a.txt. . "), "a.txt");
        assert_eq!(sanitize_name("nul.txt"), "_nul.txt");
        assert_eq!(sanitize_name("COM1"), "_COM1");
        assert_eq!(sanitize_name("console.txt"), "console.txt");
        let long = sanitize_name(&format!("{}.mkv", "é".repeat(200)));
        assert!(long.len() <= 240 && long.ends_with(".mkv"), "{long}");
    }
}
