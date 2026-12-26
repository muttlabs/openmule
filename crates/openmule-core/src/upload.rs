//! Upload slots and the waiting queue, ordered by eMule's score
//! (seconds waited × credit ratio).

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use openmule_proto::Md4Hash;
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct Slot {
    pub sid: u64,
    pub user_hash: Md4Hash,
    pub nick: String,
    pub software: String,
    pub addr: SocketAddr,
    pub file: Md4Hash,
    pub sent: u64,
    pub started: Instant,
    /// A LAN peer: it has no quota, since it does not use the internet link.
    pub lan: bool,
}

impl Slot {
    /// Its quota is spent; the next in line may have the slot.
    fn over(&self) -> bool {
        !self.lan && (self.sent >= SESSION_MAX_BYTES || self.started.elapsed() >= SESSION_MAX_TIME)
    }
}

#[derive(Debug, Clone)]
pub struct Waiter {
    /// Live session, if the client is still connected.
    pub sid: Option<u64>,
    pub user_hash: Md4Hash,
    pub nick: String,
    pub software: String,
    pub addr: SocketAddr,
    pub file: Md4Hash,
    pub since: Instant,
    pub last_seen: Instant,
    /// The client supports the crypt layer (for connecting back to it).
    pub crypt: bool,
    /// When we last tried to connect back to give it a slot.
    pub called: Option<Instant>,
}

#[derive(Default)]
pub struct UploadQueue {
    pub active: Vec<Slot>,
    pub waiting: Vec<Waiter>,
    /// PowerShare files: their requesters go ahead of the queue...
    pub power: std::collections::HashSet<Md4Hash>,
    /// ...while fewer than this many slots serve them, so others always get some.
    pub power_slots: usize,
}

