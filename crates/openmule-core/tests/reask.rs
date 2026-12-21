//! UDP queue reasks in both roles, driven through the packet handler.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::Path;
use std::time::{Duration, Instant};

use openmule_core::download::{Source, SourceState};
use openmule_core::{Config, Engine, reask};
use openmule_proto::Md4Hash;
use openmule_proto::opcodes::emule_udp as op;
use openmule_proto::packet::Packet;

fn config(root: &Path, name: &str) -> Config {
    let d = root.join(name);
    Config {
        nick: name.into(),
        tcp_port: 0,
        udp_port: 0,
        data_dir: d.join("config"),
        temp_dir: d.join("temp"),
        incoming_dir: d.join("incoming"),
        shared_dirs: vec![d.join("shared")],
        auto_connect: false,
        kad: false,
        upnp: false,
        countries: false,
        ..Config::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reask_ping_and_answer() {
    let root = std::env::temp_dir().join(format!("openmule-reask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let c = config(&root, "alice");
    std::fs::create_dir_all(&c.shared_dirs[0]).unwrap();
    std::fs::write(c.shared_dirs[0].join("a.bin"), vec![1u8; 5000]).unwrap();
    let e = Engine::start(c).await.unwrap();
    for _ in 0..100 {
        if e.library().len() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let file = e.library()[0].file.hash;
    let peer = SocketAddrV4::new(Ipv4Addr::new(9, 9, 9, 9), 4672);

    // Uploader: unknown clients get no answer, unknown files a FILENOTFOUND.
    let ping = reask::ping(&file, &[true], 4);
    assert!(reask::on_packet(&e, peer.into(), &ping).is_none());
    let other = reask::ping(&Md4Hash::digest(b"nope"), &[true], 4);
    assert_eq!(
        reask::on_packet(&e, peer.into(), &other).unwrap().0.opcode,
        op::FILENOTFOUND
    );
    // A queued client gets its rank, after our (complete) part status.
    {
        let mut st = e.state();
        let user = Md4Hash::digest(b"bob");
        let _ = st.uploads.request(
            1,
            user,
            "bob",
            "",
            SocketAddrV4::new(*peer.ip(), 4662).into(),
            file,
            0,
            false,
            &|_| 1.0,
        );
        st.uploads.detach(1);
    }
    let (ack, _) = reask::on_packet(&e, peer.into(), &ping).unwrap();
    assert_eq!(ack.opcode, op::REASKACK);
    assert_eq!(ack.payload, [0, 0, 1, 0]);

    // Downloader: an answer to our pending reask updates the source.
    let want = Md4Hash::digest(b"want");
    e.add_link(&format!("ed2k://|file|w.bin|20000000|{want}|/"))
        .await
        .unwrap();
    {
        let mut st = e.state();
        let d = st.downloads.get_mut(&want).unwrap();
        let mut s = Source::new(openmule_proto::msg::ip_to_id(*peer.ip()), 4662);
        s.udp_port = peer.port();
        s.udp_version = 4;
        s.state = SourceState::Queued;
        s.reask_sent = Some(Instant::now());
        d.sources.insert((s.client_id, s.port), s);
    }
    let ans = Packet::new(0xC5, op::REASKACK, vec![3, 0, 0b101, 7, 0]);
    assert!(reask::on_packet(&e, peer.into(), &ans).is_none());
    {
        let st = e.state();
        let s = st.downloads[&want].sources.values().next().unwrap();
        assert_eq!((s.queue_rank, s.reask_sent), (7, None));
        assert_eq!(s.parts.as_deref(), Some(&[true, false, true][..]));
    }
    let nf = Packet::new(0xC5, op::FILENOTFOUND, vec![]);
    e.state()
        .downloads
        .get_mut(&want)
        .unwrap()
        .sources
        .values_mut()
        .next()
        .unwrap()
        .reask_sent = Some(Instant::now());
    reask::on_packet(&e, peer.into(), &nf);
    assert!(e.state().downloads[&want].sources.is_empty());

    // An IPv6 source is matched by its address, never by a stand-in ID.
    let v6: std::net::SocketAddr = "[2001:4860::9]:4672".parse().unwrap();
    {
        let mut st = e.state();
        let d = st.downloads.get_mut(&want).unwrap();
        let mut s = Source::new(0xFF00_0001, 4662);
        s.ipv6 = Some("2001:4860::9".parse().unwrap());
        s.udp_port = 4672;
        s.udp_version = 3;
        s.state = SourceState::Queued;
        s.reask_sent = Some(Instant::now());
        d.sources.insert((s.client_id, s.port), s);
    }
    reask::on_packet(&e, "[2001:4860::8]:4672".parse().unwrap(), &ans);
    assert!(
        e.state().downloads[&want]
            .sources
            .values()
            .next()
            .unwrap()
            .reask_sent
            .is_some()
    );
    reask::on_packet(&e, v6, &Packet::new(0xC5, op::REASKACK, vec![9, 0]));
    assert_eq!(
        e.state().downloads[&want]
            .sources
            .values()
            .next()
            .unwrap()
            .queue_rank,
        9
    );

    // A direct callback request (Kad source type 6) makes a firewalled us connect out.
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut req = l.local_addr().unwrap().port().to_le_bytes().to_vec();
    req.extend_from_slice(&[0; 17]);
    let cb = Packet::new(0xC5, op::DIRECTCALLBACKREQ, req);
    let local = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 4672);
    reask::on_packet(&e, local.into(), &cb); // not firewalled: ignored
    let quiet = tokio::time::timeout(Duration::from_millis(500), l.accept()).await;
    assert!(quiet.is_err());
    e.state().kad.firewalled = true;
    reask::on_packet(&e, local.into(), &cb);
    tokio::time::timeout(Duration::from_secs(5), l.accept())
        .await
        .expect("callback connection")
        .unwrap();
    e.shutdown().await;
    let _ = std::fs::remove_dir_all(&root);
}
