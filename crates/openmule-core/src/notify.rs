//! Messages to the user's phone or chat (ntfy, Telegram, any webhook) when a download
//! finishes, a saved search finds something or the disk fills up. The browser's own
//! notifications need HTTPS and an open tab, which a NAS rarely has.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;

use crate::{Engine, Event};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Off,
    /// `url` is the topic's address, `token` an optional access token.
    Ntfy,
    /// `token` is the bot's, `chat` who it writes to.
    Telegram,
    /// JSON to `url`; the field names suit Slack (`text`) and Discord (`content`) too.
    Webhook,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub kind: Kind,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub chat: String,
}

type Post = (String, Vec<(&'static str, String)>, Vec<u8>);

/// The request that delivers `text` (no words of our own: we don't know the user's
/// language here), or `None` when it is off.
fn post(t: &Target, event: &str, text: &str) -> Option<Post> {
    let json_type = ("Content-Type", "application/json".to_owned());
    // A pasted token with a line break would split the request's headers.
    let token = t.token.trim();
    let token = (!token.contains(char::is_control)).then_some(token)?;
    let url = t.url.trim().to_owned();
    match t.kind {
        Kind::Off => None,
        Kind::Ntfy => {
            let mut h = vec![("Title", "openmule".to_owned())];
            if !token.is_empty() {
                h.push(("Authorization", format!("Bearer {token}")));
            }
            Some((url, h, text.as_bytes().to_vec()))
        }
        Kind::Telegram => Some((
            format!("https://api.telegram.org/bot{token}/sendMessage"),
            vec![json_type],
            json!({ "chat_id": t.chat.trim(), "text": text })
                .to_string()
                .into_bytes(),
        )),
        Kind::Webhook => Some((
            url,
            vec![json_type],
            json!({ "event": event, "text": text, "content": text })
                .to_string()
                .into_bytes(),
        )),
    }
}

impl Engine {
    /// Sends `text` to `t`. The error never holds the address: it is a secret (a
    /// Telegram one carries the bot's token) and errors end up in the log.
    pub async fn notify(&self, t: &Target, event: &str, text: &str) -> Result<(), String> {
        let Some((url, headers, body)) = post(t, event, text) else {
            return Ok(());
        };
        let headers: Vec<_> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.request("POST", &url, &headers, &body)
            .await
            .map(|_| ())
            .map_err(|e| {
                let e = e.to_string();
                let e = e.replace(&url, "the address");
                match t.token.trim() {
                    "" => e,
                    token => e.replace(token, "…"),
                }
            })
    }
}

fn size(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
}

pub(crate) async fn run(e: Engine) {
    let mut events = e.subscribe();
    let mut shutdown = e.shutdown.subscribe();
    let mut disk = tokio::time::interval(Duration::from_secs(60));
    let mut told_low = false;
    loop {
        let (event, text) = tokio::select! {
            _ = shutdown.changed() => return,
            _ = disk.tick() => {
                let Some(free) = e.disk_free() else { continue };
                let low = free < crate::LOW_DISK;
                // Once per shortage: again only after some space came back.
                if low == told_low || (told_low && free < crate::LOW_DISK / 5 * 6) {
                    continue;
                }
                told_low = low;
                if !low {
                    continue;
                }
                ("disk_low", format!("⚠️ 💾 {}", size(free)))
            }
            ev = events.recv() => match ev {
                Ok(Event::DownloadCompleted { name, .. }) => ("download_completed", format!("✅ {name}")),
                Ok(Event::SavedSearch { text, new, .. }) => ("saved_search", format!("🔎 {text}: +{new}")),
                Ok(_) | Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return,
            },
        };
        let target = e.cfg().notify.clone();
        if let Err(err) = e.notify(&target, event, &text).await {
            e.log("warn", format!("Could not send a notification: {err}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_gets_its_request() {
        let mut t = Target {
            kind: Kind::Off,
            url: " https://ntfy.sh/mine ".into(),
            token: "123:abc".into(),
            chat: "42".into(),
        };
        assert!(post(&t, "e", "x").is_none());
        t.kind = Kind::Ntfy;
        let (url, h, body) = post(&t, "e", "✅ a").unwrap();
        assert_eq!(
            (url.as_str(), body.as_slice()),
            ("https://ntfy.sh/mine", "✅ a".as_bytes())
        );
        assert!(h.contains(&("Authorization", "Bearer 123:abc".into())));
        t.kind = Kind::Telegram;
        let (url, _, body) = post(&t, "e", "a\"b").unwrap();
        assert_eq!(url, "https://api.telegram.org/bot123:abc/sendMessage");
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!((&v["chat_id"], &v["text"]), (&json!("42"), &json!("a\"b")));
        t.token = "a\r\nX-Evil: 1".into();
        assert!(post(&t, "e", "x").is_none());
    }
}
