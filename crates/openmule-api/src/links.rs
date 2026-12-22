//! Links that give one file to whoever has them, for a while: to share it, or to open it
//! in a player or a TV without handing over the access token.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use openmule_core::util::{unix_now, write_atomic};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
struct Link {
    hash: String,
    /// Unix time.
    until: u32,
}

pub struct Links {
    /// Kept on disk: an update restarts the daemon and must not break them.
    path: PathBuf,
    map: Mutex<HashMap<String, Link>>,
}

impl Links {
    pub fn load(path: PathBuf) -> Self {
        let map = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            map: Mutex::new(map),
        }
    }

    pub fn add(&self, token: String, hash: String, until: u32) -> std::io::Result<()> {
        let mut m = self.map.lock().expect("links lock");
        m.retain(|_, l| l.until > unix_now());
        m.insert(token, Link { hash, until });
        write_atomic(&self.path, &serde_json::to_vec(&*m)?)
    }

    /// The file a link gives, while it lasts.
    pub fn get(&self, token: &str) -> Option<String> {
        let m = self.map.lock().expect("links lock");
        let l = m.get(token)?;
        (l.until > unix_now()).then(|| l.hash.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_last_and_expire() {
        let path = std::env::temp_dir().join(format!("om-links-{}", std::process::id()));
        let l = Links::load(path.clone());
        l.add("old".into(), "aa".into(), unix_now()).unwrap();
        l.add("new".into(), "bb".into(), unix_now() + 60).unwrap();
        for l in [l, Links::load(path.clone())] {
            assert_eq!(l.get("new").as_deref(), Some("bb"));
            assert_eq!((l.get("old"), l.get("")), (None, None));
        }
        let _ = std::fs::remove_file(path);
    }
}
