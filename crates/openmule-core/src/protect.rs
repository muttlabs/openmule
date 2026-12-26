//! Protection against leechers and spam: rules on what a client says about itself,
//! two built-in behaviour checks, and a filter for chat messages.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use openmule_proto::Md4Hash;
use serde::{Deserialize, Serialize};

/// What a rule looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Nick,
    /// Client software and mod name, e.g. "eMule 0.50a MorphXT v12.7".
    Software,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Punishment {
    /// Drop the client and refuse it for two hours.
    Ban,
    /// Keep trading with it, but never upload to it.
    NoUpload,
    /// Upload to it last: a tenth of its queue score.
    LowScore,
}

/// A user rule: `pattern` is matched case-insensitively anywhere in `field`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub field: Field,
    pub pattern: String,
    pub action: Punishment,
}

/// Why a client is punished, for the log and the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub action: Punishment,
    pub reason: String,
}

/// More user hashes than this from one IP within an hour: a hash changer.
const HASHES_PER_IP: usize = 3;
/// Asking for a slot this many times within ten minutes: an aggressive client. It goes to
/// the back of the queue first, since a flaky connection reconnects and asks again; twice
/// as many is no accident and gets a ban.
const ASKS: usize = 4;

#[derive(Default)]
pub struct Guard {
    hashes: HashMap<IpAddr, Vec<(Md4Hash, Instant)>>,
    asks: HashMap<Md4Hash, Vec<Instant>>,
    messages: HashMap<Md4Hash, Vec<Instant>>,
    /// Punished clients and since when; it lasts [`crate::BAN_TIME`].
    punished: HashMap<Md4Hash, (Verdict, Instant)>,
}

impl Guard {
    /// Judges a client after its hello.
    pub fn hello(
        &mut self,
        rules: &[Rule],
        user: Md4Hash,
        ip: IpAddr,
        nick: &str,
        software: &str,
    ) -> Option<Verdict> {
        if let Some(v) = self.verdict(&user) {
            return Some(v.clone());
        }
        let now = Instant::now();
        let seen = self.hashes.entry(ip).or_default();
        seen.retain(|(_, t)| now.duration_since(*t) < Duration::from_secs(3600));
        if !seen.iter().any(|(h, _)| *h == user) {
            seen.push((user, now));
        }
        let verdict = if seen.len() > HASHES_PER_IP {
            Some(Verdict {
                action: Punishment::Ban,
                reason: "changes its user hash".into(),
            })
        } else {
            rules.iter().find_map(|r| {
                let text = match r.field {
                    Field::Nick => nick,
                    Field::Software => software,
                };
                let p = r.pattern.trim().to_lowercase();
                (!p.is_empty() && text.to_lowercase().contains(&p)).then(|| Verdict {
                    action: r.action,
                    reason: format!("matches the rule \"{}\"", r.pattern.trim()),
                })
            })
        };
        if let Some(v) = &verdict {
            self.punished.insert(user, (v.clone(), now));
        }
        verdict
    }

    /// The punishment in force for a client.
    pub fn verdict(&self, user: &Md4Hash) -> Option<&Verdict> {
        self.punished
            .get(user)
            .filter(|(_, t)| t.elapsed() < crate::BAN_TIME)
            .map(|(v, _)| v)
    }

    /// Forgets what is too old to matter.
    pub fn prune(&mut self) {
        let recent = |t: &Instant| t.elapsed() < Duration::from_secs(3600);
        self.hashes.retain(|_, v| v.iter().any(|(_, t)| recent(t)));
        self.asks.retain(|_, v| v.iter().any(recent));
        self.messages.retain(|_, v| v.iter().any(recent));
        self.punished
            .retain(|_, (_, t)| t.elapsed() < crate::BAN_TIME);
    }

    /// A client asks for an upload slot (TCP or UDP); a verdict once it is aggressive.
    pub fn ask(&mut self, user: Md4Hash) -> Option<Verdict> {
        let now = Instant::now();
        let asks = self.asks.entry(user).or_default();
        asks.retain(|t| now.duration_since(*t) < Duration::from_secs(600));
        asks.push(now);
        let asks = asks.len();
        let action = match asks {
            n if n >= 2 * ASKS => Punishment::Ban,
            n if n >= ASKS && self.verdict(&user).is_none() => Punishment::LowScore,
            _ => return None,
        };
        let v = Verdict {
            action,
            reason: "asks for a slot too often".into(),
        };
        self.punished.insert(user, (v.clone(), now));
        Some(v)
    }

    pub fn punishment(&self, user: &Md4Hash) -> Option<Punishment> {
        self.verdict(user).map(|v| v.action)
    }

    /// A chat message that looks like spam: a web link from a stranger, or a flood.
    pub fn is_spam(&mut self, user: Md4Hash, text: &str, known: bool) -> bool {
        let now = Instant::now();
        let sent = self.messages.entry(user).or_default();
        sent.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        sent.push(now);
        let t = text.to_lowercase();
        sent.len() > if known { 60 } else { 5 }
            || !known
                && ["http://", "https://", "www.", "t.me/", "discord.gg"]
                    .iter()
                    .any(|l| t.contains(l))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_and_behaviour() {
        let mut g = Guard::default();
        let ip: IpAddr = [1, 2, 3, 4].into();
        let rules = [Rule {
            field: Field::Software,
            pattern: "BadMod".into(),
            action: Punishment::NoUpload,
        }];
        let h = |n: u8| Md4Hash([n; 16]);
        assert!(g.hello(&rules, h(1), ip, "a", "eMule 0.50a").is_none());
        let v = g
            .hello(&rules, h(2), ip, "b", "eMule 0.50a badmod 1.0")
            .unwrap();
        assert_eq!(v.action, Punishment::NoUpload);
        assert!(g.hello(&rules, h(3), ip, "c", "x").is_none());
        // A fourth hash from the same IP.
        assert_eq!(
            g.hello(&[], h(4), ip, "d", "x").unwrap().action,
            Punishment::Ban
        );
        let u = h(9);
        assert!((0..3).all(|_| g.ask(u).is_none()));
        assert_eq!(g.ask(u).unwrap().action, Punishment::LowScore);
        assert!((0..3).all(|_| g.ask(u).is_none()));
        assert_eq!(g.ask(u).unwrap().action, Punishment::Ban);
        // A punishment ends after two hours.
        assert_eq!(g.punishment(&h(2)), Some(Punishment::NoUpload));
        if let Some(old) = Instant::now().checked_sub(crate::BAN_TIME) {
            g.punished.get_mut(&h(2)).unwrap().1 = old;
            assert_eq!(g.punishment(&h(2)), None);
            g.prune();
            assert!(!g.punished.contains_key(&h(2)) && g.punished.contains_key(&u));
        }
        assert!(g.is_spam(h(5), "visit www.example.com", false));
        assert!(!g.is_spam(h(5), "visit www.example.com", true));
        assert!(!g.is_spam(h(6), "thanks for the file", false));
    }
}
