//! Fuzz-style robustness check: every parser that reads network or disk input gets
//! random bytes and mutated valid samples, and must return an error instead of
//! panicking or allocating without bound. Deterministic, so failures reproduce.
//! `OPENMULE_FUZZ_ROUNDS` raises the default round count for longer runs.

use openmule_kad::KadId;
use openmule_kad::nodes_dat::Contact;
use openmule_kad::packet::{self as kp, KadMsg};
use openmule_proto::msg::{self, PeerHello, RequestParts, SendingPart, ServerMsg};
use openmule_proto::packet::Packet;
use openmule_proto::{Md4Hash, crypt};
use openmule_storage::{credits, known_met, part_met, server_met};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
    /// Random bytes, or a sample with flipped bytes, a truncated tail, or a length/count
    /// field blown up (the classic allocation bomb).
    fn input(&mut self, samples: &[Vec<u8>]) -> Vec<u8> {
        if samples.is_empty() || self.below(4) == 0 {
            let n = self.below(300);
            return self.bytes(n);
        }
        let mut b = samples[self.below(samples.len())].clone();
        for _ in 0..=self.below(4) {
            if b.is_empty() {
                break;
            }
            let i = self.below(b.len());
            match self.below(4) {
                0 => b[i] ^= 1 << self.below(8),
                1 => b[i] = 0xFF,
                2 => b.truncate(i),
                _ => {
                    let n = self.below(8);
                    let extra = self.bytes(n);
                    b.splice(i..i, extra).for_each(drop);
                }
            }
        }
        b
    }
}

fn rounds() -> usize {
    std::env::var("OPENMULE_FUZZ_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000)
}

fn kad_samples() -> Vec<Vec<u8>> {
    let id = KadId(0x0123_4567_89AB_CDEF_0123_4567_89AB_CDEF);
    let contact = Contact {
        id,
        ip: std::net::Ipv4Addr::new(1, 2, 3, 4),
        udp_port: 4672,
        tcp_port: 4662,
        version: 9,
        udp_key: None,
        verified: true,
    };
    [
        KadMsg::HelloReq(kp::my_hello(id, 4662, 4672, true, false, true)),
        KadMsg::Res {
            target: id,
            contacts: vec![contact.clone(), contact],
        },
        KadMsg::SearchSourceReq {
            target: id,
            start: 0,
            size: 1 << 33,
        },
        KadMsg::SearchRes {
            sender: id,
            target: id,
            answers: vec![(id, Vec::new())],
        },
        KadMsg::FirewallUdp { error: 0, port: 1 },
    ]
    .iter()
    .filter_map(|m| m.encode().ok())
    .map(|p| p.encode_udp())
    .collect()
}

#[test]
fn parsers_survive_garbage() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let kad = kad_samples();
    let files: Vec<Vec<u8>> = vec![
        server_met::serialize(&[]).unwrap(),
        known_met::serialize(&[]).unwrap(),
        credits::serialize(&[]).unwrap(),
        openmule_kad::nodes_dat::serialize(&[]),
    ];
    let hash = Md4Hash::digest(b"fuzz");
    for _ in 0..rounds() {
        // Network: TCP stream framing, UDP datagrams, every message decoder.
        let b = rng.input(&kad);
        let _ = Packet::decode_tcp(&b);
        if let Ok(p) = Packet::decode_udp(&b) {
            let _ = KadMsg::decode(&p);
            if let Ok(u) = p.clone().unpack() {
                let _ = KadMsg::decode(&u);
            }
            let _ = ServerMsg::decode(&p);
            let _ = RequestParts::decode(&p);
            let _ = SendingPart::decode(&p);
        }
        let _ = PeerHello::decode(&b, rng.below(2) == 0);
        let _ = msg::decode_hashset_answer(&b);
        let _ = msg::decode_answer_sources2(&b);
        let _ = msg::decode_global_results(&b);
        let _ = msg::decode_global_sources(&b);
        let _ = msg::ServerStatus::decode(&b);
        let _ = msg::decode_part_status(&mut openmule_proto::io::Reader::new(&b));
        let _ = crypt::decrypt_kad(&b, [7; 16], 1234);
        let _ = crypt::decrypt_ed2k_udp(&b, &hash, std::net::Ipv4Addr::new(1, 2, 3, 4));
        // Disk: eMule/aMule files we import.
        let f = rng.input(&files);
        let _ = server_met::parse(&f);
        let _ = known_met::parse(&f);
        let _ = credits::parse(&f);
        let _ = part_met::parse(&f);
        let _ = openmule_kad::nodes_dat::parse(&f);
        let text = String::from_utf8_lossy(&f);
        let _ = openmule_storage::ipfilter::IpFilter::parse(&text, 127);
        let _ = text.parse::<openmule_proto::link::Ed2kLink>();
    }
}
