//! Moving from eMule or aMule: identity (user hash + secure identification
//! key, so peers keep our credits), credits, servers, known file hashes (no
//! rehashing), shared folders and unfinished downloads. Their files use the
//! same formats as ours, so this is mostly copying and merging.

use std::path::{Path, PathBuf};

use openmule_proto::Md4Hash;
use openmule_storage::known2_met;
use serde::Serialize;

use crate::Engine;
use crate::download::Download;

#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    pub path: PathBuf,
    pub client: &'static str,
}

/// eMule and aMule configuration folders present on this machine.
pub fn find_profiles() -> Vec<Profile> {
    let env = |k| std::env::var_os(k).map(PathBuf::from);
    let home = env("HOME").or_else(|| env("USERPROFILE"));
    let mut c: Vec<(PathBuf, &'static str)> = Vec::new();
    if let Some(h) = &home {
        c.push((h.join(".aMule"), "aMule"));
        c.push((h.join("Library/Application Support/aMule"), "aMule"));
    }
    for k in ["LOCALAPPDATA", "APPDATA"] {
        if let Some(d) = env(k) {
            c.push((d.join("eMule").join("config"), "eMule"));
            c.push((d.join("aMule"), "aMule"));
        }
    }
    for k in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(d) = env(k) {
            c.push((d.join("eMule").join("config"), "eMule"));
        }
    }
    c.into_iter()
        .filter(|(p, _)| is_profile(p))
        .map(|(path, client)| Profile { path, client })
        .collect()
}

fn is_profile(dir: &Path) -> bool {
    ["preferences.dat", "known.met", "clients.met"]
        .iter()
        .any(|f| dir.join(f).is_file())
}

#[derive(Debug, Clone, Copy, Default, serde::Deserialize)]
pub struct ImportOptions {
    /// Take over the user hash and key (credits others gave us). Needs a restart.
    #[serde(default)]
    pub identity: bool,
    /// Move unfinished downloads into our temp folder.
    #[serde(default)]
    pub downloads: bool,
    /// Take over the name, the ports (after a restart) and the speed limits.
    #[serde(default)]
    pub settings: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportReport {
    pub identity: bool,
    pub credits: usize,
    pub servers: usize,
    pub known_files: usize,
    pub shared_dirs: usize,
    pub downloads: usize,
    pub restart_required: bool,
    /// Things that could not be imported, in plain words.
    pub notes: Vec<String>,
}

/// Text from an eMule/aMule file: UTF-16LE behind a byte-order mark, else UTF-8.
fn read_text(p: &Path) -> Option<String> {
    let b = std::fs::read(p).ok()?;
    Some(match b.as_slice() {
        [0xFF, 0xFE, rest @ ..] => {
            let u: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            String::from_utf16_lossy(&u)
        }
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(&b).into_owned(),
    })
}

/// `key` in the `[eMule]` section of `preferences.ini` / `amule.conf`.
fn ini_value(text: &str, key: &str) -> Option<String> {
    let mut section = "";
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            section = l;
        } else if section.eq_ignore_ascii_case("[eMule]")
            && let Some((k, v)) = l.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            return Some(v.trim().to_owned()).filter(|v| !v.is_empty());
        }
    }
    None
}

