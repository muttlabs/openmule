//! Two engines on localhost: one shares a file, the other downloads it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use openmule_core::download::Status;
use openmule_core::{Config, Engine};
use openmule_proto::{PARTSIZE, hash};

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
        ..Config::default()
    }
}

fn pseudo_random(len: usize) -> Vec<u8> {
    let mut x: u32 = 0x1234_5678;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

async fn wait_for(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    for _ in 0..secs * 10 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn download_between_two_engines() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_default())
        .with_test_writer()
        .try_init();
    let root: PathBuf =
        std::env::temp_dir().join(format!("openmule-transfer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (ca, cb) = (config(&root, "alice"), config(&root, "bob"));
    std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
    // Two full parts plus a tail: exercises hash sets, part checks and block picking.
    let data = pseudo_random(2 * PARTSIZE as usize + 123_457);
    std::fs::write(ca.shared_dirs[0].join("sample.bin"), &data).unwrap();
    let expected = hash::hash_reader(&data[..]).unwrap().file;

    let alice = Engine::start(ca).await.unwrap();
    let bob = Engine::start(cb.clone()).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let link = alice.library()[0].link.clone();
    alice.set_note(&expected, 4, "clean copy").unwrap();
    assert_eq!(alice.library()[0].note.rating, 4);
    let with_source = format!("{link}|sources,127.0.0.1:{}|/", alice.tcp_port);
    bob.add_link(&with_source).await.unwrap();

    for i in 0..1200 {
        if bob
            .downloads()
            .first()
            .is_some_and(|d| d.status == Status::Complete)
        {
            break;
        }
        if i % 50 == 49 || i == 1199 {
            let d = bob.downloads()[0].clone();
            let (_, src) = bob.download(&d.hash).unwrap();
            eprintln!("{:?} {} {:?} {:?}", d.status, d.completed, d.hint, src);
            eprintln!("alice uploads: {:?}", alice.uploads());
        }
        assert!(i < 1199, "download did not finish; logs: {:?}", bob.logs());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let got = std::fs::read(cb.incoming_dir.join("sample.bin")).unwrap();
    assert_eq!(hash::hash_reader(&got[..]).unwrap().file, expected);
    assert!(alice.status().uploaded_total >= data.len() as u64);
    // Both proved their identities to each other (Secure User Identification).
    wait_for("secure identification", 10, || {
        alice.state().ident.get(&bob.user_hash) == Some(&true)
            && bob.state().ident.get(&alice.user_hash) == Some(&true)
    })
    .await;
    // Alice's rating and comment reached Bob with the file (OP_FILEDESC).
    let notes = bob.notes(&expected);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!((notes[0].by.as_str(), notes[0].rating), ("alice", 4));
    assert_eq!(notes[0].comment, "clean copy");
    // Bob now shares the finished file.
    wait_for("bob to share", 30, || {
        bob.library().iter().any(|f| f.file.hash == expected)
    })
    .await;
    alice.shutdown().await;
    bob.shutdown().await;
    let _ = std::fs::remove_dir_all(&root);
}
