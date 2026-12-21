//! Routing table (one K-bucket per shared-prefix length) and the iterative
//! lookup state machine. No I/O: callers feed packets and send what it returns.

use std::collections::{HashMap, HashSet};
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use crate::nodes_dat::Contact;
use crate::{K, KadId};

/// eMule's `SEARCHTOLERANCE`: nodes whose distance has its top 32 bits below
/// this are close enough to receive the actual search/publish request.
pub const SEARCH_TOLERANCE: u32 = 0x0100_0000;
/// Contacts from one /24 the table holds at most.
const MAX_PER_SUBNET: usize = 10;
/// Parallel requests per lookup round (Kademlia's alpha).
pub const ALPHA: usize = 3;

#[derive(Debug, Clone)]
pub struct Entry {
    pub contact: Contact,
    pub last_seen: Option<Instant>,
    pub failures: u8,
}

impl Entry {
    pub fn alive(&self) -> bool {
        self.last_seen.is_some() && self.failures == 0
    }
}

pub struct RoutingTable {
    pub me: KadId,
    buckets: Vec<Vec<Entry>>,
}

fn bucket_of(me: &KadId, id: &KadId) -> usize {
    (me.distance(id).0.leading_zeros() as usize).min(127)
}

impl RoutingTable {
    pub fn new(me: KadId) -> Self {
        Self {
            me,
            buckets: vec![Vec::new(); 128],
        }
    }

    pub fn len(&self) -> usize {
        self.buckets.iter().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn alive(&self) -> usize {
        self.entries().filter(|e| e.alive()).count()
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.buckets.iter().flatten()
    }

    /// Adds or refreshes a contact. `seen` = it just talked to us.
    pub fn add(&mut self, c: Contact, seen: bool) -> bool {
        if c.id == self.me || c.ip.is_unspecified() || c.udp_port == 0 || c.version < 2 {
            return false;
        }
        // Hardening against routing attacks: one node per IP, at most ten per /24
        // (eMule's limits). The node already at an IP keeps its place.
        let subnet = |ip: Ipv4Addr| u32::from(ip) >> 8;
        let mut same_net = 0;
        let mut taken = false;
        for e in self.entries() {
            if e.contact.id == c.id {
                continue;
            }
            if e.contact.ip == c.ip {
                taken = true;
            }
            same_net += usize::from(subnet(e.contact.ip) == subnet(c.ip));
        }
        let private = c.ip.is_private() || c.ip.is_loopback();
        if !private && (taken || same_net >= MAX_PER_SUBNET) {
            return false;
        }
        let b = &mut self.buckets[bucket_of(&self.me, &c.id)];
        let now = Instant::now();
        if let Some(e) = b.iter_mut().find(|e| e.contact.id == c.id) {
            // Keep a known key unless the contact gave a new one.
            let key = c.udp_key.or(e.contact.udp_key);
            let verified = c.verified || e.contact.verified;
            e.contact = Contact {
                udp_key: key,
                verified,
                ..c
            };
            if seen {
                e.last_seen = Some(now);
                e.failures = 0;
            }
            return true;
        }
        let entry = Entry {
            contact: c,
            last_seen: seen.then_some(now),
            failures: 0,
        };
        if b.len() < K {
            b.push(entry);
            return true;
        }
        // Full: replace a dead or never-seen contact.
        if let Some(i) = b.iter().position(|e| !e.alive()) {
            b[i] = entry;
            return true;
        }
        false
    }

    pub fn get_mut(&mut self, id: &KadId) -> Option<&mut Entry> {
        let i = bucket_of(&self.me, id);
        self.buckets[i].iter_mut().find(|e| e.contact.id == *id)
    }

    pub fn by_addr(&self, ip: Ipv4Addr, udp_port: u16) -> Option<&Entry> {
        self.entries()
            .find(|e| e.contact.ip == ip && e.contact.udp_port == udp_port)
    }

    pub fn seen(&mut self, id: &KadId) {
        if let Some(e) = self.get_mut(id) {
            e.last_seen = Some(Instant::now());
            e.failures = 0;
        }
    }

    /// A request went unanswered; contacts that keep failing are dropped.
    pub fn failed(&mut self, id: &KadId) {
        let i = bucket_of(&self.me, id);
        let b = &mut self.buckets[i];
        if let Some(p) = b.iter().position(|e| e.contact.id == *id) {
            b[p].failures += 1;
            if b[p].failures >= 3 {
                b.remove(p);
            }
        }
    }

    /// The `n` known contacts closest to `target`, alive ones preferred on ties.
    pub fn closest(&self, target: &KadId, n: usize) -> Vec<Contact> {
        let mut v: Vec<&Entry> = self.entries().filter(|e| e.failures < 2).collect();
        v.sort_by_key(|e| (e.contact.id.distance(target), !e.alive()));
        v.into_iter().take(n).map(|e| e.contact.clone()).collect()
    }

    /// Contacts that have not been heard from for `age`, for liveness pings.
    pub fn stale(&self, age: Duration, n: usize) -> Vec<Contact> {
        let now = Instant::now();
        self.entries()
            .filter(|e| e.last_seen.is_none_or(|t| now.duration_since(t) > age))
            .take(n)
            .map(|e| e.contact.clone())
            .collect()
    }
}

pub fn close_enough(target: &KadId, id: &KadId) -> bool {
    ((target.distance(id).0 >> 96) as u32) < SEARCH_TOLERANCE
}

/// One iterative lookup towards `target`.
pub struct Lookup {
    pub target: KadId,
    /// `KADEMLIA2_REQ` type: contacts wanted per answer.
    pub kind: u8,
    candidates: Vec<Contact>,
    asked: HashSet<KadId>,
    pending: HashMap<KadId, Instant>,
    /// Contacts that answered and are close enough for the action request.
    pub acted: HashSet<KadId>,
    pub started: Instant,
}

impl Lookup {
    pub fn new(target: KadId, kind: u8, seeds: Vec<Contact>) -> Self {
        let mut l = Self {
            target,
            kind,
            candidates: Vec::new(),
            asked: HashSet::new(),
            pending: HashMap::new(),
            acted: HashSet::new(),
            started: Instant::now(),
        };
        l.add(seeds);
        l
    }

