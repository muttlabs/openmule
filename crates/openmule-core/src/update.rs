//! "A new version is out" notice: once a day, read the latest GitHub release.
//! The desktop app can install it (Tauri updater); elsewhere the UI links to the release.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Engine, VERSION};

const LATEST: &str = "https://api.github.com/repos/muttlabs/openmule/releases/latest";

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

/// `"v1.2.3"` / `"1.2"` → (1, 2, 3) / (1, 2, 0); `None` for anything else.
pub fn parse_version(tag: &str) -> Option<(u32, u32, u32)> {
    let mut it = tag.trim().trim_start_matches('v').split('.');
    let mut n = || it.next().map(str::parse::<u32>).transpose().ok();
    let v = (n()??, n()?.unwrap_or(0), n()?.unwrap_or(0));
    Some(v)
}

/// The release, if it is newer than this build.
fn newer(body: &[u8]) -> Option<UpdateInfo> {
    let r: Release = serde_json::from_slice(body).ok()?;
    (!r.draft && !r.prerelease && parse_version(&r.tag_name)? > VERSION).then(|| UpdateInfo {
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
            match e.fetch(LATEST).await {
                Ok(body) => {
                    let found = newer(&body);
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
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.2"), Some((0, 2, 0)));
        assert_eq!(parse_version("nightly"), None);
        let rel = |tag: &str, pre: bool| {
            format!(
                r#"{{"tag_name": "{tag}", "html_url": "https://x/{tag}", "prerelease": {pre}}}"#
            )
        };
        assert_eq!(
            newer(rel("v99.0.0", false).as_bytes()).map(|u| u.version),
            Some("99.0.0".into())
        );
        assert!(
            newer(rel("v99.0.0", true).as_bytes()).is_none(),
            "pre-releases are skipped"
        );
        assert!(newer(rel("v0.0.1", false).as_bytes()).is_none());
        assert!(newer(b"not found").is_none());
    }
}
