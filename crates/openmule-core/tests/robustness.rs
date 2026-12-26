//! Fuzz-style robustness checks. Every parser that reads network or disk input gets random
//! bytes and mutated valid samples: it must return an error instead of panicking or
//! allocating without bound, and what it does accept must survive being saved and read again.
//! Then a running engine gets the same treatment from a peer, a server and over UDP.
//!
//! Deterministic by default, so failures reproduce. `OPENMULE_FUZZ_ROUNDS` raises the round
//! count and `OPENMULE_FUZZ_SEED` changes the inputs; the nightly run does both.

use std::io::Cursor;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Mutex;
use std::time::Duration;

use openmule_core::{Config, Engine, geo, natt, reask, stun, utp};
use openmule_kad::KadId;
use openmule_kad::nodes_dat::{self, Contact};
use openmule_kad::packet::{self as kp, KadMsg};
use openmule_proto::link::{Ed2kLink, FileLink};
use openmule_proto::msg::{self, Offer, PeerHello, RequestParts, SendingPart, ServerMsg};
use openmule_proto::opcodes::{client, ft, proto, st};
use openmule_proto::packet::Packet;
use openmule_proto::tag::{Tag, TagName, TagValue};
use openmule_proto::{AichHash, AichHasher, Md4Hash, aich, crypt};
use openmule_storage::{
    collection, credits, friends_met, known_met, known2_met, part_met, server_met,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};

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

fn number(name: &str, default: u64) -> u64 {
    let v = std::env::var(name).ok().and_then(|v| v.parse().ok());
    v.unwrap_or(default)
}

fn rounds() -> usize {
    number("OPENMULE_FUZZ_ROUNDS", 20_000) as usize
}

fn rng() -> Rng {
    let seed = number("OPENMULE_FUZZ_SEED", 0);
    println!("OPENMULE_FUZZ_SEED={seed}");
    // Spread out, and never 0, where xorshift gets stuck.
    Rng(seed.wrapping_mul(0xD134_2543_DE82_EF95) ^ 0x9E37_79B9_7F4A_7C15 | 1)
}

fn contact() -> Contact {
    Contact {
        id: KadId(0x0123_4567_89AB_CDEF_0123_4567_89AB_CDEF),
        ip: Ipv4Addr::new(1, 2, 3, 4),
        udp_port: 4672,
        tcp_port: 4662,
        version: 9,
        udp_key: None,
        verified: true,
    }
}

