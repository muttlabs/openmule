//! uTP streams (BEP 29, as libutp speaks it) for NAT traversal. Packets ride in NAT-T
//! frames (`B2 00`) on the client UDP socket; [`crate::natt`] demultiplexes them here.
//!
//! One task per stream owns its state and talks to the session through a duplex pipe.
//! Congestion control is LEDBAT (BEP 29's: a 100 ms queuing delay target, halved on
//! loss), with selective acks (extension 1) for what arrives past a hole.

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::sync::mpsc;
use tokio::time::sleep_until;

pub const ST_DATA: u8 = 0;
pub const ST_FIN: u8 = 1;
pub const ST_STATE: u8 = 2;
pub const ST_RESET: u8 = 3;
pub const ST_SYN: u8 = 4;
const HEADER: usize = 20;
/// Payload per packet: with the header, the frame and obfuscation it fits 1232 bytes.
const MSS: usize = 1180;
/// What we buffer for the session, and so the window we advertise.
const RECV_WINDOW: usize = 512 * 1024;
const PIPE: usize = 256 * 1024;
const KEEPALIVE: Duration = Duration::from_secs(29);
const DEAD: Duration = Duration::from_secs(90);
const MAX_RESENDS: u32 = 7;
/// LEDBAT's queuing delay target, in microseconds.
const TARGET: f64 = 100_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub ty: u8,
    pub conn_id: u16,
    pub ts: u32,
    pub ts_diff: u32,
    pub wnd: u32,
    pub seq: u16,
    pub ack: u16,
    /// Selective ack: bit `i` acks packet `ack + 2 + i` (the first 32 bits of it).
    pub sack: Option<u32>,
}

impl Header {
    /// Parses a packet: its header and where the payload starts (after extensions).
    pub fn parse(d: &[u8]) -> Option<(Self, usize)> {
        if d.len() < HEADER || d[0] & 0x0F != 1 || d[0] >> 4 > ST_SYN {
            return None;
        }
        let be16 = |i: usize| u16::from_be_bytes([d[i], d[i + 1]]);
        let be32 = |i: usize| u32::from_be_bytes(d[i..i + 4].try_into().expect("4 bytes"));
        let h = Header {
            ty: d[0] >> 4,
            conn_id: be16(2),
            ts: be32(4),
            ts_diff: be32(8),
            wnd: be32(12),
            seq: be16(16),
            ack: be16(18),
            sack: None,
        };
        let (mut h, mut ext, mut at) = (h, d[1], HEADER);
        while ext != 0 {
            let next = *d.get(at)?;
            let len = *d.get(at + 1)? as usize;
            if ext == 1 && len >= 4 {
                let b = d.get(at + 2..at + 6)?;
                h.sack = Some(u32::from_le_bytes(b.try_into().expect("4 bytes")));
            }
            ext = next;
            at += 2 + len;
        }
        (at <= d.len()).then_some((h, at))
    }

    pub fn encode(&self, payload: &[u8]) -> Vec<u8> {
        let mut v = Vec::with_capacity(HEADER + 6 + payload.len());
        v.extend_from_slice(&[self.ty << 4 | 1, u8::from(self.sack.is_some())]);
        v.extend_from_slice(&self.conn_id.to_be_bytes());
        v.extend_from_slice(&self.ts.to_be_bytes());
        v.extend_from_slice(&self.ts_diff.to_be_bytes());
        v.extend_from_slice(&self.wnd.to_be_bytes());
        v.extend_from_slice(&self.seq.to_be_bytes());
        v.extend_from_slice(&self.ack.to_be_bytes());
        if let Some(mask) = self.sack {
            v.extend_from_slice(&[0, 4]);
            v.extend_from_slice(&mask.to_le_bytes());
        }
        v.extend_from_slice(payload);
        v
    }
}

fn micros() -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as u32
}

/// The earlier of two timestamps that may wrap.
fn min_wrap(a: Option<u32>, b: u32) -> u32 {
    match a {
        Some(a) if (b.wrapping_sub(a) as i32) >= 0 => a,
        _ => b,
    }
}

/// `a` comes after `b` in sequence space.
fn after(a: u16, b: u16) -> bool {
    (a.wrapping_sub(b) as i16) > 0
}

/// Sends one uTP packet to the peer (framed and obfuscated by the caller's closure).
pub type Out = Arc<dyn Fn(Vec<u8>) + Send + Sync>;

/// A packet for a stream, with its parsed header.
pub type Inbound = (Header, Vec<u8>);

struct Sent {
    seq: u16,
    ty: u8,
    payload: Vec<u8>,
    at: Instant,
    resends: u32,
}

