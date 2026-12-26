//! Settings: `openmule.toml` in the data directory, overridden by
//! `OPENMULE_<KEY>` environment variables (handy for containers).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Name shown to other users.
    pub nick: String,
    /// eD2K TCP port (peers connect here).
    pub tcp_port: u16,
    /// UDP port used by Kad.
    pub udp_port: u16,
    /// Where settings, `server.met`, `known.met`, `clients.met`, `nodes.dat` live.
    pub data_dir: PathBuf,
    /// Unfinished downloads (`NNN.part` + `NNN.part.met`).
    pub temp_dir: PathBuf,
    /// Finished downloads land here; always shared.
    pub incoming_dir: PathBuf,
    /// Extra folders to share (recursively).
    pub shared_dirs: Vec<PathBuf>,
    /// KiB/s, 0 = unlimited.
    pub max_upload_kbps: u32,
    pub max_download_kbps: u32,
    /// Upload slower than `max_upload_kbps` while that would slow down the connection
    /// (eMule's Upload SpeedSense).
    pub speed_sense: bool,
    pub upload_slots: usize,
    pub max_connections: usize,
    /// Prefer obfuscated connections when the peer supports them.
    pub obfuscation: bool,
    /// Talk only to clients that obfuscate: refuse plain connections and skip
    /// sources that cannot obfuscate (fewer sources, but nothing in the clear).
    pub require_obfuscation: bool,
    /// Connect to a server automatically at start-up.
    pub auto_connect: bool,
    /// Join the Kad network.
    pub kad: bool,
    /// Map ports on the router with UPnP IGD.
    pub upnp: bool,
    /// With a Low ID, get a public port through the provider's NAT with a STUN server.
    pub stun: bool,
    /// Find other openmule instances on the local network (mDNS) and use them as
    /// sources at full LAN speed.
    pub lan_discovery: bool,
    /// Download a server list / Kad bootstrap file when none is present.
    pub server_met_url: String,
    pub nodes_dat_url: String,
    /// REST/SSE/MCP API listen address.
    pub api_bind: String,
    /// Bearer token for the API ("" = none; only allowed on loopback binds).
    pub api_token: String,
    /// Directory with the built web UI (served at `/`).
    pub web_dir: PathBuf,
    /// Outgoing proxy: `socks5://[user:pass@]host:port` or `http://…` ("" = direct).
    pub proxy: String,
    /// Local IPv4 address all eD2K/Kad traffic uses ("" = any), e.g. a VPN's.
    pub bind_address: String,
    /// Talk to peers over IPv6 too (off while `bind_address` or `proxy` is set).
    pub ipv6: bool,
    /// When to give peers our IPv6 address: verified, always or never.
    pub ipv6_advertise: crate::ipv6::Advertise,
    /// Download categories, each optionally with its own finished-files folder.
    pub categories: Vec<Category>,
    /// Named bandwidth/connection settings to switch between, e.g. "Night".
    pub profiles: Vec<Profile>,
    /// When to use which profile; the first rule that applies wins, and the limits above
    /// apply the rest of the time.
    pub schedule: Vec<crate::schedule::Rule>,
    /// Keep the computer from sleeping while files are moving (desktop app only).
    pub keep_awake: bool,
    /// Extra API tokens with limited rights, e.g. read-only for a dashboard.
    pub api_tokens: Vec<ApiToken>,
    /// Searches repeated in the background; new results are announced.
    pub saved_searches: Vec<SavedSearch>,
    /// Look for a new release once a day (reads GitHub's release list; nothing is installed).
    pub check_updates: bool,
    /// Serve requesters of rare files first (PowerShare) when they report two complete
    /// sources or fewer; files set to Release always are.
    pub powershare_auto: bool,
    /// How downloads pick the next part.
    pub chunk_selection: crate::download::ChunkSelection,
    /// Show each peer's country (fetches db-ip.com's free country list monthly).
    pub countries: bool,
    /// Pick new random TCP and UDP ports at every start (ports 0 = random too).
    pub random_ports: bool,
    /// Drop chat messages with web links from strangers, and floods.
    pub message_filter: bool,
    /// Take chat messages from friends only.
    pub friends_only_messages: bool,
    /// Who may see the list of our shared files.
    pub show_shares: crate::people::Audience,
    /// Anti-leecher protection: built-in checks plus `leecher_rules`.
    pub protection: bool,
    pub leecher_rules: Vec<crate::protect::Rule>,
    /// Ask before downloading a file that was finished or cancelled before.
    pub download_validator: bool,
    /// While firewalled, reach other firewalled peers over QUIC through the client UDP
    /// port, when the server coordinates a hole punch (needs Kad's UDP socket).
    pub nat_traversal: bool,
    /// Where to send a message when something happens.
    pub notify: crate::notify::Target,
    /// The first-run assistant was completed or skipped. Config files written
    /// before it existed count as done.
    #[serde(default = "yes")]
    pub setup_done: bool,
}

