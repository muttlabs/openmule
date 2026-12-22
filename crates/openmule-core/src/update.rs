//! "A new version is out" notice: once a day, read GitHub's releases.
//! The desktop app can install it (Tauri updater); elsewhere the UI links to the release.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Engine, version_string};

/// Where releases are published; the desktop app downloads them from here too.
pub const REPO: &str = "https://github.com/muttlabs/openmule";
const API: &str = "https://api.github.com/repos/muttlabs/openmule/releases";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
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

/// The newest release in GitHub's answer, if it is newer than `current`. Test versions are
/// only offered to those already running one.
fn newer(body: &[u8], current: &str) -> Option<UpdateInfo> {
    let list: Vec<Release> = serde_json::from_slice(body).ok()?;
    let tester = current.contains('-');
    list.into_iter()
        .filter(|r| !r.draft && (tester || !r.prerelease))
        .filter_map(|r| Some((parse_version(&r.tag_name)?, r)))
        .max_by_key(|(v, _)| *v)
        .filter(|(v, _)| Some(*v) > parse_version(current))
        .map(|(_, r)| UpdateInfo {
            version: r.tag_name.trim_start_matches('v').to_owned(),
            url: r.html_url,
        })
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
            match e.fetch(&format!("{API}?per_page=10")).await {
                Ok(body) => {
                    let found = newer(&body, &version_string());
                    if let Some(u) = &found {
                        tracing::info!("openmule {} is available: {}", u.version, u.url);
                    }
                    e.state().update = found;
                }
                Err(err) => tracing::debug!("update check: {err}"),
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
                    serde_json::json!({ "tag_name": t, "html_url": "https://x", "draft": draft,
                        "prerelease": t.contains('-') })
                })
                .collect();
            newer(&serde_json::to_vec(&list).unwrap(), current).map(|u| u.version)
        };
        let rcs = ["v0.1.1-rc.9", "v0.1.1-rc.10", "v0.1.1-rc.11!"];
        assert_eq!(found(&rcs, "0.1.1-rc.2").as_deref(), Some("0.1.1-rc.10"));
        assert_eq!(found(&rcs, "0.1.1-rc.10"), None);
        assert_eq!(found(&rcs, "0.1.0"), None, "test versions are for testers");
        assert_eq!(
            found(&["v0.1.1-rc.3", "v0.1.1"], "0.1.1-rc.3").as_deref(),
            Some("0.1.1")
        );
        assert_eq!(found(&["v0.1.1"], "0.1.1"), None);
        assert_eq!(newer(b"not found", "0.1.1"), None);
    }
}
