//! The Statistics page: totals of this run and of all of them (`stats.json`), who the
//! traffic was with, and the speed graphs.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{persist, util};

const FILE: &str = "stats.json";
/// Seconds per point and points kept: 5 minutes, 1 hour and 24 hours.
const GRAPHS: [(u64, usize); 3] = [(1, 300), (15, 240), (300, 288)];

/// Added up over one run of openmule, or over all of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counters {
    pub downloaded: u64,
    pub uploaded: u64,
    /// Downloads finished.
    pub completed: u64,
    /// How long openmule ran.
    pub seconds: u64,
    pub peak_down: u64,
    pub peak_up: u64,
    /// Bytes downloaded and uploaded by client program, and by country code.
    pub clients: BTreeMap<String, [u64; 2]>,
    pub countries: BTreeMap<String, [u64; 2]>,
}

impl Counters {
    fn add(&mut self, o: &Self) {
        self.downloaded += o.downloaded;
        self.uploaded += o.uploaded;
        self.completed += o.completed;
        self.seconds += o.seconds;
        self.peak_down = self.peak_down.max(o.peak_down);
        self.peak_up = self.peak_up.max(o.peak_up);
        for (ours, theirs) in [
            (&mut self.clients, &o.clients),
            (&mut self.countries, &o.countries),
        ] {
            for (k, [down, up]) in theirs {
                add_to(ours, k, *down, *up);
            }
        }
    }
}

fn add_to(map: &mut BTreeMap<String, [u64; 2]>, key: &str, down: u64, up: u64) {
    if let Some(v) = map.get_mut(key) {
        v[0] += down;
        v[1] += up;
    } else {
        map.insert(key.to_owned(), [down, up]);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Saved {
    /// When counting began (Unix time).
    since: u32,
    #[serde(flatten)]
    all: Counters,
}

/// Average speeds (down, up) over the last while.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Graph {
    /// Seconds each point covers.
    pub every: u64,
    pub points: VecDeque<[u64; 2]>,
    #[serde(skip)]
    keep: usize,
    #[serde(skip)]
    sum: [u64; 2],
    #[serde(skip)]
    n: u64,
}

impl Graph {
    fn push(&mut self, rates: [u64; 2]) {
        self.sum[0] += rates[0];
        self.sum[1] += rates[1];
        self.n += 1;
        if self.n < self.every {
            return;
        }
        self.points.push_back(self.sum.map(|s| s / self.n));
        if self.points.len() > self.keep {
            self.points.pop_front();
        }
        (self.sum, self.n) = ([0; 2], 0);
    }
}

pub struct Totals {
    up_window: u64,
    down_window: u64,
    pub up_rate: u64,
    pub down_rate: u64,
    /// Since openmule started.
    pub session: Counters,
    /// The runs before this one.
    past: Saved,
    graphs: [Graph; 3],
}

#[derive(Debug, Clone, Serialize)]
pub struct StatsView {
    pub since: u32,
    pub session: Counters,
    pub all: Counters,
    pub graphs: [Graph; 3],
}

impl Totals {
    pub fn load(dir: &Path) -> Self {
        let past = persist::load_met(dir, FILE, |b| {
            serde_json::from_slice::<Saved>(b).map(|s| vec![s])
        });
        Self {
            up_window: 0,
            down_window: 0,
            up_rate: 0,
            down_rate: 0,
            session: Counters::default(),
            past: past.into_iter().next().unwrap_or_else(|| Saved {
                since: util::unix_now(),
                all: Counters::default(),
            }),
            graphs: GRAPHS.map(|(every, keep)| Graph {
                every,
                keep,
                ..Graph::default()
            }),
        }
    }

    /// Traffic with one peer; `software` is its program with the version.
    pub fn count(&mut self, software: &str, country: Option<&str>, down: u64, up: u64) {
        self.down_window += down;
        self.up_window += up;
        let s = &mut self.session;
        s.downloaded += down;
        s.uploaded += up;
        let program = software.split(' ').next().unwrap_or_default();
        add_to(&mut s.clients, program, down, up);
        if let Some(c) = country {
            add_to(&mut s.countries, c, down, up);
        }
    }

    /// Called every second.
    pub fn tick(&mut self) {
        // Exponential smoothing over ~5 s.
        self.down_rate = (self.down_rate * 4 + self.down_window) / 5;
        self.up_rate = (self.up_rate * 4 + self.up_window) / 5;
        (self.down_window, self.up_window) = (0, 0);
        let s = &mut self.session;
        s.seconds += 1;
        s.peak_down = s.peak_down.max(self.down_rate);
        s.peak_up = s.peak_up.max(self.up_rate);
        for g in &mut self.graphs {
            g.push([self.down_rate, self.up_rate]);
        }
    }

    /// All runs, this one included.
    pub fn all(&self) -> Counters {
        let mut all = self.past.all.clone();
        all.add(&self.session);
        all
    }

    pub fn view(&self) -> StatsView {
        StatsView {
            since: self.past.since,
            session: self.session.clone(),
            all: self.all(),
            graphs: self.graphs.clone(),
        }
    }

    /// The contents of `stats.json`.
    fn json(&self) -> Vec<u8> {
        let saved = Saved {
            since: self.past.since,
            all: self.all(),
        };
        serde_json::to_vec(&saved).expect("plain data")
    }
}

impl crate::Engine {
    pub fn stats(&self) -> StatsView {
        self.state().totals.view()
    }

    pub(crate) fn save_stats(&self, dir: &Path) {
        let json = self.state().totals.json();
        let _ = util::write_atomic(&dir.join(FILE), &json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_add_up_across_runs() {
        let dir = std::env::temp_dir().join(format!("om-stats-{}", util::random_u32()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = Totals::load(&dir);
        a.count("eMule 0.50a", Some("ES"), 1000, 0);
        a.count("eMule 0.60d", None, 0, 500);
        a.tick();
        a.session.completed = 1;
        std::fs::write(dir.join(FILE), a.json()).unwrap();

        let mut b = Totals::load(&dir);
        b.count("aMule 2.3.3", Some("ES"), 10, 20);
        for _ in 0..15 {
            b.tick();
        }
        let v = b.view();
        assert_eq!((v.session.downloaded, v.session.completed), (10, 0));
        assert_eq!((v.all.downloaded, v.all.uploaded), (1010, 520));
        assert_eq!((v.all.completed, v.all.seconds), (1, 16));
        assert_eq!(v.all.peak_down, 200);
        assert_eq!(v.all.clients["eMule"], [1000, 500]);
        assert_eq!(v.all.countries["ES"], [1010, 20]);
        assert_eq!(v.since, a.past.since);
        assert_eq!(v.graphs.each_ref().map(|g| g.points.len()), [15, 1, 0]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
