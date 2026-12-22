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
        countries: false,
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

/// Flips one byte in place and keeps the modification time: damage the owner can't see,
/// unlike a rewrite, which makes the file unshared until it is hashed again.
fn damage(path: &Path, at: usize) {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .unwrap();
    let when = f.metadata().unwrap().modified().unwrap();
    let mut b = [0];
    f.seek(SeekFrom::Start(at as u64)).unwrap();
    f.read_exact(&mut b).unwrap();
    f.seek(SeekFrom::Start(at as u64)).unwrap();
    f.write_all(&[b[0] ^ 0xFF]).unwrap();
    f.set_modified(when).unwrap();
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

/// Alice serves one bad block; Bob's part check fails and AICH recovery data
/// from Alice pins the damage to that block, so only it is fetched again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn aich_repairs_a_corrupt_part() {
    use openmule_proto::EMBLOCKSIZE;
    let root: PathBuf = std::env::temp_dir().join(format!("openmule-aich-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (ca, mut cb) = (config(&root, "alice"), config(&root, "bob"));
    // Slow enough that the rest of part 0 takes seconds after the damaged block: the
    // test heals Alice's copy in that window (see below).
    cb.max_download_kbps = 2048;
    std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
    let data = pseudo_random(PARTSIZE as usize + 50_000);
    let path = ca.shared_dirs[0].join("sample.bin");
    std::fs::write(&path, &data).unwrap();
    let expected = hash::hash_reader(&data[..]).unwrap().file;

    let alice = Engine::start(ca).await.unwrap();
    let bob = Engine::start(cb.clone()).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let link = alice.library()[0].link.clone();
    let file = alice.library()[0].file.hash;
    assert!(
        link.contains("|h="),
        "the link carries the AICH hash: {link}"
    );
    // Damage one byte in block 5 after hashing: Alice now serves it wrong.
    let bad = 5 * EMBLOCKSIZE as usize + 10;
    damage(&path, bad);
    bob.add_link(&format!("{link}|sources,127.0.0.1:{}|/", alice.tcp_port))
        .await
        .unwrap();
    let logged = |e: &Engine, text: &str| e.logs().iter().any(|l| format!("{l:?}").contains(text));
    // Heal Alice's copy once Bob holds the damaged block, before part 0 is complete. Bob
    // asks for the block again only after he finds the part corrupt, so Alice serves it
    // damaged once; twice would get her banned (rightly) and the download would stall. The
    // recovery data comes from her hash tree, not the file, so AICH still sees the damage.
    let block = 5 * EMBLOCKSIZE..6 * EMBLOCKSIZE;
    let holds_block = || {
        bob.state().downloads.get(&file).is_some_and(|d| {
            !d.gaps
                .0
                .iter()
                .any(|g| g.start < block.end && block.start < g.end)
        })
    };
    for _ in 0..12_000 {
        if holds_block() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(holds_block(), "timed out waiting for the damaged block");
    assert!(
        !logged(&bob, "Part 0 of a download was corrupt"),
        "healed too late: part 0 was already complete"
    );
    {
        // Alice checks the file's time before each read, and the heal moves it for an
        // instant: she would stop serving it. Holding her state keeps her from starting a
        // read meanwhile; the pause lets one already past that point finish.
        let _hold = alice.state();
        std::thread::sleep(Duration::from_millis(50));
        damage(&path, bad);
    }
    wait_for("the bad part", 120, || {
        logged(&bob, "Part 0 of a download was corrupt")
    })
    .await;
    wait_for("AICH repair", 120, || {
        logged(&bob, "AICH repaired part 0: 52 of 53")
    })
    .await;
    wait_for("download", 120, || {
        bob.downloads()
            .first()
            .is_some_and(|d| d.status == Status::Complete)
    })
    .await;
    let got = std::fs::read(cb.incoming_dir.join("sample.bin")).unwrap();
    assert_eq!(hash::hash_reader(&got[..]).unwrap().file, expected);
    alice.shutdown().await;
    bob.shutdown().await;
    let _ = std::fs::remove_dir_all(&root);
}

/// A source that keeps sending the same bad block is banned, and the engine stays
/// responsive afterwards (banning once deadlocked the engine's state lock).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn persistent_corruption_bans_the_source() {
    use openmule_proto::EMBLOCKSIZE;
    let root: PathBuf = std::env::temp_dir().join(format!("openmule-ban-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (ca, cb) = (config(&root, "alice"), config(&root, "bob"));
    std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
    let data = pseudo_random(PARTSIZE as usize + 50_000);
    let path = ca.shared_dirs[0].join("sample.bin");
    std::fs::write(&path, &data).unwrap();

    let alice = Engine::start(ca).await.unwrap();
    let bob = Engine::start(cb).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let link = alice.library()[0].link.clone();
    damage(&path, 5 * EMBLOCKSIZE as usize + 10);
    bob.add_link(&format!("{link}|sources,127.0.0.1:{}|/", alice.tcp_port))
        .await
        .unwrap();
    wait_for("the ban", 120, || {
        bob.logs()
            .iter()
            .any(|l| format!("{l:?}").contains("Banned 127.0.0.1"))
    })
    .await;
    assert_eq!(bob.downloads().len(), 1);
    assert_ne!(bob.downloads()[0].status, Status::Complete);
    alice.shutdown().await;
    bob.shutdown().await;
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn upload_survives_a_file_that_shrinks() {
    // Reads past the new end fail.
    upload_of_a_changed_file("shrinks", |p| std::fs::write(p, b"rewritten").unwrap(), 9).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn upload_stops_for_a_file_rewritten_in_place() {
    // Same size, so reads still work: only the modification time tells.
    let size = 2 * PARTSIZE as usize;
    let rewrite = |p: &Path| {
        let f = std::fs::File::create(p).unwrap();
        std::io::Write::write_all(&mut &f, &vec![7; size]).unwrap();
        // Hashing and the rewrite may share a second; mtimes are compared in seconds.
        f.set_modified(std::time::SystemTime::now() + Duration::from_secs(5))
            .unwrap();
    };
    upload_of_a_changed_file("rewritten", rewrite, size as u64).await;
}

async fn upload_of_a_changed_file(name: &str, change: impl Fn(&Path), new_size: u64) {
    let root: PathBuf =
        std::env::temp_dir().join(format!("openmule-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (ca, mut cb) = (config(&root, "alice"), config(&root, "bob"));
    cb.max_download_kbps = 512;
    std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
    let path = ca.shared_dirs[0].join("sample.bin");
    std::fs::write(&path, pseudo_random(2 * PARTSIZE as usize)).unwrap();

    let alice = Engine::start(ca).await.unwrap();
    let bob = Engine::start(cb).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let link = alice.library()[0].link.clone();
    let file = alice.library()[0].file.hash;
    bob.add_link(&format!("{link}|sources,127.0.0.1:{}|/", alice.tcp_port))
        .await
        .unwrap();
    wait_for("bob to receive data", 60, || {
        bob.downloads().first().is_some_and(|d| d.completed > 0)
    })
    .await;
    change(&path);
    let logged = |e: &Engine, text: &str| e.logs().iter().any(|l| format!("{l:?}").contains(text));
    wait_for("the read error", 30, || logged(&alice, "Cannot upload")).await;
    // Bob drops Alice as a source of that file instead of waiting on a dead session.
    wait_for("bob to drop the source", 10, || {
        bob.state()
            .downloads
            .get(&file)
            .is_some_and(|d| d.sources.is_empty())
    })
    .await;
    // Alice shares the file again under its new content.
    wait_for("alice to rehash", 60, || {
        alice.library().iter().any(|f| f.file.size == new_size)
    })
    .await;
    assert!(alice.library().iter().all(|f| f.file.hash != file));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_rescan_rehashes_a_changed_file() {
    let root: PathBuf =
        std::env::temp_dir().join(format!("openmule-rescan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let ca = config(&root, "alice");
    std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
    let path = ca.shared_dirs[0].join("sample.bin");
    std::fs::write(&path, vec![1; 1000]).unwrap();
    let alice = Engine::start(ca).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let old = alice.library()[0].file.hash;
    let f = std::fs::File::create(&path).unwrap();
    std::io::Write::write_all(&mut &f, &[2; 1000]).unwrap();
    f.set_modified(std::time::SystemTime::now() + Duration::from_secs(5))
        .unwrap();
    drop(f);
    alice.clone().rescan().await;
    let lib = alice.library();
    assert_eq!(lib.len(), 1, "one entry per file");
    assert_ne!(lib[0].file.hash, old);
}

/// One upload slot and two clients: the second gets its turn when the first has had a
/// part's worth, not when it has the whole file.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn upload_slots_take_turns() {
    let root: PathBuf = std::env::temp_dir().join(format!("openmule-turns-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let ca = Config {
        upload_slots: 1,
        max_upload_kbps: 8 * 1024,
        ..config(&root, "alice")
    };
    std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
    let data = pseudo_random(4 * PARTSIZE as usize);
    std::fs::write(ca.shared_dirs[0].join("sample.bin"), &data).unwrap();
    let alice = Engine::start(ca).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let link = format!(
        "{}|sources,127.0.0.1:{}|/",
        alice.library()[0].link,
        alice.tcp_port
    );
    let bob = Engine::start(config(&root, "bob")).await.unwrap();
    bob.add_link(&link).await.unwrap();
    wait_for("bob to start", 20, || bob.downloads()[0].completed > 0).await;
    let carol = Engine::start(config(&root, "carol")).await.unwrap();
    carol.add_link(&link).await.unwrap();
    wait_for("carol's turn", 30, || carol.downloads()[0].completed > 0).await;
    assert_ne!(bob.downloads()[0].status, Status::Complete);
    for (e, name) in [(&bob, "bob"), (&carol, "carol")] {
        wait_for(name, 60, || e.downloads()[0].status == Status::Complete).await;
    }
    for e in [alice, bob, carol] {
        e.shutdown().await;
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Scans started together leave known.met whole, and settings survive a restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn overlapping_scans_keep_known_files() {
    let root: PathBuf = std::env::temp_dir().join(format!("openmule-scans-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let ca = config(&root, "alice");
    let dir = ca.shared_dirs[0].clone();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("old.bin"), b"old").unwrap();
    let alice = Engine::start(ca.clone()).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let old = alice.library()[0].file.hash;
    for i in 0..5 {
        std::fs::write(dir.join(format!("{i}.bin")), format!("file {i}")).unwrap();
    }
    for _ in 0..10 {
        tokio::spawn(alice.clone().rescan());
        tokio::time::sleep(Duration::from_millis(20)).await;
        alice.save_known();
        let met = std::fs::read(ca.data_dir.join("known.met")).unwrap();
        let known = openmule_storage::known_met::parse(&met).unwrap();
        assert!(known.iter().any(|k| k.hash == old));
    }
    wait_for("the new files", 30, || alice.library().len() == 6).await;
    alice.shutdown().await;
    let met = std::fs::read(ca.data_dir.join("known.met")).unwrap();
    assert_eq!(openmule_storage::known_met::parse(&met).unwrap().len(), 6);
    let _ = std::fs::remove_dir_all(&root);
}

/// A small file is one block: when it arrives damaged, the client asks for the very block
/// it was just sent, and gets it again within seconds, not after the connection idles out.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_block_is_sent_again() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_default())
        .with_test_writer()
        .try_init();
    let root: PathBuf = std::env::temp_dir().join(format!("openmule-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (ca, cb) = (config(&root, "alice"), config(&root, "bob"));
    std::fs::create_dir_all(&ca.shared_dirs[0]).unwrap();
    let path = ca.shared_dirs[0].join("sample.bin");
    std::fs::write(&path, pseudo_random(100_000)).unwrap();
    let alice = Engine::start(ca).await.unwrap();
    let bob = Engine::start(cb).await.unwrap();
    wait_for("alice to hash", 60, || alice.library().len() == 1).await;
    let link = alice.library()[0].link.clone();
    damage(&path, 10);
    bob.add_link(&format!("{link}|sources,127.0.0.1:{}|/", alice.tcp_port))
        .await
        .unwrap();
    wait_for("the bad block", 30, || {
        bob.logs()
            .iter()
            .any(|l| format!("{l:?}").contains("Part 0 of a download was corrupt"))
    })
    .await;
    {
        let _hold = alice.state();
        std::thread::sleep(Duration::from_millis(50));
        damage(&path, 10);
    }
    wait_for("the download", 40, || {
        bob.downloads()[0].status == Status::Complete
    })
    .await;
    alice.shutdown().await;
    bob.shutdown().await;
    let _ = std::fs::remove_dir_all(&root);
}
