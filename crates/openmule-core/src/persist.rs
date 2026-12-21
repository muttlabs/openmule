//! State that survives a restart: each download's best sources (`sources.json`) and the
//! upload queue with every client's earned wait (`upload_queue.json`).

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::time::{Duration, Instant};

use openmule_proto::{Md4Hash, msg};
use serde::{Deserialize, Serialize};

use crate::download::{Download, Source, SourceState};
use crate::upload::{UploadQueue, Waiter};
use crate::{ipv6, util};

/// Sources kept per download, best first.
const SOURCES_PER_FILE: usize = 50;
/// Sources older than this are not worth reloading.
const SOURCE_AGE: u32 = 2 * 24 * 3600;

#[derive(Serialize, Deserialize)]
struct SavedSource {
    ip: IpAddr,
    port: u16,
    user_hash: String,
    obfuscation: bool,
    udp_port: u16,
    udp_version: u32,
}

#[derive(Serialize, Deserialize)]
struct SavedSources {
    saved: u32,
    files: HashMap<String, Vec<SavedSource>>,
}

/// Directly reachable sources we spoke to (so we know their user hash).
fn worth_saving(s: &Source) -> Option<IpAddr> {
    s.user_hash?;
    match s.ipv6 {
        Some(ip) => Some(ip.into()),
        None if !msg::is_low_id(s.client_id) => Some(msg::id_to_ip(s.client_id).into()),
        None => None,
    }
}

pub fn save_sources(dir: &Path, downloads: &HashMap<Md4Hash, Download>) {
    let rank = |s: &Source| match s.state {
        SourceState::Downloading => 0,
        SourceState::Queued => 1,
        SourceState::Asking | SourceState::NoNeededParts => 2,
        _ => 3 + s.failures,
    };
    let files = downloads
        .values()
        .map(|d| {
            let mut v: Vec<&Source> = d
                .sources
                .values()
                .filter(|s| worth_saving(s).is_some())
                .collect();
            v.sort_by_key(|s| rank(s));
            let list = v
                .into_iter()
                .take(SOURCES_PER_FILE)
                .filter_map(|s| {
                    Some(SavedSource {
                        ip: worth_saving(s)?,
                        port: s.port,
                        user_hash: s.user_hash?.to_string(),
                        obfuscation: s.obfuscation,
                        udp_port: s.udp_port,
                        udp_version: s.udp_version,
                    })
                })
                .collect::<Vec<_>>();
            (d.hash.to_string(), list)
        })
        .filter(|(_, l)| !l.is_empty())
        .collect();
    let saved = SavedSources {
        saved: util::unix_now(),
        files,
    };
    if let Ok(j) = serde_json::to_vec(&saved) {
        let _ = util::write_atomic(&dir.join("sources.json"), &j);
    }
}

/// Puts the saved sources back into their downloads; returns how many.
pub fn load_sources(dir: &Path, downloads: &mut HashMap<Md4Hash, Download>) -> usize {
    let Some(saved) = std::fs::read(dir.join("sources.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<SavedSources>(&b).ok())
    else {
        return 0;
    };
    if util::unix_now().saturating_sub(saved.saved) > SOURCE_AGE {
        return 0;
    }
    let mut n = 0;
    for (hash, list) in saved.files {
        let Some(d) = hash.parse().ok().and_then(|h| downloads.get_mut(&h)) else {
            continue;
        };
        for s in list {
            let id = ipv6::peer_id(&SocketAddr::new(s.ip, 0));
            let mut src = Source::new(id, s.port);
            if let IpAddr::V6(ip) = s.ip {
                src.ipv6 = Some(ip);
            }
            src.user_hash = s.user_hash.parse().ok();
            src.obfuscation = s.obfuscation;
            src.udp_port = s.udp_port;
            src.udp_version = s.udp_version;
            if d.sources.insert((id, s.port), src).is_none() {
                n += 1;
            }
        }
    }
    n
}

#[derive(Serialize, Deserialize)]
struct SavedWaiter {
    user_hash: String,
    nick: String,
    software: String,
    addr: SocketAddr,
    file: String,
    waited_secs: u64,
    crypt: bool,
}

pub fn save_queue(dir: &Path, q: &UploadQueue) {
    let now = Instant::now();
    let list: Vec<SavedWaiter> = q
        .waiting
        .iter()
        .map(|w| SavedWaiter {
            user_hash: w.user_hash.to_string(),
            nick: w.nick.clone(),
            software: w.software.clone(),
            addr: w.addr,
            file: w.file.to_string(),
            waited_secs: now.duration_since(w.since).as_secs(),
            crypt: w.crypt,
        })
        .collect();
    if let Ok(j) = serde_json::to_vec(&list) {
        let _ = util::write_atomic(&dir.join("upload_queue.json"), &j);
    }
}

/// Restores the waiting list; each client keeps the time it had waited.
pub fn load_queue(dir: &Path, q: &mut UploadQueue) {
    let Some(list) = std::fs::read(dir.join("upload_queue.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<SavedWaiter>>(&b).ok())
    else {
        return;
    };
    let now = Instant::now();
    for w in list {
        let (Ok(user_hash), Ok(file)) = (w.user_hash.parse(), w.file.parse()) else {
            continue;
        };
        let since = now
            .checked_sub(Duration::from_secs(w.waited_secs))
            .unwrap_or(now);
        q.waiting.push(Waiter {
            sid: None,
            user_hash,
            nick: w.nick,
            software: w.software,
            addr: w.addr,
            file,
            since,
            last_seen: now,
            crypt: w.crypt,
            called: None,
        });
    }
}

/// Hashes of cancelled downloads, for the download validator.
pub fn save_cancelled(dir: &Path, set: &std::collections::HashSet<Md4Hash>) {
    let list: Vec<String> = set.iter().map(ToString::to_string).collect();
    if let Ok(j) = serde_json::to_vec(&list) {
        let _ = util::write_atomic(&dir.join("cancelled.json"), &j);
    }
}

pub fn load_cancelled(dir: &Path) -> std::collections::HashSet<Md4Hash> {
    std::fs::read(dir.join("cancelled.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|h| h.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_roundtrip_keeps_wait() {
        let dir = std::env::temp_dir().join(format!("openmule-persist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut q = UploadQueue::default();
        let addr: SocketAddr = "8.8.8.8:4662".parse().unwrap();
        let f = Md4Hash::digest(b"f");
        let _ = q.request(
            1,
            Md4Hash::digest(b"a"),
            "a",
            "",
            addr,
            f,
            0,
            false,
            &|_| 1.0,
        );
        q.waiting[0].since = Instant::now() - Duration::from_secs(600);
        save_queue(&dir, &q);
        let mut back = UploadQueue::default();
        load_queue(&dir, &mut back);
        assert_eq!(back.waiting.len(), 1);
        assert!(back.waiting[0].since.elapsed() >= Duration::from_secs(600));
        assert!(back.waiting[0].sid.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
