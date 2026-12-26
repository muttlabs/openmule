//! Keeps the upload from slowing down the rest of the connection, like eMule's Upload
//! SpeedSense: a full uplink makes every packet wait in the router, so the upload slows down
//! when a small ping takes much longer than usual and speeds up again when it doesn't.
//!
//! eMule pings a router near the user, which takes ICMP and, on many systems, special rights.
//! We time STUN requests over UDP instead: they work anywhere, containers included.

use std::collections::VecDeque;
use std::io;
use std::net::Ipv4Addr;
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::{Instant, sleep, timeout};

use crate::{Engine, stun, util};

/// Big anycast services: near everybody, and one tiny request per second is nothing to them.
const SERVERS: [&str; 2] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302"];
const TICK: Duration = Duration::from_secs(1);
/// A ping this much slower than usual means packets are waiting for the uplink.
const TOLERANCE: f64 = 75.0;
/// Pings looked at together, so a slow one now and then (Wi-Fi) changes nothing.
const RECENT: usize = 5;
/// Lost pings in a row before we stop taking them for a full uplink and try another server.
const LOST: u32 = 10;
/// The usual ping is the fastest of this many minutes.
const MINUTES: usize = 10;
/// Never slower than this, in bytes per second.
const FLOOR: f64 = 10.0 * 1024.0;

#[derive(Default)]
struct Sense {
    /// Fastest ping of each of the last minutes, in milliseconds, and pings in this one.
    fastest: VecDeque<f64>,
    pings: u32,
    recent: VecDeque<f64>,
    lost: u32,
    /// What we send, smoothed, and the most of late: a quarter of it is always allowed, as a
    /// busy download or another computer can slow the pings too.
    rate: f64,
    best: f64,
    /// The limit found, in bytes per second.
    cap: Option<f64>,
}

impl Sense {
    /// Takes one ping (`None` = lost) and the bytes per second sent since the last one;
    /// returns the new limit, where `max` is the user's (0 = none, as in the result).
    fn step(&mut self, ping: Option<f64>, sent: f64, max: u64) -> u64 {
        self.rate = if self.rate == 0.0 {
            sent
        } else {
            self.rate * 0.7 + sent * 0.3
        };
        self.best = self.rate.max(self.best * 0.999);
        if let Some(ms) = ping {
            self.lost = 0;
            if self.pings.is_multiple_of(60) {
                self.fastest.push_back(ms);
                if self.fastest.len() > MINUTES {
                    self.fastest.pop_front();
                }
            }
            self.pings += 1;
            if let Some(m) = self.fastest.back_mut() {
                *m = m.min(ms);
            }
        } else {
            self.lost += 1;
        }
        let usual = self.fastest.iter().copied().fold(f64::INFINITY, f64::min);
        if usual.is_finite() && self.lost < LOST {
            self.recent
                .push_back(ping.unwrap_or(usual + 2.0 * TOLERANCE));
        }
        if self.recent.len() >= RECENT {
            let mut sorted: Vec<f64> = self.recent.iter().copied().collect();
            sorted.sort_by(f64::total_cmp);
            if sorted[RECENT / 2] > usual + TOLERANCE {
                let now = self.cap.unwrap_or(f64::INFINITY).min(self.rate);
                self.cap = Some((now * 0.85).max(self.best / 4.0).max(FLOOR));
                // The next pings tell what this change did.
                self.recent.clear();
            } else {
                self.recent.pop_front();
                // Room to grow, if the limit is what holds the upload.
                self.cap = self.cap.map(|c| {
                    if self.rate > c * 0.8 {
                        c + (c * 0.02).max(1024.0)
                    } else {
                        c
                    }
                });
            }
        }
        match self.cap {
            Some(c) if max == 0 || c < max as f64 => c as u64,
            Some(_) => {
                self.cap = Some(max as f64);
                max
            }
            None => max,
        }
    }
}

/// Adjusts the upload limit while something is being uploaded and the setting is on.
pub(crate) async fn run(e: Engine) {
    let mut shutdown = e.shutdown.subscribe();
    let mut sense = Sense::default();
    let mut socket: Option<UdpSocket> = None;
    let mut server = 0;
    let mut on = false;
    let mut last = (Instant::now(), e.up_limit.passed());
    loop {
        tokio::select! {
            _ = sleep(TICK) => {}
            _ = shutdown.changed() => return,
        }
        let wanted = e.cfg().speed_sense && !e.state().vpn_down;
        if !wanted {
            if std::mem::take(&mut on) {
                (sense, socket) = (Sense::default(), None);
                e.apply_limits();
            }
            continue;
        }
        on = true;
        let uploading = e.state().uploads.active.iter().any(|s| !s.lan);
        if !uploading {
            // What was found is still good for the next upload; the pings are not.
            sense.recent.clear();
            last = (Instant::now(), e.up_limit.passed());
            continue;
        }
        if socket.is_none() {
            socket = open(&e, SERVERS[server])
                .await
                .inspect_err(|err| tracing::debug!("SpeedSense: {}: {err}", SERVERS[server]))
                .ok();
        }
        let ping = match &socket {
            Some(s) => ping(s).await.ok(),
            None => None,
        };
        let now = (Instant::now(), e.up_limit.passed());
        let sent = (now.1 - last.1) as f64 / (now.0 - last.0).as_secs_f64().max(0.1);
        last = now;
        let max = u64::from(e.limits().max_upload_kbps) * 1024;
        let limit = sense.step(ping, sent, max);
        tracing::trace!("SpeedSense: ping {ping:?} ms, sent {sent:.0} B/s, limit {limit} B/s");
        e.up_limit.set_rate(limit);
        if sense.lost >= LOST {
            // Not the uplink: this server or the way to it. Pings to another one differ.
            server = (server + 1) % SERVERS.len();
            (sense, socket) = (Sense::default(), None);
            e.apply_limits();
        }
    }
}

