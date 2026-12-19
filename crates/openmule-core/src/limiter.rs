//! Token-bucket bandwidth limiter shared by all sessions of one direction.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub struct Limiter {
    /// Bytes per second, 0 = unlimited.
    rate: AtomicU64,
    bucket: Mutex<(f64, Instant)>,
}

impl Limiter {
    pub fn new(rate: u64) -> Self {
        Self {
            rate: AtomicU64::new(rate),
            bucket: Mutex::new((0.0, Instant::now())),
        }
    }

    pub fn set_rate(&self, rate: u64) {
        self.rate.store(rate, Ordering::Relaxed);
    }

    /// Waits until `n` bytes may pass.
    pub async fn acquire(&self, n: usize) {
        loop {
            let rate = self.rate.load(Ordering::Relaxed) as f64;
            if rate == 0.0 {
                return;
            }
            let wait = {
                let mut b = self.bucket.lock().expect("limiter lock");
                let now = Instant::now();
                // Allow bursts of up to a quarter second.
                b.0 =
                    (b.0 + now.duration_since(b.1).as_secs_f64() * rate).min(rate / 4.0 + n as f64);
                b.1 = now;
                if b.0 >= n as f64 {
                    b.0 -= n as f64;
                    return;
                }
                (n as f64 - b.0) / rate
            };
            tokio::time::sleep(Duration::from_secs_f64(wait)).await;
        }
    }
}
