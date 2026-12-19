//! Upload slots and the waiting queue, ordered by eMule's score
//! (seconds waited × credit ratio).

use std::net::SocketAddrV4;
use std::time::{Duration, Instant};

use openmule_proto::Md4Hash;
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct Slot {
    pub sid: u64,
    pub user_hash: Md4Hash,
    pub nick: String,
    pub software: String,
    pub addr: SocketAddrV4,
    pub file: Md4Hash,
    pub sent: u64,
    pub started: Instant,
}

#[derive(Debug, Clone)]
pub struct Waiter {
    /// Live session, if the client is still connected.
    pub sid: Option<u64>,
    pub user_hash: Md4Hash,
    pub nick: String,
    pub software: String,
    pub addr: SocketAddrV4,
    pub file: Md4Hash,
    pub since: Instant,
    pub last_seen: Instant,
}

#[derive(Default)]
pub struct UploadQueue {
    pub active: Vec<Slot>,
    pub waiting: Vec<Waiter>,
}

/// A client forgets its place after this long without asking again.
const QUEUE_EXPIRY: Duration = Duration::from_secs(3600);
/// One slot session ends after a part's worth of data (eMule's `SESSIONMAXTRANS`).
pub const SESSION_MAX_BYTES: u64 = openmule_proto::PARTSIZE + 20 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct UploadView {
    pub nick: String,
    pub software: String,
    pub address: String,
    #[serde(serialize_with = "crate::util::ser_hash")]
    pub file: Md4Hash,
    pub file_name: String,
    pub transferred: u64,
    pub waiting_secs: u64,
    pub rank: usize,
}

impl UploadQueue {
    fn rank_of(&self, user: &Md4Hash, ratio: &dyn Fn(&Md4Hash) -> f32) -> usize {
        let order = self.order(ratio);
        order
            .iter()
            .position(|&i| self.waiting[i].user_hash == *user)
            .map_or(0, |p| p + 1)
    }

    /// Indices into `waiting`, best first.
    pub fn order(&self, ratio: &dyn Fn(&Md4Hash) -> f32) -> Vec<usize> {
        let now = Instant::now();
        let score =
            |w: &Waiter| now.duration_since(w.since).as_secs_f32().max(1.0) * ratio(&w.user_hash);
        let mut idx: Vec<usize> = (0..self.waiting.len()).collect();
        idx.sort_by(|&a, &b| score(&self.waiting[b]).total_cmp(&score(&self.waiting[a])));
        idx
    }

    /// A client asks for an upload slot. `Ok` = slot granted, `Err(rank)` = queued.
    #[allow(clippy::too_many_arguments)]
    pub fn request(
        &mut self,
        sid: u64,
        user_hash: Md4Hash,
        nick: &str,
        software: &str,
        addr: SocketAddrV4,
        file: Md4Hash,
        slots: usize,
        ratio: &dyn Fn(&Md4Hash) -> f32,
    ) -> Result<(), u16> {
        if let Some(s) = self.active.iter_mut().find(|s| s.user_hash == user_hash) {
            s.sid = sid;
            s.file = file;
            return Ok(());
        }
        let now = Instant::now();
        match self.waiting.iter_mut().find(|w| w.user_hash == user_hash) {
            Some(w) => {
                w.sid = Some(sid);
                w.file = file;
                w.last_seen = now;
            }
            None => self.waiting.push(Waiter {
                sid: Some(sid),
                user_hash,
                nick: nick.to_owned(),
                software: software.to_owned(),
                addr,
                file,
                since: now,
                last_seen: now,
            }),
        }
        if self.active.len() < slots
            && self
                .order(ratio)
                .first()
                .is_some_and(|&i| self.waiting[i].user_hash == user_hash)
        {
            self.promote(&user_hash);
            return Ok(());
        }
        Err(self.rank_of(&user_hash, ratio).min(u16::MAX as usize) as u16)
    }

    fn promote(&mut self, user: &Md4Hash) -> Option<u64> {
        let i = self.waiting.iter().position(|w| w.user_hash == *user)?;
        let w = self.waiting.remove(i);
        let sid = w.sid?;
        self.active.push(Slot {
            sid,
            user_hash: w.user_hash,
            nick: w.nick,
            software: w.software,
            addr: w.addr,
            file: w.file,
            sent: 0,
            started: Instant::now(),
        });
        Some(sid)
    }

    /// Ends a slot (session quota reached or client cancelled); the client may queue again.
    pub fn release(&mut self, sid: u64) {
        self.active.retain(|s| s.sid != sid);
    }

    /// Ends a slot session but keeps the client connected and queued
    /// (eMule re-queues clients whose session quota ran out).
    pub fn requeue(&mut self, sid: u64) {
        let Some(i) = self.active.iter().position(|s| s.sid == sid) else {
            return;
        };
        let s = self.active.remove(i);
        let now = Instant::now();
        self.waiting.push(Waiter {
            sid: Some(sid),
            user_hash: s.user_hash,
            nick: s.nick,
            software: s.software,
            addr: s.addr,
            file: s.file,
            since: now,
            last_seen: now,
        });
    }

    /// The session went away: drop its slot and keep its place in the queue.
    pub fn detach(&mut self, sid: u64) {
        self.release(sid);
        for w in &mut self.waiting {
            if w.sid == Some(sid) {
                w.sid = None;
            }
        }
    }

    pub fn cancel(&mut self, user: &Md4Hash) {
        self.active.retain(|s| s.user_hash != *user);
        self.waiting.retain(|w| w.user_hash != *user);
    }

    /// Fills free slots with the best connected waiters; returns their sessions.
    pub fn grant(&mut self, slots: usize, ratio: &dyn Fn(&Md4Hash) -> f32) -> Vec<u64> {
        let now = Instant::now();
        self.waiting
            .retain(|w| now.duration_since(w.last_seen) < QUEUE_EXPIRY);
        let mut out = Vec::new();
        while self.active.len() < slots {
            let order = self.order(ratio);
            // shortcut: only connected waiters are promoted; disconnected ones get their slot
            // when they ask again (eMule reasks every ~20 min). Upgrade: connect back to high IDs.
            let Some(user) = order
                .iter()
                .map(|&i| &self.waiting[i])
                .find(|w| w.sid.is_some())
                .map(|w| w.user_hash)
            else {
                break;
            };
            out.extend(self.promote(&user));
        }
        out
    }

    pub fn add_sent(&mut self, sid: u64, n: u64) -> u64 {
        self.active
            .iter_mut()
            .find(|s| s.sid == sid)
            .map_or(0, |s| {
                s.sent += n;
                s.sent
            })
    }

    pub fn is_active(&self, sid: u64) -> bool {
        self.active.iter().any(|s| s.sid == sid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_then_queue_then_grant() {
        let mut q = UploadQueue::default();
        let addr = SocketAddrV4::new([127, 0, 0, 1].into(), 1);
        let one = |_: &Md4Hash| 1.0;
        let (a, b) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        let f = Md4Hash::default();
        assert_eq!(q.request(1, a, "", "", addr, f, 1, &one), Ok(()));
        assert_eq!(q.request(2, b, "", "", addr, f, 1, &one), Err(1));
        assert!(q.grant(1, &one).is_empty());
        q.release(1);
        assert_eq!(q.grant(1, &one), [2]);
        assert!(q.is_active(2));
    }
}