fn kad_samples() -> Vec<Vec<u8>> {
    let id = KadId(0x0123_4567_89AB_CDEF_0123_4567_89AB_CDEF);
    let contact = contact();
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

fn hash(n: u8) -> Md4Hash {
    Md4Hash::digest(&[n])
}

/// One valid file of each kind, with something in it.
fn file_samples() -> Vec<Vec<u8>> {
    let text = |s: &str| TagValue::Str(s.into());
    let file_tags = vec![
        Tag::id(ft::FILENAME, text("Ubuntu ñ.iso")),
        Tag::id(ft::FILESIZE, TagValue::U64(5 << 30)),
        Tag::new(TagName::Str(b"codec".to_vec()), text("xvid")),
        Tag::id(0x77, TagValue::Hash(hash(7))),
    ];
    let link = FileLink {
        name: "a b.iso".into(),
        size: 20_000_000,
        hash: hash(1),
        aich: Some(AichHash([5; 20])),
        part_hashes: vec![hash(2), hash(3), hash(4)],
        sources: vec![("example.org".into(), 4662)],
    };
    let link_text = Ed2kLink::File(link.clone()).to_string();
    let known2 = [
        known2_met::header(),
        known2_met::entry(&AichHash([1; 20]), &[AichHash([2; 20]); 3]),
        known2_met::entry(&AichHash([3; 20]), &[AichHash([4; 20])]),
    ]
    .concat();
    vec![
        server_met::serialize(&[server_met::ServerEntry {
            ip: Ipv4Addr::new(5, 6, 7, 8),
            port: 4661,
            tags: vec![
                Tag::id(st::SERVERNAME, text("server")),
                Tag::id(st::UDPFLAGS, TagValue::U32(0x3FB)),
            ],
        }])
        .unwrap(),
        known_met::serialize(&[known_met::KnownFile {
            mtime: 1,
            hash: hash(1),
            part_hashes: vec![hash(2), hash(3)],
            tags: file_tags.clone(),
        }])
        .unwrap(),
        part_met::serialize(&part_met::PartMet {
            version: part_met::VERSION_LARGEFILE,
            mtime: 1,
            hash: hash(1),
            part_hashes: vec![hash(2), hash(3)],
            tags: file_tags,
            gaps: vec![0..180, 9_728_000..5 << 30],
        })
        .unwrap(),
        credits::serialize(&[credits::Credit {
            user_hash: hash(1),
            uploaded: 1,
            downloaded: 5 << 30,
            last_seen: 1,
            public_key: vec![9; 76],
        }])
        .unwrap(),
        friends_met::serialize(&[friends_met::Friend {
            user_hash: hash(1),
            ip: [1, 2, 3, 4].into(),
            port: 4662,
            last_seen: 1,
            last_chatted: 2,
            name: "bob".into(),
            slot: true,
        }])
        .unwrap(),
        nodes_dat::serialize(&[contact(), contact()]),
        collection::serialize(&collection::Collection {
            name: "set".into(),
            files: vec![link.clone(), link],
        })
        .unwrap(),
        known2,
        link_text.into_bytes(),
        b"ed2k://|server|1.2.3.4|4661|/".to_vec(),
        b"1.2.3.0 - 1.2.3.255 , 100 , bad\n2001:db8::/32 , 0 , x\nbad:1.2.3.4-1.2.3.9\n".to_vec(),
        b"1.0.0.0,1.0.0.255,AU\n2001:200::,2001:200:ffff::,JP\n".to_vec(),
    ]
}

/// Payloads of what peers and servers send.
fn message_samples() -> Vec<Vec<u8>> {
    let offers = [Offer {
        hash: hash(1),
        name: "x.avi",
        size: 700 << 20,
        complete: true,
    }];
    let source = [
        &[1, 0][..],
        &[7, 8, 9, 1],
        &[0x36, 0x12],
        &[0; 6],
        &[2; 16],
        &[1],
    ]
    .concat();
    vec![
        msg::offer_files(&offers, 0x0403_0201, 4662, 0).payload,
        msg::shared_dirs(&["films".into(), "music".into()]).payload,
        msg::shared_files(None, &offers, 0x0403_0201, 4662).payload,
        msg::shared_files(Some(b"films"), &offers, 0, 0).payload,
        [&[0][..], b"BM", &[0; 60]].concat(),
        msg::hashset_answer(&hash(1), &[hash(2), hash(3)]).payload,
        msg::encode_part_status(Some(&[true, false, true])),
        RequestParts {
            hash: hash(1),
            ranges: [(0, 180), (180, 360), (0, 0)],
        }
        .packet()
        .payload,
        SendingPart {
            hash: hash(1),
            start: 0,
            data: vec![1; 180],
        }
        .packet()
        .payload,
        reask::ping(&hash(1), &[true, false], 4).payload,
        [&[4][..], &hash(1).0, &source].concat(),
        [
            &[16][..],
            &hash(1).0,
            &[7, 8, 9, 1, 0x36, 0x12, 0, 0, 0, 0, 0, 0, 0, 0, 0x36, 0x12],
        ]
        .concat(),
        // A uTP SYN with a selective ack, and a STUN answer.
        [&[0x41, 1, 0, 5][..], &[0; 16], &[0, 4, 1, 0, 0, 0]].concat(),
        [
            &[1, 1, 0, 12, 0x21, 0x12, 0xA4, 0x42][..],
            &[7; 12],
            &[0, 0x20, 0, 8, 0, 1],
            &[9; 6],
        ]
        .concat(),
    ]
}

/// Reads `b`; what was understood must be readable once saved, and saving that must change
/// nothing more (the first time, small numbers are widened as eMule does).
fn stable<T: PartialEq + std::fmt::Debug, E: std::fmt::Debug>(
    b: &[u8],
    parse: impl Fn(&[u8]) -> Result<T, E>,
    save: impl Fn(&T) -> Option<Vec<u8>>,
) {
    let Some(saved) = parse(b).ok().and_then(|v| save(&v)) else {
        return;
    };
    let v = parse(&saved).unwrap_or_else(|err| panic!("unreadable: {err:?}, from {b:02x?}"));
    let again = save(&v).and_then(|s| parse(&s).ok());
    assert_eq!(again, Some(v), "from {b:02x?}");
}

#[test]
fn parsers_survive_garbage() {
    let mut rng = rng();
    let kad = kad_samples();
    let files = file_samples();
    let mut network = kad.clone();
    network.extend(message_samples());
    // The recovery data of a two-part file, for the reader that rebuilds its hash tree.
    let size = 12_000_000u64;
    let mut hasher = AichHasher::new();
    hasher.update(&vec![3; size as usize]);
    let (root, leaves) = hasher.finish_with_leaves();
    let recovery = [aich::recovery_data(size, &leaves, 1).unwrap()];
    let hash = Md4Hash::digest(b"fuzz");
    for _ in 0..rounds() {
        // Network: TCP stream framing, UDP datagrams, every message decoder.
        let b = rng.input(&network);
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
        let _ = msg::decode_shared_dirs(&b);
        let _ = msg::decode_captcha(&b);
        for opcode in [client::ASKSHAREDFILESANSWER, client::ASKSHAREDFILESDIRANS] {
            let _ = msg::decode_shared_files(&Packet::new(proto::EDONKEY, opcode, b.clone()));
        }
        let _ = crypt::decrypt_kad(&b, [7; 16], 1234);
        let _ = crypt::decrypt_ed2k_udp(&b, &hash, [1, 2, 3, 4].into());
        let _ = crypt::decrypt_server_udp(&b, 77, rng.below(2) == 0);
        let _ = natt::frame(&b, &hash, Ipv4Addr::LOCALHOST.into());
        let _ = utp::Header::parse(&b);
        let _ = stun::parse(&b, &[7; 12]);
        let r = rng.input(&recovery);
        if let Some(got) = aich::read_recovery(size, &root, 1, &r) {
            assert!(
                leaves.ends_with(&got),
                "accepted hashes that are not the file's"
            );
        }
        // Disk: our own files, and eMule's and aMule's that we import.
        let f = rng.input(&files);
        stable(&f, server_met::parse, |v| server_met::serialize(v).ok());
        stable(&f, known_met::parse, |v| known_met::serialize(v).ok());
        stable(&f, credits::parse, |v| credits::serialize(v).ok());
        stable(&f, friends_met::parse, |v| friends_met::serialize(v).ok());
        stable(&f, part_met::parse, |v| part_met::serialize(v).ok());
        let _ = nodes_dat::parse(&f);
        let _ = collection::parse(&f);
        if let Ok((sets, end)) = known2_met::index(Cursor::new(&f)) {
            assert!(end <= f.len() as u64);
            for (root, at) in sets {
                known2_met::read(Cursor::new(&f), at, &root).expect("an indexed set");
            }
        }
        let text = String::from_utf8_lossy(&f);
        let _ = openmule_storage::ipfilter::IpFilter::parse(&text, 127);
        let _ = geo::Countries::parse(&text);
        if let Ok(link) = text.parse::<Ed2kLink>() {
            let again = link.to_string().parse();
            assert_eq!(again.as_ref(), Ok(&link), "from {text}");
        }
    }
}

/// A panic in a background task does not fail a test by itself: remember it.
static PANICS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Reads until the other side is silent or hangs up, so that it gets through what we sent.
/// Returns whether anything came.
async fn drain(s: &mut TcpStream) -> bool {
    let (mut buf, mut any) = ([0; 4096], false);
    let quiet = Duration::from_millis(20);
    while let Ok(Ok(1..)) = tokio::time::timeout(quiet, s.read(&mut buf)).await {
        any = true;
    }
    any
}

/// Any packet of the protocols: a random opcode with a mutated payload.
fn any_packet(rng: &mut Rng, samples: &[Vec<u8>]) -> Packet {
    let protos = [proto::EDONKEY, proto::EMULE, proto::PACKED, proto::KADEMLIA];
    let p = protos[rng.below(protos.len())];
    Packet::new(p, rng.next() as u8, rng.input(samples))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_engine_survives_garbage() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        // The other test's failures are its own.
        if p.location()
            .is_none_or(|l| !l.file().ends_with("robustness.rs"))
        {
            PANICS.lock().unwrap().push(p.to_string());
        }
        before(p);
    }));
    let root = std::env::temp_dir().join(format!("openmule-garbage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let e = Engine::start(Config {
        tcp_port: 0,
        udp_port: 0,
        data_dir: root.join("config"),
        temp_dir: root.join("temp"),
        incoming_dir: root.join("incoming"),
        server_met_url: String::new(),
        nodes_dat_url: String::new(),
        auto_connect: false,
        check_updates: false,
        countries: false,
        protection: false,
        upnp: false,
        ..Config::default()
    })
    .await
    .unwrap();
    let mut rng = rng();
    let mut samples = message_samples();
    samples.extend(kad_samples());
    // The files the samples talk about, so that their packets lead somewhere.
    e.add_download(hash(1), "x.avi", 20_000_000).unwrap();
    let hello = e.hello_info(Ipv4Addr::LOCALHOST.into());

    // A server that answers the login with a Low ID and then talks nonsense.
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();
    let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (mut answered, mut logins) = (0, 0);
    for i in 0..rounds() / 200 {
        let to = SocketAddrV4::new(Ipv4Addr::LOCALHOST, e.udp_port);
        for _ in 0..20 {
            let p = any_packet(&mut rng, &samples).encode_udp();
            udp.send_to(&p, to).await.unwrap();
        }
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", e.tcp_port)).await {
            let mut me = hello.clone();
            me.user_hash = hash(i as u8);
            let mut out = me.packet(false).encode_tcp();
            for _ in 0..rng.below(20) {
                out.extend(any_packet(&mut rng, &samples).encode_tcp());
            }
            if rng.below(4) == 0 {
                out = rng.input(&[out]);
            }
            let _ = s.write_all(&out).await;
            // Let it work through them before the connection goes.
            answered += usize::from(drain(&mut s).await);
        }
        if i % 10 == 0 {
            e.connect_server(Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)));
            let accept = tokio::time::timeout(Duration::from_secs(5), server.accept()).await;
            if let Ok(Ok((mut s, _))) = accept {
                let mut out = Packet::new(proto::EDONKEY, 0x40, vec![5, 0, 0, 0]).encode_tcp();
                for _ in 0..20 {
                    out.extend(any_packet(&mut rng, &samples).encode_tcp());
                }
                let _ = s.write_all(&out).await;
                logins += usize::from(drain(&mut s).await);
            }
        }
    }

    println!("{answered} peers answered, {logins} logins");
    assert!(answered > 0 && logins > 0, "nothing was tested");
    let panics = PANICS.lock().unwrap().clone();
    assert!(panics.is_empty(), "{panics:#?}");
    // And it still talks to a well-behaved peer.
    let mut s = TcpStream::connect(("127.0.0.1", e.tcp_port)).await.unwrap();
    let mut me = hello.clone();
    me.user_hash = Md4Hash::digest(b"polite");
    s.write_all(&me.packet(false).encode_tcp()).await.unwrap();
    let mut head = [0; 6];
    let read = tokio::time::timeout(Duration::from_secs(10), s.read_exact(&mut head)).await;
    read.expect("no answer").unwrap();
    assert_eq!((head[0], head[5]), (proto::EDONKEY, 0x4C), "a hello answer");
    let _ = std::fs::remove_dir_all(&root);
}