struct Conn {
    send: Out,
    send_id: u16,
    seq_nr: u16,
    ack_nr: u16,
    reply_micro: u32,
    peer_wnd: usize,
    cwnd: usize,
    srtt: Option<Duration>,
    rto: Duration,
    unacked: VecDeque<Sent>,
    dup_acks: u32,
    early: BTreeMap<u16, (u8, Vec<u8>)>,
    inbuf: VecDeque<u8>,
    fin_in: bool,
    fin_out: bool,
    last_sent: Instant,
    last_recv: Instant,
    /// Lowest one-way delay the peer measured in this minute and the last (LEDBAT's base).
    base: [Option<u32>; 2],
    base_at: Instant,
}

impl Conn {
    fn new(send: Out, send_id: u16, seq_nr: u16, ack_nr: u16) -> Self {
        let now = Instant::now();
        Self {
            send,
            send_id,
            seq_nr,
            ack_nr,
            reply_micro: 0,
            peer_wnd: RECV_WINDOW,
            cwnd: 16 * MSS,
            srtt: None,
            rto: Duration::from_secs(1),
            unacked: VecDeque::new(),
            dup_acks: 0,
            early: BTreeMap::new(),
            inbuf: VecDeque::new(),
            fin_in: false,
            fin_out: false,
            last_sent: now,
            last_recv: now,
            base: [None, None],
            base_at: now,
        }
    }

    fn header(&self, ty: u8, seq: u16) -> Header {
        let buffered = self.inbuf.len() + self.early.values().map(|(_, p)| p.len()).sum::<usize>();
        Header {
            ty,
            conn_id: self.send_id,
            ts: micros(),
            ts_diff: self.reply_micro,
            wnd: RECV_WINDOW.saturating_sub(buffered) as u32,
            seq,
            ack: self.ack_nr,
            sack: self.sack_mask(),
        }
    }

    /// Which packets past the first missing one we hold, as a selective ack.
    fn sack_mask(&self) -> Option<u32> {
        let first = self.ack_nr.wrapping_add(2);
        let mask = self
            .early
            .keys()
            .map(|s| s.wrapping_sub(first))
            .filter(|off| *off < 32)
            .fold(0u32, |m, off| m | 1 << off);
        (mask != 0).then_some(mask)
    }

    /// The queuing delay the peer's last measurement shows over the base delay, in µs.
    fn queuing(&mut self, delay: u32) -> f64 {
        if self.base_at.elapsed() >= Duration::from_secs(60) {
            self.base = [self.base[1], None];
            self.base_at = Instant::now();
        }
        self.base[1] = Some(min_wrap(self.base[1], delay));
        let base =
            self.base[0].map_or(self.base[1].unwrap_or(delay), |b| min_wrap(self.base[1], b));
        f64::from(delay.wrapping_sub(base).min(i32::MAX as u32))
    }

    fn emit(&mut self, ty: u8, seq: u16, payload: &[u8]) {
        let p = self.header(ty, seq).encode(payload);
        (self.send)(p);
        self.last_sent = Instant::now();
    }

    fn state(&mut self) {
        self.emit(ST_STATE, self.seq_nr, &[]);
    }

    /// Queues a DATA or FIN packet, which takes a sequence number and waits for its ack.
    fn push(&mut self, ty: u8, payload: Vec<u8>) {
        let seq = self.seq_nr;
        self.seq_nr = self.seq_nr.wrapping_add(1);
        self.emit(ty, seq, &payload);
        self.unacked.push_back(Sent {
            seq,
            ty,
            payload,
            at: Instant::now(),
            resends: 0,
        });
    }

    fn in_flight(&self) -> usize {
        self.unacked.iter().map(|s| s.payload.len()).sum()
    }

    fn can_send(&self) -> bool {
        // An empty pipe may always send one packet: it probes a closed window.
        !self.fin_out
            && (self.unacked.is_empty() || self.in_flight() + MSS <= self.cwnd.min(self.peer_wnd))
    }

    fn deadline(&self) -> tokio::time::Instant {
        let next = match self.unacked.front() {
            Some(s) => s.at + self.rto,
            None => self.last_sent + KEEPALIVE,
        };
        next.min(self.last_recv + DEAD).into()
    }