impl Engine {
    pub async fn import_profile(
        &self,
        dir: &Path,
        opts: ImportOptions,
    ) -> Result<ImportReport, String> {
        if !is_profile(dir) {
            return Err(format!("no eMule or aMule data in {}", dir.display()));
        }
        let mut rep = ImportReport::default();
        let ours = self.cfg().data_dir.clone();
        let ini = read_text(&dir.join("preferences.ini"))
            .or_else(|| read_text(&dir.join("amule.conf")))
            .unwrap_or_default();

        if opts.identity {
            match std::fs::read(dir.join("preferences.dat")) {
                Ok(p) if p.len() >= 17 => {
                    let hash = crate::marked(p[1..17].try_into().expect("16 bytes"));
                    std::fs::write(ours.join("userhash.dat"), hash).map_err(|e| e.to_string())?;
                    if dir.join("cryptkey.dat").is_file() {
                        std::fs::copy(dir.join("cryptkey.dat"), ours.join("cryptkey.dat"))
                            .map_err(|e| e.to_string())?;
                    }
                    rep.identity = true;
                    rep.restart_required = true;
                }
                _ => rep
                    .notes
                    .push("No user hash found (preferences.dat)".into()),
            }
        }

        if let Some(list) = std::fs::read(dir.join("clients.met"))
            .ok()
            .and_then(|d| openmule_storage::credits::parse(&d).ok())
        {
            let mut st = self.state();
            for c in list {
                rep.credits += 1;
                let e = st.credits.entry(c.user_hash).or_insert_with(|| c.clone());
                e.uploaded = e.uploaded.max(c.uploaded);
                e.downloaded = e.downloaded.max(c.downloaded);
                e.last_seen = e.last_seen.max(c.last_seen);
                if e.public_key.is_empty() {
                    e.public_key = c.public_key;
                }
            }
        }

        if let Some(list) = std::fs::read(dir.join(crate::people::FRIENDS))
            .ok()
            .and_then(|d| openmule_storage::friends_met::parse(&d).ok())
        {
            let mut st = self.state();
            for f in list {
                st.friends.entry(f.user_hash).or_insert(f);
            }
        }

        if let Some(list) = std::fs::read(dir.join("server.met"))
            .ok()
            .and_then(|d| openmule_storage::server_met::parse(&d).ok())
        {
            rep.servers = list
                .iter()
                .filter(|s| self.add_server(s.ip, s.port, s.name()))
                .count();
            self.save_servers();
        }

        if opts.settings {
            self.import_settings(&ini, &mut rep);
        }
        self.import_known(dir, &mut rep);
        self.import_shared_dirs(dir, &ini, &mut rep)?;
        if opts.downloads {
            self.import_downloads(dir, &ini, &mut rep);
        }
        if ours.join("nodes.dat").metadata().is_err() && dir.join("nodes.dat").is_file() {
            let _ = std::fs::copy(dir.join("nodes.dat"), ours.join("nodes.dat"));
        }
        self.save_all();
        tokio::spawn(self.clone().rescan());
        Ok(rep)
    }

    /// Known file hashes, so shared files are not hashed again.
    fn import_known(&self, dir: &Path, rep: &mut ImportReport) {
        let Some(list) = std::fs::read(dir.join("known.met"))
            .ok()
            .and_then(|d| openmule_storage::known_met::parse(&d).ok())
        else {
            return;
        };
        let sets = std::fs::File::open(dir.join(crate::persist::AICH_SETS))
            .and_then(|f| Ok((known2_met::index(&f)?.0, f)));
        let mut st = self.state();
        for k in list {
            if !st
                .known
                .iter()
                .any(|x| x.hash == k.hash && x.mtime == k.mtime)
            {
                st.known.push(k);
                rep.known_files += 1;
            }
        }
        if let Ok((sets, file)) = sets {
            for (root, at) in sets {
                if !st.aich_sets.contains_key(&root)
                    && let Ok(leaves) = known2_met::read(&file, at, &root)
                {
                    self.store_aich(&mut st, root, &leaves);
                }
            }
        }
        drop(st);
        self.save_known();
    }

    /// The name, ports and speed limits; [`Self::import_shared_dirs`] saves them.
    fn import_settings(&self, ini: &str, rep: &mut ImportReport) {
        let mut c = self.cfg();
        // Both clients use their web address as the name until the user picks one.
        if let Some(nick) = ini_value(ini, "Nick").filter(|n| !n.starts_with("http")) {
            c.nick = nick;
        }
        let port = |key| ini_value(ini, key).and_then(|v| v.parse::<u16>().ok().filter(|p| *p > 0));
        c.tcp_port = port("Port").unwrap_or(c.tcp_port);
        c.udp_port = port("UDPPort").unwrap_or(c.udp_port);
        // KiB/s like ours; "no limit" is 0, 65535, 4294967295 or -1.
        let limit = |key| {
            let v = ini_value(ini, key)?.parse::<i64>().ok()?;
            Some(u32::try_from(v).ok().filter(|v| *v < 65_535).unwrap_or(0))
        };
        c.max_upload_kbps = limit("MaxUpload").unwrap_or(c.max_upload_kbps);
        c.max_download_kbps = limit("MaxDownload").unwrap_or(c.max_download_kbps);
        rep.restart_required |= c.tcp_port != self.tcp_port || c.udp_port != self.udp_port;
        drop(c);
        self.apply_limits();
    }

