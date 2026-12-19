//! Importing a (fake) aMule profile: identity, credits, servers, shared
//! folders and an unfinished download.

use std::path::Path;
use std::time::Duration;

use openmule_core::download::Download;
use openmule_core::migrate::ImportOptions;
use openmule_core::{Config, Engine};
use openmule_proto::Md4Hash;
use openmule_storage::credits::Credit;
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
        format!("[eMule]\nNick=old\nTempDir={}\n", temp.display()),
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

    let cfg = config(&root);
    let e = Engine::start(cfg.clone()).await.unwrap();
    let rep = e
        .import_profile(
            &am,
            ImportOptions {
                identity: true,
                downloads: true,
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
    assert_eq!(
        std::fs::read(cfg.data_dir.join("userhash.dat")).unwrap(),
        user.0
    );
    assert_eq!(e.state().credits[&peer].downloaded, 7_000_000);
    assert!(e.state().downloads.contains_key(&file));
    assert!(
        !temp.join("001.part.met").exists(),
        "moved out of aMule's temp"
    );
    assert!(e.cfg().shared_dirs.contains(&share));
    e.shutdown().await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let _ = std::fs::remove_dir_all(&root);
}