    /// Handles an inbound packet; `Err` ends the stream.
    fn on_packet(&mut self, h: Header, payload: Vec<u8>) -> io::Result<()> {
        if h.ty == ST_RESET {
            return Err(io::ErrorKind::ConnectionReset.into());
        }
        self.last_recv = Instant::now();
        self.reply_micro = micros().wrapping_sub(h.ts);
        self.peer_wnd = h.wnd as usize;
        if h.ty != ST_SYN {
            self.on_ack(h);
        }
        match h.ty {
            ST_DATA | ST_FIN => {
                if after(h.seq, self.ack_nr) {
                    let room = RECV_WINDOW > self.inbuf.len() + payload.len();
                    if h.seq.wrapping_sub(self.ack_nr) < 512 && room {
                        self.early.insert(h.seq, (h.ty, payload));
                    }
                    while let Some((ty, p)) = self.early.remove(&self.ack_nr.wrapping_add(1)) {
                        self.ack_nr = self.ack_nr.wrapping_add(1);
                        if ty == ST_FIN {
                            self.fin_in = true;
                            self.early.clear();
                            break;
                        }
                        self.inbuf.extend(p);
                    }
                }
                // Acks every packet, repeats included: the peer may have lost our ack.
                self.state();
            }
            ST_SYN => self.state(), // our answer to its SYN was lost
            _ => {}
        }
        Ok(())
    }

    fn on_ack(&mut self, h: Header) {
        let mut acked = 0;
        let mut samples = Vec::new();
        while let Some(s) = self.unacked.front() {
            if after(s.seq, h.ack) {
                break;
            }
            let s = self.unacked.pop_front().expect("front");
            acked += s.payload.len().max(1);
            if s.resends == 0 {
                samples.push(s.at.elapsed());
            }
        }
        // Selectively acked: done with, and three of them past a hole mean it was lost.
        let mut sacked = 0;
        if let Some(mask) = h.sack {
            let first = h.ack.wrapping_add(2);
            self.unacked.retain(|s| {
                let off = s.seq.wrapping_sub(first);
                if off < 32 && mask >> off & 1 == 1 {
                    acked += s.payload.len().max(1);
                    sacked += 1;
                    if s.resends == 0 {
                        samples.push(s.at.elapsed());
                    }
                    false
                } else {
                    true
                }
            });
        }
        for rtt in samples {
            let srtt = self.srtt.map_or(rtt, |v| (v * 7 + rtt) / 8);
            self.srtt = Some(srtt);
            self.rto = (srtt * 2).clamp(Duration::from_millis(500), Duration::from_secs(8));
        }
        let hole = self
            .unacked
            .front()
            .is_some_and(|s| s.seq == h.ack.wrapping_add(1) && s.resends == 0);
        if acked > 0 {
            self.dup_acks = 0;
            // LEDBAT: grow toward the delay target, shrink past it.
            let off = if h.ts_diff == 0 {
                1.0
            } else {
                ((TARGET - self.queuing(h.ts_diff)) / TARGET).clamp(-1.0, 1.0)
            };
            let cwnd = self.cwnd as f64 + off * (acked * MSS) as f64 / self.cwnd.max(MSS) as f64;
            self.cwnd = (cwnd.max((2 * MSS) as f64) as usize).min(4 * RECV_WINDOW);
        } else if h.ty == ST_STATE && !self.unacked.is_empty() {
            self.dup_acks += 1;
        }
        if hole
            && (sacked >= 3 || h.sack.is_some_and(|m| m.count_ones() >= 3) || self.dup_acks == 3)
        {
            self.cwnd = (self.cwnd / 2).max(2 * MSS);
            self.resend_first();
        }
    }

    fn resend_first(&mut self) {
        let Some(s) = self.unacked.front_mut() else {
            return;
        };
        s.resends += 1;
        s.at = Instant::now();
        let (ty, seq, payload) = (s.ty, s.seq, s.payload.clone());
        self.emit(ty, seq, &payload);
    }

