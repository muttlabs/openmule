//! Importing a (fake) aMule profile: identity, credits, servers, shared
//! folders and an unfinished download.

use std::path::Path;
use std::time::Duration;

use openmule_core::download::Download;
use openmule_core::migrate::ImportOptions;
use openmule_core::{Config, Engine};
use openmule_proto::{AichHash, Md4Hash};
use openmule_storage::credits::Credit;
use openmule_storage::known2_met;
use openmule_storage::server_met::ServerEntry;

fn config(root: &Path) -> Config {
    let d = root.join("openmule");
    Config {
        tcp_port: 0,
        udp_port: 0,
        data_dir: d.join("config"),
        temp_dir: d.join("temp"),
        incoming_dir: d.join("incoming"),
        auto_connect: false,
        kad: false,
        upnp: false,
        countries: false,
        ..Config::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn imports_an_amule_profile() {
    let root = std::env::temp_dir().join(format!("openmule-migrate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let am = root.join(".aMule");
    let (temp, share) = (am.join("Temp"), root.join("Videos"));
    std::fs::create_dir_all(&share).unwrap();
    let user = Md4Hash::digest(b"my old identity");
    let mut prefs = vec![1u8];
    prefs.extend(user.0);
    std::fs::create_dir_all(&am).unwrap();
    std::fs::write(am.join("preferences.dat"), &prefs).unwrap();
    std::fs::write(
        am.join("amule.conf"),
        format!(
            "[eMule]\nNick=old\nPort=5001\nUDPPort=5002\nMaxUpload=300\nMaxDownload=-1\nTempDir={}\n",
            temp.display()
        ),
    )
    .unwrap();
    std::fs::write(
        am.join("shareddir.dat"),
        format!("{}\n/does/not/exist\n", share.display()),
    )
    .unwrap();
    let peer = Md4Hash::digest(b"a friend");
    let credit = Credit {
        user_hash: peer,
        uploaded: 5,
        downloaded: 7_000_000,
        last_seen: 1,
        public_key: Vec::new(),
    };
    std::fs::write(
        am.join("clients.met"),
        openmule_storage::credits::serialize(&[credit]).unwrap(),
    )
    .unwrap();
    let server = ServerEntry {
        ip: "203.0.113.9".parse().unwrap(),
        port: 4661,
        tags: Vec::new(),
    };
    std::fs::write(
        am.join("server.met"),
        openmule_storage::server_met::serialize(&[server]).unwrap(),
    )
    .unwrap();
    let file = Md4Hash::digest(b"half done");
    Download::create(&temp, file, "movie.mkv", 20_000_000).unwrap();
    std::fs::write(
        am.join("known.met"),
        openmule_storage::known_met::serialize(&[]).unwrap(),
    )
    .unwrap();
    let sets = [1, 2].map(|n| (AichHash([n; 20]), vec![AichHash([n + 10; 20]); n as usize]));
    let mut known2 = known2_met::header();
    for (aich, leaves) in &sets {
        known2.extend(known2_met::entry(aich, leaves));
    }
    std::fs::write(am.join("known2_64.met"), &known2).unwrap();

    let cfg = config(&root);
    let e = Engine::start(cfg.clone()).await.unwrap();
    let rep = e
        .import_profile(
            &am,
            ImportOptions {
                identity: true,
                downloads: true,
                settings: true,
            },
        )
        .await
        .unwrap();
    assert!(rep.identity && rep.restart_required, "{rep:?}");
    assert_eq!(
        (rep.credits, rep.servers, rep.shared_dirs, rep.downloads),
        (1, 1, 1, 1),
        "{rep:?}"
    );
    assert_eq!(
        rep.notes.len(),
        1,
        "the missing folder is reported: {rep:?}"
    );
    // As aMule shows it to others.
    let mut marked = user;
    (marked.0[5], marked.0[14]) = (14, 111);
    assert_eq!(
        std::fs::read(cfg.data_dir.join("userhash.dat")).unwrap(),
        marked.0
    );
    assert_eq!(e.state().credits[&peer].downloaded, 7_000_000);
    assert!(e.state().downloads.contains_key(&file));
    assert!(
        !temp.join("001.part.met").exists(),
        "moved out of aMule's temp"
    );
    assert!(e.cfg().shared_dirs.contains(&share));
    let c = e.cfg().clone();
    assert_eq!(
        (c.nick.as_str(), c.tcp_port, c.udp_port),
        ("old", 5001, 5002)
    );
    assert_eq!((c.max_upload_kbps, c.max_download_kbps), (300, 0));
    let ours = std::fs::File::open(cfg.data_dir.join("known2_64.met")).unwrap();
    for (aich, leaves) in &sets {
        let at = e.state().aich_sets[aich];
        assert_eq!(&known2_met::read(&ours, at, aich).unwrap(), leaves);
    }
    e.shutdown().await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connection_profiles_switch_limits() {
    let root = std::env::temp_dir().join(format!("openmule-profiles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut cfg = config(&root);
    cfg.profiles = vec![openmule_core::config::Profile {
        name: "Night".into(),
        max_upload_kbps: 100,
        max_download_kbps: 2000,
        upload_slots: 3,
        max_connections: 50,
    }];
    let e = Engine::start(cfg).await.unwrap();
    assert!(e.use_profile("Day").is_err());
    e.use_profile("Night").unwrap();
    let c = e.cfg().clone();
    assert_eq!(
        (
            c.max_upload_kbps,
            c.max_download_kbps,
            c.upload_slots,
            c.max_connections
        ),
        (100, 2000, 3, 50)
    );
    let mut dup = c.clone();
    dup.profiles.push(dup.profiles[0].clone());
    assert!(
        e.update_config(dup).is_err(),
        "duplicate profile names are refused"
    );
    e.shutdown().await;
    let _ = std::fs::remove_dir_all(&root);
}
