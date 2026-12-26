//! "A new version is out" notice: once a day, read GitHub's releases.
//! The desktop app can install it (Tauri updater); elsewhere the UI links to the release.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Engine, version_string};

/// Where releases are published; the desktop app downloads them from here too.
pub const REPO: &str = "https://github.com/muttlabs/openmule";
/// The latest final release, in the app updater's own file: small and with a length, so a cut
/// answer shows.
const LATEST: &str = "https://github.com/muttlabs/openmule/releases/latest/download/latest.json";
/// Every release, for those running a test version. Over 100 KB, sent without a length.
const ALL: &str = "https://api.github.com/repos/muttlabs/openmule/releases?per_page=10";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    #[serde(alias = "version")]
    tag_name: String,
    #[serde(default)]
    draft: bool,
}

/// `"v1.2.3"` / `"1.2"` → (1, 2, 3, MAX) / (1, 2, 0, MAX); test versions sort before the final
/// one: `"1.2.3-rc.4"` → (1, 2, 3, 4). `None` for anything else.
// shortcut: only the test version's number counts; compare its name too if betas ever precede rcs.
fn parse_version(tag: &str) -> Option<(u32, u32, u32, u32)> {
    let tag = tag.trim().trim_start_matches('v');
    let (main, test) = match tag.split_once('-') {
        Some((main, test)) => (main, test.rsplit('.').next()?.parse().ok()?),
        None => (tag, u32::MAX),
    };
    let mut it = main.split('.');
    let mut n = || it.next().map(str::parse::<u32>).transpose().ok();
    Some((n()??, n()?.unwrap_or(0), n()?.unwrap_or(0), test))
}

/// Test versions are only offered to those already running one.
fn source(current: &str) -> &'static str {
    if current.contains('-') { ALL } else { LATEST }
}

/// The newest release in the answer of [`source`], if it is newer than `current`. A cut or empty
/// answer is an error, not "nothing new".
fn newer(body: &[u8], current: &str) -> Result<Option<UpdateInfo>, String> {
    let list: Vec<Release> = if source(current) == ALL {
        serde_json::from_slice(body)
    } else {
        serde_json::from_slice(body).map(|r| vec![r])
    }
    .map_err(|e| format!("{e} ({} bytes)", body.len()))?;
    if list.is_empty() {
        return Err("no releases in the answer".into());
    }
    Ok(list
        .into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| Some((parse_version(&r.tag_name)?, r)))
        .max_by_key(|(v, _)| *v)
        .filter(|(v, _)| Some(*v) > parse_version(current))
        .map(|(_, r)| {
            let version = r.tag_name.trim_start_matches('v').to_owned();
            let url = format!("{REPO}/releases/tag/v{version}");
            UpdateInfo { version, url }
        }))
}

pub(crate) async fn run(e: Engine) {
    let mut shutdown = e.shutdown.subscribe();
    // First check a minute after start: start-up stays quick and short-lived runs (tests) stay offline.
    let mut wait = Duration::from_secs(60);
    loop {
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = shutdown.changed() => return,
        }
        wait = Duration::from_secs(24 * 3600);
        if e.cfg().check_updates {
            let current = version_string();
            let answer = e.fetch(source(&current)).await;
            match answer
                .map_err(|e| e.to_string())
                .and_then(|body| newer(&body, &current))
            {
                Ok(found) => {
                    match &found {
                        Some(u) => tracing::info!("openmule {} is available: {}", u.version, u.url),
                        None => tracing::info!("update check: nothing newer"),
                    }
                    e.state().update = found;
                }
                Err(err) => {
                    tracing::warn!("update check failed, trying again in an hour: {err}");
                    wait = Duration::from_secs(3600);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_releases() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3, u32::MAX)));
        assert_eq!(parse_version("0.2"), Some((0, 2, 0, u32::MAX)));
        assert_eq!(parse_version("v1.2.3-rc.4"), Some((1, 2, 3, 4)));
        assert_eq!(parse_version("nightly"), None);
        assert!(parse_version(&version_string()).is_some());
        let found = |tags: &[&str], current: &str| {
            let list: Vec<_> = tags
                .iter()
                .map(|t| {
                    let (t, draft) = (t.trim_end_matches('!'), t.ends_with('!'));
                    serde_json::json!({ "tag_name": t, "draft": draft })
                })
                .collect();
            newer(&serde_json::to_vec(&list).unwrap(), current)
                .unwrap()
                .map(|u| u.version)
        };
        let rcs = ["v0.1.1-rc.9", "v0.1.1-rc.10", "v0.1.1-rc.11!"];
        assert_eq!(found(&rcs, "0.1.1-rc.2").as_deref(), Some("0.1.1-rc.10"));
        assert_eq!(found(&rcs, "0.1.1-rc.10"), None);
        assert_eq!(
            found(&["v0.1.1-rc.3", "v0.1.1"], "0.1.1-rc.3").as_deref(),
            Some("0.1.1")
        );
        // Final versions read the updater's file, which only knows final versions.
        assert_eq!((source("0.1.1-rc.3"), source("0.1.1")), (ALL, LATEST));
        let latest = br#"{"version":"0.2.0","notes":"","platforms":{}}"#;
        let url = format!("{REPO}/releases/tag/v0.2.0");
        assert_eq!(newer(latest, "0.1.1").unwrap().unwrap().url, url);
        assert_eq!(newer(latest, "0.2.0"), Ok(None));
        // A cut or empty answer must be asked again, not taken for "nothing new".
        assert!(newer(br#"[{"tag_name":"v0.2.0","html"#, "0.1.1-rc.3").is_err());
        assert!(newer(b"[]", "0.1.1-rc.3").is_err());
        assert!(newer(&latest[..30], "0.1.1").is_err());
    }

    /// Needs the Internet: `cargo test -p openmule-core published -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn published_releases() {
        for old in ["0.0.1", "0.0.1-rc.1"] {
            let body = crate::http::get(source(old)).await.unwrap();
            assert!(newer(&body, old).unwrap().is_some(), "{old}");
        }
    }
}
