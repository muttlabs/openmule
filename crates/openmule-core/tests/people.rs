//! Friends, chat and shared file lists between engines on localhost.

use std::path::{Path, PathBuf};
use std::time::Duration;

use openmule_core::download::Status;
use openmule_core::people::{Audience, From};
use openmule_core::{Config, Engine};
use openmule_proto::Md4Hash;

async fn engine(root: &Path, name: &str) -> Engine {
    let d = root.join(name);
    Engine::start(Config {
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
        stun: false,
        countries: false,
        check_updates: false,
        ..Config::default()
    })
    .await
    .unwrap()
}

fn root(name: &str) -> PathBuf {
    let r = std::env::temp_dir().join(format!("openmule-people-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&r);
    r
}

async fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    for _ in 0..300 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for {what}");
}

fn befriend(e: &Engine, other: &Engine) {
    let at = format!("127.0.0.1:{}", other.tcp_port);
    e.set_friend(other.user_hash, None, Some(&at), None)
        .unwrap();
}

/// What was said with `user`, oldest first.
fn lines(e: &Engine, user: &Md4Hash) -> Vec<(From, String)> {
    let chats = e.people().chats;
    let chat = chats.into_iter().find(|c| c.user == *user);
    chat.map_or(Vec::new(), |c| {
        c.lines.into_iter().map(|l| (l.from, l.text)).collect()
    })
}

/// The files `user` shows us, once their list is complete.
async fn browse(e: &Engine, user: Md4Hash) -> (u32, Vec<String>) {
    let id = e.browse(user).unwrap();
    wait_for("the list", || !e.search(id).unwrap().running).await;
    let v = e.search(id).unwrap();
    assert!(v.user);
    let mut names: Vec<_> = v.results.into_iter().map(|r| r.name).collect();
    names.sort();
    (id, names)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn friends_talk() {
    let root = root("chat");
    let (alice, bob) = (engine(&root, "alice").await, engine(&root, "bob").await);
    let (a, b) = (alice.user_hash, bob.user_hash);
    assert!(alice.send_message(b, "hi").is_err(), "nobody we know");
    befriend(&alice, &bob);
    alice.send_message(b, "hi, ¿qué tal?").unwrap();
    wait_for("the message", || bob.status().unread == 1).await;
    assert_eq!(lines(&bob, &a), [(From::Them, "hi, ¿qué tal?".into())]);
    // Alice learned Bob's name when they met.
    wait_for("the name", || alice.people().friends[0].nick == "bob").await;
    bob.read_chat(&a);
    assert_eq!(bob.status().unread, 0);
    // Bob answers over the same connection, and may send links to who wrote first.
    bob.send_message(a, "fine: https://openmule.net").unwrap();
    wait_for("the answer", || lines(&alice, &b).len() == 2).await;

    // A stranger's link is spam, and with friends only, all they write is.
    let carol = engine(&root, "carol").await;
    befriend(&carol, &alice);
    carol.send_message(a, "see https://example.com").unwrap();
    carol.send_message(a, "hello").unwrap();
    wait_for("carol", || lines(&alice, &carol.user_hash).len() == 1).await;
    alice.cfg().friends_only_messages = true;
    carol.send_message(a, "are you there?").unwrap();
    bob.send_message(a, "last").unwrap();
    wait_for("bob", || lines(&alice, &b).len() == 3).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(lines(&alice, &carol.user_hash).len(), 1);

    // Somebody else has the address now: said at once, though that connection goes on.
    let dave = Md4Hash([7; 16]);
    let at = format!("127.0.0.1:{}", carol.tcp_port);
    bob.set_friend(dave, None, Some(&at), None).unwrap();
    bob.send_message(dave, "dave?").unwrap();
    wait_for("the note about dave", || lines(&bob, &dave).len() == 2).await;
    assert!(lines(&carol, &b).is_empty());

    // Nobody there: the message says so.
    bob.shutdown().await;
    wait_for("bob to leave", || !alice.people().friends[0].connected).await;
    drop(bob);
    alice.send_message(b, "bye").unwrap();
    wait_for("the note", || {
        lines(&alice, &b)
            .last()
            .is_some_and(|l| l.0 == From::Note && l.1.contains("did not arrive"))
    })
    .await;

    // The friends list outlives a restart.
    alice
        .set_friend(b, Some("Bobby"), None, Some(true))
        .unwrap();
    alice.shutdown().await;
    let alice = engine(&root, "alice").await;
    let f = &alice.people().friends[0];
    assert_eq!((f.user, f.nick.as_str(), f.slot), (b, "Bobby", true));
    assert!(alice.remove_friend(&b));
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn shared_files_are_shown_to_those_allowed() {
    let root = root("shares");
    let films = root.join("bob/shared/Films");
    std::fs::create_dir_all(&films).unwrap();
    std::fs::write(films.join("one.avi"), vec![1; 300_000]).unwrap();
    std::fs::write(root.join("bob/shared/two.txt"), "two").unwrap();
    let (alice, bob) = (engine(&root, "alice").await, engine(&root, "bob").await);
    let (a, b) = (alice.user_hash, bob.user_hash);
    wait_for("hashing", || bob.library().len() == 2).await;
    befriend(&alice, &bob);

    assert_eq!(bob.cfg().show_shares, Audience::Nobody);
    assert!(browse(&alice, b).await.1.is_empty());
    bob.cfg().show_shares = Audience::Friends;
    assert!(browse(&alice, b).await.1.is_empty(), "not a friend yet");
    befriend(&bob, &alice);
    wait_for("identities", || bob.state().ident.get(&a) == Some(&true)).await;
    let (id, names) = browse(&alice, b).await;
    assert_eq!(names, ["one.avi", "two.txt"]);

    // The user is a source for what they share: no network needed.
    let film = alice.search(id).unwrap().results;
    let film = film.iter().find(|r| r.name == "one.avi").unwrap().hash;
    alice.download_result_as(id, film, false).unwrap();
    wait_for("the download", || {
        alice.downloads()[0].status == Status::Complete
    })
    .await;

    // Somebody with Alice's user hash but not her key gets nothing.
    alice.shutdown().await;
    let dir = root.join("mallory/config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(
        root.join("alice/config/userhash.dat"),
        dir.join("userhash.dat"),
    )
    .unwrap();
    let mallory = engine(&root, "mallory").await;
    assert_eq!(mallory.user_hash, a);
    let place = bob.state().friends[&a].port;
    befriend(&mallory, &bob);
    assert!(browse(&mallory, b).await.1.is_empty());
    assert_eq!(bob.state().friends[&a].port, place, "nor her place");
    // Unless everybody may look.
    bob.cfg().show_shares = Audience::Everybody;
    assert_eq!(browse(&mallory, b).await.1.len(), 2);
    let _ = std::fs::remove_dir_all(root);
}