    fn add(&mut self, cs: Vec<Contact>) {
        for c in cs {
            if !self.candidates.iter().any(|x| x.id == c.id) {
                self.candidates.push(c);
            }
        }
        let t = self.target;
        self.candidates.sort_by_key(|c| c.id.distance(&t));
        self.candidates.truncate(50);
    }

    /// Contacts to send `KADEMLIA2_REQ` to now; at most `ALPHA` in flight.
    /// Requests older than 3 s count as lost.
    pub fn step(&mut self) -> (Vec<Contact>, Vec<KadId>) {
        let now = Instant::now();
        let lost: Vec<KadId> = self
            .pending
            .iter()
            .filter(|(_, t)| now.duration_since(**t) > Duration::from_secs(3))
            .map(|(id, _)| *id)
            .collect();
        for id in &lost {
            self.pending.remove(id);
        }
        let room = ALPHA.saturating_sub(self.pending.len());
        let next: Vec<Contact> = self
            .candidates
            .iter()
            .filter(|c| !self.asked.contains(&c.id))
            .take(room)
            .cloned()
            .collect();
        for c in &next {
            self.asked.insert(c.id);
            self.pending.insert(c.id, now);
        }
        (next, lost)
    }

    /// A `KADEMLIA2_RES` from `from`. Returns whether `from` should now get the action request.
    pub fn on_response(&mut self, from: &KadId, contacts: Vec<Contact>) -> bool {
        if self.pending.remove(from).is_none() && !self.asked.contains(from) {
            return false;
        }
        self.add(contacts);
        close_enough(&self.target, from) && self.acted.insert(*from)
    }

    pub fn expects(&self, from: &KadId) -> bool {
        self.asked.contains(from)
    }

    /// Nothing left to ask and nothing in flight.
    pub fn exhausted(&self) -> bool {
        self.pending.is_empty() && self.candidates.iter().all(|c| self.asked.contains(&c.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: u128) -> Contact {
        Contact {
            id: KadId(id),
            ip: {
                let h = (id ^ (id >> 100)) as u16;
                Ipv4Addr::new(80, (h >> 8) as u8, h as u8, 1)
            },
            udp_port: 4672,
            tcp_port: 4662,
            version: 8,
            udp_key: None,
            verified: false,
        }
    }

    #[test]
    fn one_node_per_ip_and_ten_per_subnet() {
        let mut t = RoutingTable::new(KadId(0));
        let at = |id: u128, last: u8| Contact {
            ip: Ipv4Addr::new(80, 1, 1, last),
            ..c(id)
        };
        assert!(t.add(at(1 << 120, 1), true));
        assert!(!t.add(at(2 << 120, 1), true), "same IP, other ID");
        assert!(t.add(at(1 << 120, 1), true), "same node again");
        for i in 2..=10 {
            t.add(at(i << 110, i as u8), true);
        }
        assert!(!t.add(at(99 << 100, 50), true), "eleventh in the /24");
    }

    #[test]
    fn buckets_and_closest() {
        let mut t = RoutingTable::new(KadId(0));
        for i in 1..=40u128 {
            t.add(c(i << 100), true);
        }
        assert!(t.len() <= 40);
        let near = t.closest(&KadId(3 << 100), 2);
        assert_eq!(near[0].id, KadId(3 << 100));
        t.failed(&KadId(3 << 100));
        t.failed(&KadId(3 << 100));
        t.failed(&KadId(3 << 100));
        assert!(t.get_mut(&KadId(3 << 100)).is_none());
    }

    #[test]
    fn lookup_converges() {
        let target = KadId(0xAB << 120);
        let mut l = Lookup::new(target, 2, vec![c(1), c(2), c(3), c(4)]);
        let (first, _) = l.step();
        assert_eq!(first.len(), ALPHA);
        // A far node answers with a close one; the close one qualifies for the action.
        assert!(!l.on_response(&first[0].id, vec![c(0xAB << 120 | 5)]));
        let (next, _) = l.step();
        assert_eq!(next[0].id, KadId(0xAB << 120 | 5));
        assert!(l.on_response(&next[0].id, vec![]));
    }
}