fn yes() -> bool {
    true
}

/// What an API token may do; each level includes the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Look only (GET requests and live events).
    Read,
    /// Also download, search, pause, connect… but not change settings or tokens.
    Control,
    /// Everything, like `api_token`.
    Admin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiToken {
    pub name: String,
    pub token: String,
    pub scope: Scope,
}

/// A download category; `incoming_dir` empty = the normal incoming folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
    #[serde(default)]
    pub incoming_dir: PathBuf,
}

/// A search openmule repeats every `every_hours` hours, announcing new results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedSearch {
    pub text: String,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub file_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    #[serde(default)]
    pub network: crate::Network,
    #[serde(default = "six_hours")]
    pub every_hours: u32,
}

fn six_hours() -> u32 {
    6
}

impl SavedSearch {
    /// Identifies the search regardless of how often it runs.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{:?}|{:?}|{}|{:?}",
            self.text.trim().to_lowercase(),
            self.file_type.as_deref().unwrap_or(""),
            self.min_size,
            self.max_size,
            self.extension.as_deref().unwrap_or(""),
            self.network
        )
    }

    pub fn query(&self) -> openmule_proto::msg::SearchQuery {
        openmule_proto::msg::SearchQuery {
            text: self.text.trim().to_owned(),
            file_type: self.file_type.clone().filter(|s| !s.is_empty()),
            min_size: self.min_size,
            max_size: self.max_size,
            extension: self.extension.clone().filter(|s| !s.is_empty()),
            min_sources: None,
        }
    }
}

/// A connection profile: the limits it sets when chosen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub max_upload_kbps: u32,
    pub max_download_kbps: u32,
    pub upload_slots: usize,
    pub max_connections: usize,
}

impl Config {
    /// IPv6 is on and nothing pins traffic to IPv4: a bound address (a VPN's, say) or a
    /// proxy, which carries IPv4 only.
    pub fn ipv6_usable(&self) -> bool {
        self.ipv6 && self.bind_address.trim().is_empty() && self.proxy.trim().is_empty()
    }

    /// The parsed `bind_address`, if set and valid.
    pub fn bind_ip(&self) -> Option<std::net::Ipv4Addr> {
        self.bind_address.trim().parse().ok()
    }

    /// The limits set here, as an unnamed profile.
    pub fn limits(&self) -> Profile {
        Profile {
            name: String::new(),
            max_upload_kbps: self.max_upload_kbps,
            max_download_kbps: self.max_download_kbps,
            upload_slots: self.upload_slots,
            max_connections: self.max_connections,
        }
    }

    /// Where finished downloads of `category` go.
    pub fn incoming_for(&self, category: &str) -> PathBuf {
        self.categories
            .iter()
            .find(|c| c.name == category && !c.incoming_dir.as_os_str().is_empty())
            .map_or_else(|| self.incoming_dir.clone(), |c| c.incoming_dir.clone())
    }
}

impl Default for Config {
    fn default() -> Self {
        let data = default_data_dir();
        Self {
            nick: "openmule user".into(),
            tcp_port: 4662,
            udp_port: 4672,
            temp_dir: data.join("Temp"),
            incoming_dir: data.join("Incoming"),
            data_dir: data,
            shared_dirs: Vec::new(),
            max_upload_kbps: 0,
            max_download_kbps: 0,
            speed_sense: false,
            upload_slots: 4,
            max_connections: 200,
            obfuscation: true,
            require_obfuscation: false,
            auto_connect: true,
            kad: true,
            upnp: true,
            stun: true,
            lan_discovery: false,
            server_met_url: "https://upd.emule-security.org/server.met".into(),
            nodes_dat_url: "https://upd.emule-security.org/nodes.dat".into(),
            api_bind: "127.0.0.1:4680".into(),
            api_token: String::new(),
            web_dir: PathBuf::from("ui/dist"),
            proxy: String::new(),
            bind_address: String::new(),
            ipv6: true,
            ipv6_advertise: crate::ipv6::Advertise::Verified,
            categories: Vec::new(),
            api_tokens: Vec::new(),
            profiles: Vec::new(),
            schedule: Vec::new(),
            keep_awake: false,
            saved_searches: Vec::new(),
            check_updates: true,
            notify: Default::default(),
            powershare_auto: true,
            chunk_selection: crate::download::ChunkSelection::Rarest,
            countries: true,
            random_ports: false,
            message_filter: true,
            friends_only_messages: false,
            show_shares: Default::default(),
            protection: true,
            leecher_rules: Vec::new(),
            download_validator: true,
            nat_traversal: true,
            setup_done: false,
        }
    }
}

