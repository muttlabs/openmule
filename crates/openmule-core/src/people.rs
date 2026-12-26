//! Friends, chat and looking at each other's shared files, as eMule and aMule do them:
//! straight between two clients, with no server or account.
//!
//! Users are known by their user hash. What we want to tell somebody goes over the
//! connection we have with them, or waits in the outbox while we open one.

use std::collections::{HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use openmule_proto::msg::{self, FileEntry, Offer};
use openmule_proto::opcodes::{client as op, proto};
use openmule_proto::packet::Packet;
use openmule_proto::{MAX_FILE_SIZE, Md4Hash, OLD_MAX_FILE_SIZE};
use openmule_storage::friends_met::{self, Friend};
use serde::{Deserialize, Serialize};

use crate::util::{ser_hash, unix_now};
use crate::{Engine, Event, SearchResult, State, peer, util};

pub(crate) const FRIENDS: &str = "emfriends.met";
/// Longest message eMule takes, in bytes.
pub const MAX_MESSAGE: usize = 450;
const MAX_LINES: usize = 200;
const MAX_CHATS: usize = 100;
/// Files kept of one user's list.
const MAX_FILES: usize = 20_000;
/// How long a chat keeps a connection open that nothing else needs.
const CHATTING: Duration = Duration::from_secs(120);

/// Who may see the list of our shared files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    #[default]
    Nobody,
    Friends,
    Everybody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    Me,
    Them,
    /// About the conversation, not part of it.
    Note,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub time: u32,
    pub from: From,
    pub text: String,
    /// A captcha to solve (BMP, base64).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// A conversation; kept until openmule closes.
pub struct Chat {
    nick: String,
    addr: Option<SocketAddr>,
    lines: VecDeque<Line>,
    unread: usize,
    /// We wrote to them, so they are no stranger with something to sell.
    wrote: bool,
    last: Instant,
}

#[derive(Debug, Clone, Serialize)]
pub struct FriendView {
    #[serde(serialize_with = "ser_hash")]
    pub user: Md4Hash,
    pub nick: String,
    /// "" if unknown.
    pub address: String,
    pub connected: bool,
    pub last_seen: u32,
    pub slot: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatView {
    #[serde(serialize_with = "ser_hash")]
    pub user: Md4Hash,
    pub nick: String,
    pub connected: bool,
    pub unread: usize,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PeopleView {
    pub friends: Vec<FriendView>,
    pub chats: Vec<ChatView>,
}

impl State {
    /// Whether this user is who their hash says, as far as we can tell: once we know a
    /// user's key, only its owner passes.
    fn proven(&self, user: &Md4Hash) -> bool {
        match self.ident.get(user) {
            Some(ok) => *ok,
            None => (self.credits.get(user)).is_none_or(|c| c.public_key.is_empty()),
        }
    }

    fn proven_friend(&self, user: &Md4Hash) -> Option<&Friend> {
        self.friends.get(user).filter(|_| self.proven(user))
    }

    pub(crate) fn has_friend_slot(&self, user: &Md4Hash) -> bool {
        self.proven_friend(user).is_some_and(|f| f.slot)
    }

    /// A conversation goes on: its connection stays open.
    pub(crate) fn chatting(&self, user: &Md4Hash) -> bool {
        (self.chats.get(user)).is_some_and(|c| c.last.elapsed() < CHATTING)
    }

    pub(crate) fn unread(&self) -> usize {
        self.chats.values().map(|c| c.unread).sum()
    }

    fn connected_to(&self, user: &Md4Hash) -> bool {
        self.sessions.values().any(|s| s.user_hash == Some(*user))
    }

    /// The name and address of a user we know from anywhere.
    fn find_user(&self, user: &Md4Hash) -> Option<(String, Option<SocketAddr>)> {
        if let Some(s) = (self.sessions.values()).find(|s| s.user_hash == Some(*user)) {
            return Some((s.nick.clone(), Some(s.addr)));
        }
        let q = &self.uploads;
        if let Some(s) = q.active.iter().find(|s| s.user_hash == *user) {
            return Some((s.nick.clone(), Some(s.addr)));
        }
        if let Some(w) = q.waiting.iter().find(|w| w.user_hash == *user) {
            return Some((w.nick.clone(), Some(w.addr)));
        }
        let friend = self.friends.get(user).map(|f| {
            let known = f.port != 0 && !f.ip.is_unspecified();
            (
                f.name.clone(),
                known.then(|| SocketAddr::from((f.ip, f.port))),
            )
        });
        let chat = self.chats.get(user).map(|c| (c.nick.clone(), c.addr));
        if let Some(found) = (friend.clone().into_iter().chain(chat.clone()))
            .find(|(_, a)| a.is_some())
            .or(friend)
            .or(chat)
        {
            return Some(found);
        }
        let source = (self.downloads.values())
            .flat_map(|d| d.sources.values())
            .find(|s| s.user_hash == Some(*user))?;
        let ip: Option<IpAddr> = match source.ipv6 {
            Some(ip) => Some(ip.into()),
            None if msg::is_low_id(source.client_id) => None,
            None => Some(msg::id_to_ip(source.client_id).into()),
        };
        Some((String::new(), ip.map(|ip| SocketAddr::new(ip, source.port))))
    }

    pub(crate) fn address_of(&self, user: &Md4Hash) -> Option<SocketAddr> {
        self.find_user(user)?.1
    }

    /// A user as a source for the files they share.
    pub(crate) fn source_of(&self, user: &Md4Hash) -> Option<msg::SourceAddr> {
        let addr = self.address_of(user)?;
        let mut s = msg::SourceAddr::new(crate::ipv6::peer_id(&addr), addr.port());
        if let IpAddr::V6(ip) = addr.ip() {
            s.ipv6 = Some(ip);
        }
        s.user_hash = Some(*user);
        s.crypt = 1;
        Some(s)
    }

    /// The conversation with a user, new if there was none.
    fn chat(&mut self, user: Md4Hash, nick: &str, addr: Option<SocketAddr>) -> &mut Chat {
        if self.chats.len() >= MAX_CHATS && !self.chats.contains_key(&user) {
            // Strangers nobody answered go first.
            let old = (self.chats.iter())
                .min_by_key(|(_, c)| (c.wrote, c.last))
                .map(|(u, _)| *u);
            old.and_then(|u| self.chats.remove(&u));
        }
        let c = self.chats.entry(user).or_insert_with(|| Chat {
            nick: String::new(),
            addr: None,
            lines: VecDeque::new(),
            unread: 0,
            wrote: false,
            last: Instant::now(),
        });
        if !nick.is_empty() {
            c.nick = nick.to_owned();
        }
        c.addr = addr.or(c.addr);
        c
    }
}

impl Chat {
    fn add(&mut self, from: From, text: &str, image: Option<String>) {
        if self.lines.len() >= MAX_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(Line {
            time: unix_now(),
            from,
            text: text.to_owned(),
            image,
        });
        self.last = Instant::now();
    }
}

/// The name a shared folder has for others: its own, never the path to it.
fn folder(f: &crate::SharedFile) -> String {
    (f.path.parent())
        .and_then(|p| p.file_name())
        .map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned())
}

impl Engine {
    pub fn people(&self) -> PeopleView {
        let st = self.state();
        let mut friends: Vec<_> = (st.friends.values())
            .map(|f| FriendView {
                user: f.user_hash,
                nick: f.name.clone(),
                address: match f.port {
                    0 => String::new(),
                    p => format!("{}:{p}", f.ip),
                },
                connected: st.connected_to(&f.user_hash),
                last_seen: f.last_seen,
                slot: f.slot,
            })
            .collect();
        friends.sort_by_cached_key(|f| (f.nick.to_lowercase(), f.user.0));
        let mut chats: Vec<_> = st.chats.iter().collect();
        chats.sort_by_key(|(_, c)| std::cmp::Reverse(c.last));
        let chats = (chats.into_iter())
            .map(|(user, c)| ChatView {
                user: *user,
                nick: c.nick.clone(),
                connected: st.connected_to(user),
                unread: c.unread,
                lines: c.lines.iter().cloned().collect(),
            })
            .collect();
        PeopleView { friends, chats }
    }

    // ------------------------------------------------------------ friends

    /// Adds a friend or changes one. `address` (`ip:port`) is only needed for somebody we
    /// have not met; the rest stays as it was when not given.
    pub fn set_friend(
        &self,
        user: Md4Hash,
        nick: Option<&str>,
        address: Option<&str>,
        slot: Option<bool>,
    ) -> Result<(), String> {
        if user == self.user_hash {
            return Err("that is your own user hash".into());
        }
        let address = match address.map(str::trim).filter(|a| !a.is_empty()) {
            Some(a) => {
                Some((a.parse::<std::net::SocketAddrV4>()).map_err(|_| "address must be ip:port")?)
            }
            None => None,
        };
        {
            let mut st = self.state();
            let known = st.find_user(&user);
            let here = st.connected_to(&user);
            let f = st.friends.entry(user).or_insert_with(|| {
                let (name, addr) = known.unwrap_or_default();
                let (ip, port) = match addr {
                    Some(SocketAddr::V4(a)) => (*a.ip(), a.port()),
                    // shortcut: the file has no room for IPv6; those friends are reached
                    // while connected, until eMule or aMule give it a tag.
                    _ => (Ipv4Addr::UNSPECIFIED, 0),
                };
                Friend {
                    user_hash: user,
                    ip,
                    port,
                    last_seen: if here { unix_now() } else { 0 },
                    last_chatted: 0,
                    name,
                    slot: false,
                }
            });
            if let Some(n) = nick.map(str::trim).filter(|n| !n.is_empty()) {
                f.name = n.chars().take(100).collect();
            }
            if let Some(a) = address {
                (f.ip, f.port) = (*a.ip(), a.port());
            }
            f.slot = slot.unwrap_or(f.slot);
        }
        self.save_friends();
        self.emit(Event::People);
        Ok(())
    }

    pub fn remove_friend(&self, user: &Md4Hash) -> bool {
        let gone = self.state().friends.remove(user).is_some();
        if gone {
            self.save_friends();
            self.emit(Event::People);
        }
        gone
    }

    pub(crate) fn save_friends(&self) {
        let list: Vec<Friend> = self.state().friends.values().cloned().collect();
        let path = self.cfg().data_dir.join(FRIENDS);
        let saved = friends_met::serialize(&list)
            .map_err(std::io::Error::other)
            .and_then(|d| util::write_atomic(&path, &d));
        if let Err(e) = saved {
            tracing::warn!("saving {FRIENDS}: {e}");
        }
    }

    /// A friend is here: remember where and under which name. Written with the next save.
    pub(crate) fn friend_seen(&self, user: &Md4Hash, nick: &str, addr: SocketAddr) {
        let mut st = self.state();
        // Somebody else with their hash must not take their place.
        if st.proven_friend(user).is_none() {
            return;
        }
        if let Some(f) = st.friends.get_mut(user) {
            f.last_seen = unix_now();
            if !nick.is_empty() {
                f.name = nick.to_owned();
            }
            if let SocketAddr::V4(a) = addr {
                (f.ip, f.port) = (*a.ip(), a.port());
            }
        }
    }

    // ------------------------------------------------------------ reaching people

    /// Hands `cmd` to the session with a user, opening one if needed.
    fn deliver(&self, user: Md4Hash, cmd: peer::Cmd) -> Result<(), String> {
        let addr = {
            let mut st = self.state();
            let cmd = match (st.sessions.values()).find(|s| s.user_hash == Some(user)) {
                Some(s) => match s.tx.send(cmd) {
                    Ok(()) => return Ok(()),
                    Err(back) => back.0,
                },
                None => cmd,
            };
            let addr = (st.find_user(&user).and_then(|(_, a)| a))
                .filter(|a| a.port() != 0 && !st.blocked_addr(a))
                .ok_or("this user can't be reached now: wait until they connect to you")?;
            let waiting = st.outbox.entry(user).or_default();
            waiting.push(cmd);
            if waiting.len() > 1 {
                return Ok(()); // Already on our way.
            }
            addr
        };
        let e = self.clone();
        tokio::spawn(async move {
            let (obfuscated, plain) = {
                let c = e.cfg();
                (c.obfuscation, !c.require_obfuscation)
            };
            // Nearly all clients take obfuscated connections; one that doesn't hangs up.
            for (crypt, ok) in [(Some(user), obfuscated), (None, plain)] {
                if ok {
                    peer::connect(e.clone(), addr, None, crypt).await;
                }
                if !e.state().outbox.contains_key(&user) {
                    return;
                }
            }
            let left = e.state().outbox.remove(&user).unwrap_or_default();
            e.undelivered(user, left);
        });
        Ok(())
    }

    /// Tells the user what did not reach somebody.
    pub(crate) fn undelivered(&self, user: Md4Hash, cmds: impl IntoIterator<Item = peer::Cmd>) {
        let mut messages = false;
        for c in cmds {
            match c {
                peer::Cmd::Message(_) => messages = true,
                peer::Cmd::Browse(id) => {
                    let known = self.state().find_user(&user).unwrap_or_default().0;
                    let nick = Some(known).filter(|n| !n.is_empty());
                    let nick = nick.unwrap_or_else(|| user.to_string());
                    self.log("warn", format!("{nick} can't be reached"));
                    self.add_results(id, [], true);
                }
                _ => {}
            }
        }
        if messages {
            self.chat_note(
                user,
                "Your message did not arrive: this user can't be reached now.",
            );
        }
    }

    // ------------------------------------------------------------ chat

    pub fn send_message(&self, user: Md4Hash, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("write a message first".into());
        }
        if text.len() > MAX_MESSAGE {
            return Err("the message is too long".into());
        }
        if self.state().find_user(&user).is_none() {
            return Err("unknown user".into());
        }
        self.deliver(user, peer::Cmd::Message(text.to_owned()))?;
        {
            let mut st = self.state();
            let (nick, addr) = st.find_user(&user).unwrap_or_default();
            let c = st.chat(user, &nick, addr);
            c.wrote = true;
            c.add(From::Me, text, None);
            if let Some(f) = st.friends.get_mut(&user) {
                f.last_chatted = unix_now();
            }
        }
        self.emit(Event::People);
        Ok(())
    }

    /// The conversation was read.
    pub fn read_chat(&self, user: &Md4Hash) {
        let unread = (self.state().chats.get_mut(user)).map(|c| std::mem::take(&mut c.unread));
        if unread.is_some_and(|n| n > 0) {
            self.emit(Event::People);
        }
    }

    pub fn close_chat(&self, user: &Md4Hash) -> bool {
        let gone = self.state().chats.remove(user).is_some();
        if gone {
            self.emit(Event::People);
        }
        gone
    }

    pub(crate) fn message_received(&self, user: Md4Hash, nick: &str, addr: SocketAddr, text: &str) {
        let (filter, friends_only) = {
            let c = self.cfg();
            (c.message_filter, c.friends_only_messages)
        };
        let text: String = (text.chars())
            .filter(|c| *c == '\n' || !c.is_control())
            .take(MAX_MESSAGE)
            .collect();
        {
            let mut st = self.state();
            let friend = st.friends.contains_key(&user);
            let known = friend || st.chats.get(&user).is_some_and(|c| c.wrote);
            if friends_only && !friend
                || text.trim().is_empty()
                || filter && st.guard.is_spam(user, &text, known)
            {
                tracing::debug!("dropped a message from {nick}");
                return;
            }
            let c = st.chat(user, nick, Some(addr));
            c.add(From::Them, &text, None);
            c.unread += 1;
        }
        self.emit(Event::Message {
            user,
            from: nick.to_owned(),
        });
    }

    /// A client that filters strangers wants us to prove we are no robot. Only asked for
    /// after we wrote; the answer is the next message.
    pub(crate) fn captcha_received(&self, user: Md4Hash, image: &[u8]) {
        {
            let mut st = self.state();
            let Some(c) = st.chats.get_mut(&user).filter(|c| c.wrote) else {
                return;
            };
            c.add(
                From::Note,
                "This user filters messages from strangers. Write the letters in the picture to have yours delivered.",
                Some(util::to_base64(image)),
            );
        }
        self.emit(Event::People);
    }

    pub(crate) fn captcha_result(&self, user: Md4Hash, solved: bool) {
        self.chat_note(
            user,
            if solved {
                "Right: your message was delivered."
            } else {
                "Wrong letters. Send your message again to get another picture."
            },
        );
    }

    fn chat_note(&self, user: Md4Hash, text: &str) {
        if let Some(c) = self.state().chats.get_mut(&user) {
            c.add(From::Note, text, None);
        }
        self.emit(Event::People);
    }

    // ------------------------------------------------------------ shared files

    /// Asks a user for the list of their shared files; it comes as the results of a search.
    pub fn browse(&self, user: Md4Hash) -> Result<u32, String> {
        let id = {
            let mut st = self.state();
            let (nick, _) = st.find_user(&user).ok_or("unknown user")?;
            let nick = if nick.is_empty() {
                user.to_string()
            } else {
                nick
            };
            let id = st.next_search;
            st.next_search += 1;
            st.searches.insert(
                id,
                crate::Search {
                    query: msg::SearchQuery {
                        text: nick,
                        ..Default::default()
                    },
                    network: crate::Network::All,
                    results: Vec::new(),
                    running: true,
                    pending: 1,
                    more: false,
                    started: Instant::now(),
                    new: HashSet::new(),
                    hidden: false,
                    owner: Some(user),
                },
            );
            id
        };
        if let Err(e) = self.deliver(user, peer::Cmd::Browse(id)) {
            self.state().searches.remove(&id);
            return Err(e);
        }
        self.emit(Event::SearchOpened { id });
        Ok(id)
    }

    /// Files a user says they share; `done` when no more will come.
    pub(crate) fn files_received(&self, id: u32, files: Vec<FileEntry>, done: bool) {
        let room = {
            let st = self.state();
            let n = st.searches.get(&id).map_or(0, |s| s.results.len());
            MAX_FILES.saturating_sub(n)
        };
        let files = files.iter().filter_map(SearchResult::from_entry);
        let files = files.take(room).map(|mut r| {
            // Their own copy; the network's count is not in the list.
            r.sources = r.sources.max(1);
            r
        });
        self.add_results(id, files, done);
    }

    /// Makes a user a source for a file they share.
    pub(crate) fn ask_user_for(&self, user: &Md4Hash, file: Md4Hash) {
        let source = self.state().source_of(user);
        if source.is_some_and(|s| self.add_source(&file, &s, None))
            && let Some(s) = (self.state().sessions.values()).find(|s| s.user_hash == Some(*user))
        {
            // Connected right now, maybe the only way to reach them.
            let _ = s.tx.send(peer::Cmd::Download(file));
        }
    }

    /// Whether a user who asks for our list has yet to prove being the friend they say.
    pub(crate) fn must_prove(&self, user: &Md4Hash) -> bool {
        let friends = self.cfg().show_shares == Audience::Friends;
        let st = self.state();
        friends && st.friends.contains_key(user) && !st.proven(user)
    }

    /// Our answer to a question about our shared files.
    pub(crate) fn shares_answer(
        &self,
        user: &Md4Hash,
        nick: &str,
        large_files: bool,
        q: &Packet,
    ) -> openmule_proto::Result<Packet> {
        let audience = self.cfg().show_shares;
        let port = self.public_tcp_port();
        let st = self.state();
        let allowed = match audience {
            Audience::Nobody => false,
            Audience::Friends => st.proven_friend(user).is_some(),
            Audience::Everybody => true,
        };
        if !allowed {
            return Ok(Packet::new(
                proto::EDONKEY,
                op::ASKSHAREDDENIEDANS,
                Vec::new(),
            ));
        }
        let max = if large_files {
            MAX_FILE_SIZE
        } else {
            OLD_MAX_FILE_SIZE
        };
        let files = st.shared.values().filter(|f| f.size <= max);
        if q.opcode == op::ASKSHAREDDIRS {
            let dirs: std::collections::BTreeSet<String> = files.map(folder).collect();
            let dirs: Vec<_> = dirs.into_iter().take(500).collect();
            drop(st);
            self.log("info", format!("{nick} looked at your shared files"));
            return Ok(msg::shared_dirs(&dirs));
        }
        let dir = match q.opcode {
            op::ASKSHAREDFILESDIR => Some(openmule_proto::io::Reader::new(&q.payload).str16()?),
            _ => None,
        };
        let offers: Vec<Offer<'_>> = files
            .filter(|f| dir.is_none_or(|d| folder(f).as_bytes() == d))
            .map(|f| Offer {
                hash: f.hash,
                name: &f.name,
                size: f.size,
                complete: true,
            })
            .collect();
        let (id, port) = match st.our_id() {
            id if id != 0 && !msg::is_low_id(id) => (id, port),
            _ => (0, 0),
        };
        Ok(msg::shared_files(dir, &offers, id, port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn captchas_only_after_we_write() {
        let dir = std::env::temp_dir().join(format!("om-captcha-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let e = Engine::start(crate::Config {
            data_dir: dir.clone(),
            temp_dir: dir.join("temp"),
            incoming_dir: dir.join("incoming"),
            tcp_port: 0,
            udp_port: 0,
            auto_connect: false,
            check_updates: false,
            countries: false,
            kad: false,
            upnp: false,
            ..Default::default()
        })
        .await
        .unwrap();
        let user = Md4Hash([1; 16]);
        let addr = "127.0.0.1:1".parse().unwrap();
        e.message_received(user, "eve", addr, "hi\u{7} there");
        e.captcha_received(user, b"BM");
        let seen = || e.people().chats[0].lines.clone();
        assert_eq!(seen().len(), 1);
        assert_eq!(seen()[0].text, "hi there");
        e.state().chats.get_mut(&user).unwrap().wrote = true;
        e.captcha_received(user, b"BM");
        assert_eq!(seen()[1].image.as_deref(), Some("Qk0="));
        // The friend slot goes ahead of any credit.
        e.set_friend(user, None, None, Some(true)).unwrap();
        assert_eq!(e.state().ratio(&user), 1e6);
        e.state().ident.insert(user, false);
        assert_eq!(e.state().ratio(&user), 1.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