async fn open(e: &Engine, server: &str) -> io::Result<UdpSocket> {
    let bind = e.cfg().bind_ip().unwrap_or(Ipv4Addr::UNSPECIFIED);
    let connect = async {
        let to = tokio::net::lookup_host(server)
            .await?
            .find(|a| a.is_ipv4())
            .ok_or_else(|| io::Error::other("no IPv4 address"))?;
        let s = UdpSocket::bind((bind, 0)).await?;
        s.connect(to).await?;
        Ok(s)
    };
    timeout(Duration::from_secs(5), connect).await?
}

/// Milliseconds a STUN request takes to be answered.
async fn ping(s: &UdpSocket) -> io::Result<f64> {
    let id: [u8; 12] = util::random_bytes();
    let start = Instant::now();
    s.send(&stun::request(&id)).await?;
    let answer = async {
        let mut buf = [0; 512];
        loop {
            // A late answer to an earlier request has another ID.
            let n = s.recv(&mut buf).await?;
            if stun::parse(&buf[..n], &id).is_some() {
                return io::Result::Ok(());
            }
        }
    };
    timeout(TICK, answer).await??;
    Ok(start.elapsed().as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line that carries `line` bytes per second: more than that and packets queue.
    fn upload(s: &mut Sense, line: f64, want: f64, max: u64, steps: usize) -> (f64, usize) {
        let (mut total, mut slow, mut limit) = (0.0, 0, max);
        for i in 0..steps {
            let offered = if limit == 0 {
                want
            } else {
                want.min(limit as f64)
            };
            let full = offered >= line;
            slow += usize::from(full);
            let sent = offered.min(line);
            total += sent;
            let jitter = if i % 9 == 0 { 120.0 } else { (i % 4) as f64 };
            limit = s.step(
                Some(20.0 + jitter + if full { 300.0 } else { 0.0 }),
                sent,
                max,
            );
        }
        (total / steps as f64, slow)
    }

    #[test]
    fn keeps_just_below_what_the_line_carries() {
        let mut s = Sense::default();
        // The ping is known before the line fills up.
        upload(&mut s, 1e6, 1e5, 0, 10);
        assert_eq!(s.cap, None, "nothing to limit yet");
        let (rate, slow) = upload(&mut s, 1e6, 5e6, 0, 600);
        assert!(rate > 0.75e6, "uses most of the line: {rate}");
        assert!(slow < 250, "seldom fills it: {slow} of 600 s");
        // The user's own limit still rules.
        let (rate, slow) = upload(&mut s, 1e6, 5e6, 200_000, 100);
        assert!(rate <= 210_000.0 && slow == 0, "{rate} {slow}");
    }

    #[test]
    fn a_slow_ping_that_is_not_ours_leaves_a_quarter() {
        let mut s = Sense::default();
        upload(&mut s, 1e6, 4e5, 0, 30);
        let mut limit = 0;
        for _ in 0..60 {
            let sent = if limit == 0 {
                4e5
            } else {
                (limit as f64).min(4e5)
            };
            limit = s.step(Some(400.0), sent, 0);
        }
        assert!((90_000..110_000).contains(&limit), "{limit}");
    }

    #[test]
    fn lost_pings_count_only_for_a_while() {
        let mut s = Sense::default();
        for _ in 0..5 {
            assert_eq!(s.step(None, 1e5, 0), 0, "no server: no limit");
        }
        s.step(Some(20.0), 1e5, 0);
        for _ in 0..5 {
            s.step(None, 1e5, 0);
        }
        assert!(s.cap.is_some());
    }

    /// Run by hand to see that the servers still answer: `cargo test -- --ignored sense`.
    #[tokio::test]
    #[ignore = "needs the Internet"]
    async fn the_public_servers_answer_pings() {
        for server in SERVERS {
            let s = UdpSocket::bind("0.0.0.0:0").await.unwrap();
            s.connect(server).await.unwrap();
            println!("{server}: {:.1} ms", ping(&s).await.unwrap());
        }
    }
}