/// Per-OS default: `%APPDATA%\openmule`, `~/Library/Application Support/openmule`,
/// `$XDG_CONFIG_HOME/openmule` or `~/.config/openmule`.
pub fn default_data_dir() -> PathBuf {
    let env = |k| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("openmule")
}

impl Config {
    /// Reads `path` (if present) and applies `OPENMULE_*` overrides.
    /// Paths that were not set explicitly follow `data_dir`.
    pub fn load(path: Option<&Path>) -> Result<Self, String> {
        Self::load_with(path, Vec::new())
    }

    /// Like [`Config::load`], with extra `OPENMULE_*` pairs that win over the environment
    /// (used for command-line flags).
    pub fn load_with(path: Option<&Path>, extra: Vec<(String, String)>) -> Result<Self, String> {
        let mut env: Vec<(String, String)> = std::env::vars().collect();
        env.extend(extra);
        let data_dir = env
            .iter()
            .find(|(k, _)| k == "OPENMULE_DATA_DIR")
            .map(|(_, v)| v.clone());
        let path = path.map(Path::to_path_buf).unwrap_or_else(|| {
            data_dir
                .as_ref()
                .map(PathBuf::from)
                .unwrap_or_else(default_data_dir)
                .join("openmule.toml")
        });
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            // Going on with the defaults would later save them over the user's settings.
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        Self::from_sources(&text, &env)
    }

    /// The settings in `text`, on their own.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        Self::from_sources(text, &[])
    }

    fn from_sources(text: &str, env: &[(String, String)]) -> Result<Self, String> {
        let mut table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
        if text.trim().is_empty() {
            // No config file yet: a new install, so show the first-run assistant.
            table.insert("setup_done".into(), false.into());
        }
        let defaults = toml::Table::try_from(Config::default()).map_err(|e| e.to_string())?;
        for (k, v) in env {
            let Some(key) = k.strip_prefix("OPENMULE_").map(str::to_ascii_lowercase) else {
                continue;
            };
            let Some(default) = defaults.get(&key) else {
                continue;
            };
            let value = match default {
                toml::Value::Integer(_) => {
                    toml::Value::Integer(v.parse().map_err(|_| format!("{k}: not a number"))?)
                }
                toml::Value::Boolean(_) => {
                    toml::Value::Boolean(matches!(v.as_str(), "1" | "true" | "yes" | "on"))
                }
                toml::Value::Array(_) => toml::Value::Array(
                    v.split([',', ';'])
                        .filter(|s| !s.is_empty())
                        .map(|s| s.trim().into())
                        .collect(),
                ),
                _ => toml::Value::String(v.clone()),
            };
            table.insert(key, value);
        }
        // Temp/incoming default to sub-folders of a custom data_dir.
        if let Some(d) = table
            .get("data_dir")
            .and_then(|v| v.as_str())
            .map(PathBuf::from)
        {
            for (k, sub) in [("temp_dir", "Temp"), ("incoming_dir", "Incoming")] {
                table
                    .entry(k)
                    .or_insert_with(|| d.join(sub).to_string_lossy().into_owned().into());
            }
        }
        let mut c: Config = table
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())?;
        c.normalize();
        Ok(c)
    }

    /// Settings implied by others.
    pub fn normalize(&mut self) {
        // Requiring obfuscation means using it.
        self.obfuscation |= self.require_obfuscation;
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::util::write_atomic(&self.data_dir.join("openmule.toml"), text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_overrides_file_and_paths_follow_data_dir() {
        let env = [
            ("OPENMULE_TCP_PORT".to_string(), "5000".to_string()),
            ("OPENMULE_KAD".to_string(), "false".to_string()),
            ("OPENMULE_SHARED_DIRS".to_string(), "/a,/b".to_string()),
            ("OPENMULE_DATA_DIR".to_string(), "/config".to_string()),
        ];
        let c = Config::from_sources("nick = \"x\"\ntcp_port = 1", &env).unwrap();
        assert!(
            c.setup_done,
            "old config files skip the first-run assistant"
        );
        assert!(!Config::from_sources("", &[]).unwrap().setup_done);
        assert_eq!((c.nick.as_str(), c.tcp_port, c.kad), ("x", 5000, false));
        assert_eq!(c.shared_dirs, [PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!(c.temp_dir, PathBuf::from("/config/Temp"));
    }
}