/// Longest waiting queue (eMule's default); clients past it may ask again later.
const MAX_WAITING: usize = 5000;
/// A client forgets its place after this long without asking again.
const QUEUE_EXPIRY: Duration = Duration::from_secs(3600);
/// One slot session ends after a part's worth of data (eMule's `SESSIONMAXTRANS`).
const SESSION_MAX_BYTES: u64 = openmule_proto::PARTSIZE + 20 * 1024;
/// ...or after this long (eMule's `SESSIONMAXTIME`).
const SESSION_MAX_TIME: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Serialize)]
pub struct UploadView {
    /// Two-letter country code, "" if unknown.
    pub country: String,
    #[serde(serialize_with = "crate::util::ser_hash")]
    pub user: Md4Hash,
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
        let boost = self
            .active
            .iter()
            .filter(|s| self.power.contains(&s.file))
            .count()
            < self.power_slots;
        let first = |w: &Waiter| boost && self.power.contains(&w.file);
        let mut idx: Vec<usize> = (0..self.waiting.len()).collect();
        idx.sort_by(|&a, &b| {
            let (a, b) = (&self.waiting[a], &self.waiting[b]);
            first(b).cmp(&first(a)).then(score(b).total_cmp(&score(a)))
        });
        idx
    }

    /// A client asks for an upload slot. `Ok` = slot granted, `Err(rank)` = queued.
    /// `lan` peers get a slot at once, beyond `slots`: they do not use the internet link.
    #[allow(clippy::too_many_arguments)]
    pub fn request(
        &mut self,
        sid: u64,
        user_hash: Md4Hash,
        nick: &str,
        software: &str,
        addr: SocketAddr,
        file: Md4Hash,
        slots: usize,
        lan: bool,
        ratio: &dyn Fn(&Md4Hash) -> f32,
    ) -> Result<(), u16> {
        if let Some(s) = self.active.iter_mut().find(|s| s.user_hash == user_hash) {
            s.sid = sid;
            s.file = file;
            return Ok(());
        }
        let now = Instant::now();
        let full = self.waiting.len() >= MAX_WAITING;
        match self.waiting.iter_mut().find(|w| w.user_hash == user_hash) {
            Some(w) => {
                w.sid = Some(sid);
                w.file = file;
                w.last_seen = now;
            }
            None if full && !lan => {
                return Err(MAX_WAITING as u16 + 1);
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
                crypt: false,
                called: None,
            }),
        }
        if lan
            || self.active.len() < slots
                && self
                    .order(ratio)
                    .first()
                    .is_some_and(|&i| self.waiting[i].user_hash == user_hash)
        {
            self.promote(&user_hash);
            if let Some(s) = self.active.iter_mut().find(|s| s.sid == sid) {
                s.lan = lan;
            }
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
            lan: false,
        });
        Some(sid)
    }

    /// Ends a slot (session quota reached or client cancelled); the client may queue again.
    pub fn release(&mut self, sid: u64) {
        self.active.retain(|s| s.sid != sid);
    }

    /// Whether a slot must pass to another client: its quota is spent and somebody is
    /// connected to take it. Until then it goes on, so no slot is ever left empty.
    pub fn turn_over(&self, sid: u64) -> bool {
        self.active.iter().any(|s| s.sid == sid && s.over())
            && self.waiting.iter().any(|w| w.sid.is_some())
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
            crypt: false,
            called: None,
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

    /// A new session with a waiting client: it can take a slot over it.
    pub fn attach(&mut self, user: &Md4Hash, sid: u64, crypt: bool) {
        if let Some(w) = self.waiting.iter_mut().find(|w| w.user_hash == *user) {
            w.sid = Some(sid);
            w.crypt = crypt;
            w.last_seen = Instant::now();
        }
    }

    /// A waiting client asked again over UDP; returns its rank (1-based) and file.
    pub fn reask(&mut self, ip: IpAddr, ratio: &dyn Fn(&Md4Hash) -> f32) -> Option<(u16, Md4Hash)> {
        let w = self.waiting.iter_mut().find(|w| w.addr.ip() == ip)?;
        w.last_seen = Instant::now();
        let (user, file) = (w.user_hash, w.file);
        Some((
            self.rank_of(&user, ratio).min(u16::MAX as usize) as u16,
            file,
        ))
    }

    pub fn cancel(&mut self, user: &Md4Hash) {
        self.active.retain(|s| s.user_hash != *user);
        self.waiting.retain(|w| w.user_hash != *user);
    }

    /// Fills free slots with the best connected waiters; returns their sessions, and the
    /// disconnected high-ID waiters to connect back to for the slots still free or whose
    /// quota is spent.
    pub fn grant(
        &mut self,
        slots: usize,
        ratio: &dyn Fn(&Md4Hash) -> f32,
    ) -> (Vec<u64>, Vec<(SocketAddr, Option<Md4Hash>)>) {
        let now = Instant::now();
        self.waiting
            .retain(|w| now.duration_since(w.last_seen) < QUEUE_EXPIRY);
        let mut out = Vec::new();
        while self.active.len() < slots {
            let order = self.order(ratio);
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
        // eMule clients drop the connection once queued and expect a call when their turn
        // comes. Call the best ones back; the new session attaches and is promoted then.
        let kept = self.active.iter().filter(|s| !s.over()).count();
        let ready = self.waiting.iter().filter(|w| w.sid.is_some()).count();
        let free = slots.saturating_sub(kept + ready);
        let mut call = Vec::new();
        for i in self.order(ratio) {
            if call.len() >= free {
                break;
            }
            let w = &mut self.waiting[i];
            if w.sid.is_none()
                && !openmule_proto::msg::is_low_id(crate::ipv6::peer_id(&w.addr))
                && w.called
                    .is_none_or(|t| now.duration_since(t) > Duration::from_secs(120))
            {
                w.called = Some(now);
                call.push((w.addr, w.crypt.then_some(w.user_hash)));
            }
        }
        (out, call)
    }

    pub fn add_sent(&mut self, sid: u64, n: u64) {
        if let Some(s) = self.active.iter_mut().find(|s| s.sid == sid) {
            s.sent += n;
        }
    }

    pub fn is_active(&self, sid: u64) -> bool {
        self.active.iter().any(|s| s.sid == sid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddrV4;

    #[test]
    fn lan_peers_skip_the_queue() {
        let mut q = UploadQueue::default();
        let addr = SocketAddr::from(SocketAddrV4::new([192, 168, 1, 2].into(), 4662));
        let one = |_: &Md4Hash| 1.0;
        let (a, b) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        let f = Md4Hash::default();
        assert_eq!(q.request(1, a, "", "", addr, f, 1, false, &one), Ok(()));
        assert_eq!(q.request(2, b, "", "", addr, f, 1, true, &one), Ok(()));
        assert!(q.is_active(2));
    }

    #[test]
    fn a_spent_slot_passes_to_whoever_comes_back() {
        let mut q = UploadQueue::default();
        let addr = |n| SocketAddr::from(SocketAddrV4::new([8, 8, 8, n].into(), 4662));
        let one = |_: &Md4Hash| 1.0;
        let (a, b) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        let f = Md4Hash::default();
        assert_eq!(q.request(1, a, "", "", addr(1), f, 1, false, &one), Ok(()));
        q.add_sent(1, SESSION_MAX_BYTES);
        assert!(!q.turn_over(1), "nobody waits");
        assert_eq!(q.request(2, b, "", "", addr(2), f, 1, false, &one), Err(1));
        q.detach(2);
        // Queued clients disconnect: it is called, and the slot goes on meanwhile.
        assert!(!q.turn_over(1));
        let (granted, call) = q.grant(1, &one);
        assert!(granted.is_empty() && call.len() == 1 && call[0].0 == addr(2));
        q.attach(&b, 3, false);
        assert!(q.turn_over(1));
        q.requeue(1);
        assert_eq!(q.grant(1, &one).0, [3]);
        // LAN peers keep theirs.
        q.active[0].lan = true;
        q.add_sent(3, SESSION_MAX_BYTES);
        assert!(!q.turn_over(3));
    }

    #[test]
    fn full_queue_takes_no_more() {
        let mut q = UploadQueue::default();
        let addr = SocketAddr::from(SocketAddrV4::new([8, 8, 8, 8].into(), 1));
        let one = |_: &Md4Hash| 1.0;
        let f = Md4Hash::default();
        let (a, b) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        assert_eq!(q.request(1, a, "", "", addr, f, 0, false, &one), Err(1));
        let w = q.waiting[0].clone();
        q.waiting.extend((1..MAX_WAITING).map(|i| Waiter {
            user_hash: Md4Hash::digest(&i.to_le_bytes()),
            ..w.clone()
        }));
        let full = Err(MAX_WAITING as u16 + 1);
        assert_eq!(q.request(2, b, "", "", addr, f, 0, false, &one), full);
        assert_eq!(q.waiting.len(), MAX_WAITING);
        assert_eq!(q.request(3, b, "", "", addr, f, 0, true, &one), Ok(()));
    }

    #[test]
    fn powershare_goes_first_but_leaves_slots() {
        let mut q = UploadQueue::default();
        let addr = SocketAddr::from(SocketAddrV4::new([8, 8, 8, 8].into(), 1));
        let one = |_: &Md4Hash| 1.0;
        let (rare, common) = (Md4Hash::digest(b"rare"), Md4Hash::digest(b"common"));
        q.power.insert(rare);
        q.power_slots = 1;
        let (a, b, c) = (
            Md4Hash::digest(b"a"),
            Md4Hash::digest(b"b"),
            Md4Hash::digest(b"c"),
        );
        assert_eq!(
            q.request(1, a, "", "", addr, common, 0, false, &one),
            Err(1)
        );
        q.waiting[0].since -= Duration::from_secs(1000);
        assert_eq!(q.request(2, b, "", "", addr, rare, 0, false, &one), Err(1));
        assert_eq!(q.request(3, c, "", "", addr, rare, 0, false, &one), Err(2));
        assert_eq!(q.grant(2, &one).0, [2, 1]);
    }

    #[test]
    fn slots_then_queue_then_grant() {
        let mut q = UploadQueue::default();
        let addr = SocketAddr::from(SocketAddrV4::new([127, 0, 0, 1].into(), 1));
        let one = |_: &Md4Hash| 1.0;
        let (a, b) = (Md4Hash::digest(b"a"), Md4Hash::digest(b"b"));
        let f = Md4Hash::default();
        assert_eq!(q.request(1, a, "", "", addr, f, 1, false, &one), Ok(()));
        assert_eq!(q.request(2, b, "", "", addr, f, 1, false, &one), Err(1));
        assert!(q.grant(1, &one).0.is_empty());
        q.release(1);
        assert_eq!(q.grant(1, &one).0, [2]);
        assert!(q.is_active(2));
        // A disconnected waiter is called back once, not on every tick.
        let c = Md4Hash::digest(b"c");
        let far = SocketAddr::from(SocketAddrV4::new([8, 8, 8, 8].into(), 4662));
        assert_eq!(q.request(3, c, "", "", far, f, 1, false, &one), Err(1));
        q.detach(3);
        q.release(2);
        assert_eq!(q.grant(1, &one), (vec![], vec![(far, None)]));
        assert!(q.grant(1, &one).1.is_empty());
        q.attach(&c, 4, true);
        assert_eq!(q.grant(1, &one).0, [4]);
    }
}
