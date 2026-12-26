//! Token-bucket bandwidth limiter shared by all sessions of one direction.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub struct Limiter {
    /// Bytes per second, 0 = unlimited.
    rate: AtomicU64,
    bucket: Mutex<(f64, Instant)>,
    /// Bytes let through since the start.
    passed: AtomicU64,
}

impl Limiter {
    pub fn new(rate: u64) -> Self {
        Self {
            rate: AtomicU64::new(rate),
            bucket: Mutex::new((0.0, Instant::now())),
            passed: AtomicU64::new(0),
        }
    }

    pub fn set_rate(&self, rate: u64) {
        self.rate.store(rate, Ordering::Relaxed);
    }

    pub fn passed(&self) -> u64 {
        self.passed.load(Ordering::Relaxed)
    }

    /// Waits until `n` bytes may pass.
    pub async fn acquire(&self, n: usize) {
        self.wait(n).await;
        self.passed.fetch_add(n as u64, Ordering::Relaxed);
    }

    async fn wait(&self, n: usize) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn unlimited_never_waits() {
        let l = Limiter::new(0);
        let t = tokio::time::Instant::now();
        l.acquire(10_000_000).await;
        assert_eq!(t.elapsed(), Duration::ZERO);
    }

    #[tokio::test]
    async fn limited_paces_to_rate() {
        // 10 kB/s, empty bucket: 2 kB needs about 200 ms.
        let l = Limiter::new(10_000);
        let t = Instant::now();
        l.acquire(2_000).await;
        let e = t.elapsed();
        assert!(e >= Duration::from_millis(150), "{e:?}");
        assert!(e < Duration::from_secs(2), "{e:?}");
        // Lifting the limit takes effect immediately.
        l.set_rate(0);
        let t = Instant::now();
        l.acquire(1 << 30).await;
        assert!(t.elapsed() < Duration::from_millis(50));
    }
}