    /// Timer: retransmits, keepalives, and gives up on a silent peer.
    fn on_timer(&mut self) -> io::Result<()> {
        if self.last_recv.elapsed() >= DEAD {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match self.unacked.front() {
            Some(s) if s.at.elapsed() >= self.rto => {
                if s.resends >= MAX_RESENDS {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                self.cwnd = 2 * MSS;
                self.rto = (self.rto * 2).min(Duration::from_secs(8));
                self.resend_first();
            }
            None if self.last_sent.elapsed() >= KEEPALIVE => self.state(),
            _ => {}
        }
        Ok(())
    }
}

/// Runs a connected stream until both sides are done.
async fn drive(mut c: Conn, mut rx: mpsc::Receiver<Inbound>, net: DuplexStream) {
    let (mut nr, mut nw) = tokio::io::split(net);
    let mut buf = vec![0u8; MSS];
    let mut app_done = false;
    let mut eof_sent = false;
    let res: io::Result<()> = loop {
        if c.fin_in && c.inbuf.is_empty() && !eof_sent {
            let _ = nw.shutdown().await;
            eof_sent = true;
        }
        // Both directions finished and acked.
        if eof_sent && c.fin_out && c.unacked.is_empty() {
            break Ok(());
        }
        let (front, _) = c.inbuf.as_slices();
        let front = front[..front.len().min(16 * 1024)].to_vec();
        tokio::select! {
            p = rx.recv() => match p {
                Some((h, payload)) => if let Err(e) = c.on_packet(h, payload) { break Err(e) },
                None => break Ok(()),
            },
            r = nr.read(&mut buf), if !app_done && c.can_send() => match r {
                Ok(0) | Err(_) => {
                    app_done = true;
                    c.fin_out = true;
                    c.push(ST_FIN, Vec::new());
                }
                Ok(n) => c.push(ST_DATA, buf[..n].to_vec()),
            },
            r = nw.write(&front), if !front.is_empty() && !eof_sent => match r {
                Ok(n) => { c.inbuf.drain(..n); }
                Err(_) => {
                    // The session is gone: drop what still arrives.
                    c.inbuf.clear();
                    eof_sent = true;
                }
            },
            _ = sleep_until(c.deadline()) => if let Err(e) = c.on_timer() { break Err(e) },
        }
    };
    if res.is_err() {
        c.emit(ST_RESET, c.seq_nr, &[]);
    }
}

/// Dials: sends SYN with `recv_id` until the peer answers, then hands back the stream.
/// Gives up after about 15 s.
pub async fn connect(
    send: Out,
    recv_id: u16,
    mut rx: mpsc::Receiver<Inbound>,
) -> io::Result<DuplexStream> {
    let seq = crate::util::random_u32() as u16;
    let mut c = Conn::new(send, recv_id.wrapping_add(1), seq.wrapping_add(1), 0);
    let syn = Header {
        conn_id: recv_id,
        ..c.header(ST_SYN, seq)
    };
    let mut wait = Duration::from_millis(500);
    for _ in 0..5 {
        (c.send)(syn.encode(&[]));
        let until = tokio::time::Instant::now() + wait;
        loop {
            match tokio::time::timeout_at(until, rx.recv()).await {
                Err(_) => break,
                Ok(None) => return Err(io::ErrorKind::ConnectionAborted.into()),
                Ok(Some((h, _))) if h.ty == ST_RESET => {
                    return Err(io::ErrorKind::ConnectionRefused.into());
                }
                Ok(Some((h, _))) if h.ty == ST_STATE && h.ack == seq => {
                    // The peer's next packet takes the sequence number it just named.
                    c.ack_nr = h.seq.wrapping_sub(1);
                    c.peer_wnd = h.wnd as usize;
                    c.last_recv = Instant::now();
                    let (app, net) = tokio::io::duplex(PIPE);
                    tokio::spawn(drive(c, rx, net));
                    return Ok(app);
                }
                Ok(Some(_)) => {}
            }
        }
        wait *= 2;
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "no answer to uTP SYN",
    ))
}

/// Answers a SYN: the stream is open at once (the dialler speaks first).
pub fn accept(send: Out, syn: Header, rx: mpsc::Receiver<Inbound>) -> DuplexStream {
    let mut c = Conn::new(send, syn.conn_id, crate::util::random_u32() as u16, syn.seq);
    c.state();
    let (app, net) = tokio::io::duplex(PIPE);
    tokio::spawn(drive(c, rx, net));
    app
}

/// The id a stream's packets carry toward us: a SYN names the dialler's own, and the
/// rest of the stream comes in on that plus one.
pub fn local_id(h: &Header) -> u16 {
    if h.ty == ST_SYN {
        h.conn_id.wrapping_add(1)
    } else {
        h.conn_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// A lossy wire between two endpoints: every `drop_every`th packet is lost.
    fn wire(to: Arc<Mutex<Option<mpsc::Sender<Inbound>>>>, drop_every: usize) -> Out {
        let n = Arc::new(Mutex::new(0usize));
        Arc::new(move |p: Vec<u8>| {
            let mut k = n.lock().unwrap();
            *k += 1;
            if drop_every > 0 && (*k).is_multiple_of(drop_every) {
                return;
            }
            let (h, at) = Header::parse(&p).unwrap();
            if let Some(tx) = to.lock().unwrap().as_ref() {
                let _ = tx.try_send((h, p[at..].to_vec()));
            }
        })
    }

    #[test]
    fn header_roundtrip_skips_extensions() {
        let h = Header {
            ty: ST_DATA,
            conn_id: 7,
            ts: 1,
            ts_diff: 2,
            wnd: 3,
            seq: 4,
            ack: 5,
            sack: None,
        };
        let mut p = h.encode(b"xy");
        assert_eq!(Header::parse(&p), Some((h, HEADER)));
        // A selective ack, then an unknown extension, before the payload.
        p[1] = 1;
        p.splice(HEADER..HEADER, [9, 4, 0xFF, 0, 0, 0, 0, 1, 0]);
        let (h2, at) = Header::parse(&p).unwrap();
        let sacked = Header {
            sack: Some(0xFF),
            ..h
        };
        assert_eq!((h2, &p[at..]), (sacked, &b"xy"[..]));
        assert!(Header::parse(&p[..HEADER + 3]).is_none());
        let p = sacked.encode(b"xy");
        assert_eq!(Header::parse(&p), Some((sacked, HEADER + 6)));
    }

    #[test]
    fn selective_acks_and_delay_steer_the_window() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let log = sent.clone();
        let out: Out = Arc::new(move |p| log.lock().unwrap().push(p));
        let mut c = Conn::new(out, 1, 100, 0);
        for _ in 0..6 {
            c.push(ST_DATA, vec![0; MSS]);
        }
        sent.lock().unwrap().clear();
        let ack = |ack: u16, sack: Option<u32>, ts_diff: u32| Header {
            ty: ST_STATE,
            conn_id: 2,
            ts: 0,
            ts_diff,
            wnd: RECV_WINDOW as u32,
            seq: 1,
            ack,
            sack,
        };
        // 100 is lost; 102, 103 and 104 arrive: they are done, and 100 goes again.
        let cwnd = c.cwnd;
        c.on_ack(ack(99, Some(0b1110), 1_000));
        assert_eq!(
            c.unacked.iter().map(|s| s.seq).collect::<Vec<_>>(),
            [100, 101, 105]
        );
        let resent = Header::parse(&sent.lock().unwrap()[0]).unwrap().0;
        assert_eq!(resent.seq, 100);
        assert!(c.cwnd < cwnd);
        // The receiver holds what came past the hole and says so.
        let mut r = Conn::new(Arc::new(|_| {}), 2, 1, 99);
        r.on_packet(
            Header {
                ty: ST_DATA,
                seq: 102,
                ..ack(0, None, 0)
            },
            vec![1],
        )
        .unwrap();
        assert_eq!(r.sack_mask(), Some(0b10));
        // Far past the 100 ms target, the window shrinks as acks come in.
        c.on_ack(ack(101, None, 1_000));
        let before = c.cwnd;
        c.push(ST_DATA, vec![0; MSS]);
        c.on_ack(ack(106, None, 1_000 + 400_000));
        assert!(c.cwnd < before);
    }

    #[tokio::test]
    async fn stream_survives_loss() {
        let to_a = Arc::new(Mutex::new(None));
        let to_b = Arc::new(Mutex::new(None));
        let (txa, rxa) = mpsc::channel(4096);
        *to_a.lock().unwrap() = Some(txa);
        // B learns of the SYN through a first channel, as the demultiplexer would.
        let (txs, mut rxs) = mpsc::channel::<Inbound>(16);
        *to_b.lock().unwrap() = Some(txs);
        let send_ab = wire(to_b.clone(), 41);
        let send_ba = wire(to_a.clone(), 43);
        let dial = tokio::spawn(connect(send_ab, 100, rxa));
        let (syn, _) = rxs.recv().await.unwrap();
        assert_eq!((syn.ty, local_id(&syn)), (ST_SYN, 101));
        let (txb, rxb) = mpsc::channel(4096);
        *to_b.lock().unwrap() = Some(txb);
        let mut b = accept(send_ba, syn, rxb);
        let mut a = dial.await.unwrap().unwrap();
        let data: Vec<u8> = (0..400_000u32).map(|i| (i * 31 % 251) as u8).collect();
        let sent = data.clone();
        let writer = tokio::spawn(async move {
            a.write_all(&sent).await.unwrap();
            a.shutdown().await.unwrap();
            let mut back = Vec::new();
            a.read_to_end(&mut back).await.unwrap();
            back
        });
        let mut got = Vec::new();
        b.read_to_end(&mut got).await.unwrap();
        assert!(got == data);
        b.write_all(b"done").await.unwrap();
        b.shutdown().await.unwrap();
        assert_eq!(writer.await.unwrap(), b"done");
    }
}
