//! Backup and restore of who we are on the network and our settings: identity, credits,
//! servers, notes, known files and statistics. Downloads stay out: they are big.
//!
//! A restore waits in `restore/` until the next start, as the running engine would write
//! over it. What it replaces is kept in `replaced-<time>/`.

use std::path::Path;

use crate::{Config, Engine, util};

const PENDING: &str = "restore";
const SETTINGS: &str = "openmule.toml";
const USER_HASH: &str = "userhash.dat";

/// The files of a backup. `known2_64.met` is left out: it is large and made again from the
/// shared files.
pub const FILES: [&str; 14] = [
    SETTINGS,
    USER_HASH,
    "cryptkey.dat",
    "kad.dat",
    "clients.met",
    "emfriends.met",
    "known.met",
    "server.met",
    "nodes.dat",
    "ipfilter.dat",
    "notes.toml",
    "saved_searches.json",
    "cancelled.json",
    "stats.json",
];

impl Engine {
    /// Writes the current state to disk, ready to be copied.
    pub fn prepare_backup(&self) -> std::io::Result<()> {
        self.save_all();
        self.save_known();
        self.cfg().save()
    }

    /// Checks a backup's files and leaves them for the next start.
    pub fn stage_restore(&self, files: Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let cfg = self.cfg().clone();
        stage(&cfg, files)
    }
}

fn stage(cfg: &Config, files: Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let mut files: Vec<_> = files
        .into_iter()
        .filter(|(name, _)| FILES.contains(&name.as_str()))
        .collect();
    let damaged = |name: &str| format!("the backup is damaged: {name}");
    let mut identity = false;
    for (name, data) in &mut files {
        let ok = match name.as_str() {
            SETTINGS => {
                let text = std::str::from_utf8(data).map_err(|_| damaged(name))?;
                let restored = Config::parse(text).map_err(|_| damaged(name))?;
                *data = settings_for_here(restored, cfg).to_toml().into_bytes();
                true
            }
            USER_HASH => {
                identity = true;
                data.len() == 16
            }
            "clients.met" => openmule_storage::credits::parse(data).is_ok(),
            "emfriends.met" => openmule_storage::friends_met::parse(data).is_ok(),
            "known.met" => openmule_storage::known_met::parse(data).is_ok(),
            "server.met" => openmule_storage::server_met::parse(data).is_ok(),
            _ => true,
        };
        if !ok {
            return Err(damaged(name));
        }
    }
    if !identity {
        return Err("this is not an openmule backup".into());
    }
    let write = || {
        let tmp = cfg.data_dir.join("restore.tmp");
        let pending = cfg.data_dir.join(PENDING);
        for old in [&tmp, &pending] {
            if old.exists() {
                std::fs::remove_dir_all(old)?;
            }
        }
        std::fs::create_dir_all(&tmp)?;
        for (name, data) in &files {
            util::write_atomic(&tmp.join(name), data)?;
        }
        // In one step: a restore cut halfway must not be used.
        std::fs::rename(&tmp, &pending)
    };
    write().map_err(|e| e.to_string())
}

/// The backup's settings, with what belongs to this computer and its access kept.
fn settings_for_here(mut new: Config, here: &Config) -> Config {
    new.data_dir.clone_from(&here.data_dir);
    new.web_dir.clone_from(&here.web_dir);
    new.api_bind.clone_from(&here.api_bind);
    new.api_token.clone_from(&here.api_token);
    if !here.api_tokens.is_empty() {
        new.api_tokens.clone_from(&here.api_tokens);
    }
    // From another computer, these folders may not exist here.
    if !new.temp_dir.is_dir() {
        new.temp_dir.clone_from(&here.temp_dir);
    }
    if !new.incoming_dir.is_dir() {
        new.incoming_dir.clone_from(&here.incoming_dir);
    }
    new.setup_done = true;
    new
}

/// Puts a waiting restore in place; `true` if there was one.
fn apply(dir: &Path) -> std::io::Result<bool> {
    let pending = dir.join(PENDING);
    if !pending.is_dir() {
        return Ok(false);
    }
    let old = dir.join(format!("replaced-{}", util::unix_now()));
    std::fs::create_dir_all(&old)?;
    for name in FILES {
        let (from, to) = (pending.join(name), dir.join(name));
        if !from.is_file() {
            continue;
        }
        if to.exists() {
            std::fs::rename(&to, old.join(name))?;
        }
        std::fs::rename(&from, &to)?;
    }
    std::fs::remove_dir_all(&pending)?;
    Ok(true)
}

/// [`Config::load_with`] for a process about to start the engine: a waiting restore is put
/// in place first.
pub fn load_config(path: Option<&Path>, extra: Vec<(String, String)>) -> Result<Config, String> {
    let cfg = Config::load_with(path, extra.clone())?;
    // Another openmule running with these files would save its own over them.
    let ip = cfg.bind_ip().unwrap_or(std::net::Ipv4Addr::UNSPECIFIED);
    if !cfg.random_ports && std::net::TcpListener::bind((ip, cfg.tcp_port)).is_err() {
        return Ok(cfg);
    }
    match apply(&cfg.data_dir) {
        Ok(false) => Ok(cfg),
        Ok(true) => {
            tracing::info!("backup restored");
            Config::load_with(path, extra)
        }
        Err(e) => {
            tracing::error!("could not restore the whole backup: {e}");
            Config::load_with(path, extra)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restore_waits_and_then_replaces() {
        let dir = std::env::temp_dir().join(format!("om-backup-{}", util::random_u32()));
        std::fs::create_dir_all(&dir).unwrap();
        let here = Config {
            data_dir: dir.clone(),
            incoming_dir: dir.clone(),
            api_token: "ours".into(),
            ..Config::default()
        };
        std::fs::write(dir.join(USER_HASH), [1; 16]).unwrap();
        let there = Config {
            nick: "old me".into(),
            api_token: "theirs".into(),
            incoming_dir: "/not/here".into(),
            ..Config::default()
        };
        let file = |n: &str, d: &[u8]| (n.to_owned(), d.to_vec());
        let toml = file(SETTINGS, there.to_toml().as_bytes());

        assert!(stage(&here, vec![toml.clone()]).is_err(), "no identity");
        let short = vec![file(USER_HASH, &[2; 3])];
        assert!(stage(&here, short).is_err());
        assert!(!apply(&dir).unwrap(), "nothing was left waiting");

        let evil = file("../evil", b"x");
        stage(&here, vec![toml, file(USER_HASH, &[2; 16]), evil]).unwrap();
        assert_eq!(std::fs::read(dir.join(USER_HASH)).unwrap(), [1; 16]);
        assert!(apply(&dir).unwrap());
        assert_eq!(std::fs::read(dir.join(USER_HASH)).unwrap(), [2; 16]);
        let text = std::fs::read_to_string(dir.join(SETTINGS)).unwrap();
        let c = Config::parse(&text).unwrap();
        assert_eq!((c.nick.as_str(), c.api_token.as_str()), ("old me", "ours"));
        assert_eq!(c.incoming_dir, dir);
        let kept = std::fs::read_dir(&dir).unwrap().flatten().find(|e| {
            let n = e.file_name();
            n.to_string_lossy().starts_with("replaced-")
        });
        let kept = kept.unwrap().path().join(USER_HASH);
        assert_eq!(std::fs::read(kept).unwrap(), [1; 16]);
        assert!(!apply(&dir).unwrap(), "only once");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