    fn import_shared_dirs(
        &self,
        dir: &Path,
        ini: &str,
        rep: &mut ImportReport,
    ) -> Result<(), String> {
        let mut dirs: Vec<PathBuf> = read_text(&dir.join("shareddir.dat"))
            .unwrap_or_default()
            .lines()
            .map(|l| PathBuf::from(l.trim()))
            .filter(|p| !p.as_os_str().is_empty())
            .collect();
        dirs.extend(ini_value(ini, "IncomingDir").map(PathBuf::from));
        let mut c = self.cfg();
        for d in dirs {
            if !d.is_dir() {
                rep.notes
                    .push(format!("Shared folder not found: {}", d.display()));
            } else if !c.shared_dirs.contains(&d) && d != c.incoming_dir {
                c.shared_dirs.push(d);
                rep.shared_dirs += 1;
            }
        }
        c.save().map_err(|e| e.to_string())
    }

    /// Moves `NNN.part` + `NNN.part.met` pairs into our temp folder.
    fn import_downloads(&self, dir: &Path, ini: &str, rep: &mut ImportReport) {
        let temps: Vec<PathBuf> = ini_value(ini, "TempDir")
            .map(|v| v.split('|').map(PathBuf::from).collect())
            .unwrap_or_else(|| vec![dir.join("Temp"), dir.join("../Temp")]);
        let ours = self.cfg().temp_dir.clone();
        let _ = std::fs::create_dir_all(&ours);
        for t in temps {
            let Ok(rd) = std::fs::read_dir(&t) else {
                continue;
            };
            for met in rd.flatten().map(|e| e.path()) {
                if !met.to_string_lossy().ends_with(".part.met") {
                    continue;
                }
                match self.move_download(&met, &ours) {
                    Ok(true) => rep.downloads += 1,
                    Ok(false) => {}
                    Err(e) => rep.notes.push(format!("{}: {e}", met.display())),
                }
            }
        }
    }

    fn move_download(&self, met: &Path, ours: &Path) -> Result<bool, String> {
        let d = Download::load(met)?;
        if self.state().downloads.contains_key(&d.hash) || self.state().shared.contains_key(&d.hash)
        {
            return Ok(false);
        }
        let part = met.with_extension("");
        let n = (1..)
            .find(|n| !ours.join(format!("{n:03}.part.met")).exists())
            .expect("free slot");
        let (to_part, to_met) = (
            ours.join(format!("{n:03}.part")),
            ours.join(format!("{n:03}.part.met")),
        );
        move_file(&part, &to_part)?;
        if let Err(e) = move_file(met, &to_met) {
            let _ = move_file(&to_part, &part); // put the data back next to its met
            return Err(e);
        }
        let d = Download::load(&to_met)?;
        let hash: Md4Hash = d.hash;
        let size = d.size;
        self.state().downloads.insert(hash, d);
        let _ = self.kad_tx.send(crate::kad::Cmd::FindSources(hash, size));
        Ok(true)
    }
}

/// Rename, or copy and delete across file systems.
fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::rename(from, to)
        .or_else(|_| std::fs::copy(from, to).and_then(|_| std::fs::remove_file(from)))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_and_utf16_text() {
        let ini = "[General]\nTempDir=/x\n[eMule]\nNick=me\nTempDir = /data/temp|/more\n";
        assert_eq!(
            ini_value(ini, "tempdir").as_deref(),
            Some("/data/temp|/more")
        );
        assert_eq!(ini_value(ini, "Missing"), None);
        let dir = std::env::temp_dir().join(format!("om-mig-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = vec![0xFF, 0xFE];
        b.extend("C:\\Share\r\n".encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(dir.join("s.dat"), b).unwrap();
        assert_eq!(read_text(&dir.join("s.dat")).unwrap().trim(), "C:\\Share");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
