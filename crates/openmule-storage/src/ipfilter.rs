//! IP filter lists (`ipfilter.dat` and PeerGuardian `.p2p` text formats).
//!
//! ```text
//! 001.002.003.000 - 001.002.003.255 , 000 , Some description     (eMule .dat)
//! Some description:1.2.3.0-1.2.3.255                             (PeerGuardian)
//! ```
//! A range blocks when its level is below the filter level (default 127).
//! P2P-format ranges have no level and always block.

use std::net::Ipv4Addr;

pub const DEFAULT_LEVEL: u32 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpRange {
    pub start: Ipv4Addr,
    pub end: Ipv4Addr,
    pub level: u32,
    pub description: String,
}

/// Parses an IPv4 address that may carry zero-padded octets ("001.002.003.004").
fn ip(s: &str) -> Option<Ipv4Addr> {
    let mut o = [0u8; 4];
    let mut it = s.trim().split('.');
    for b in &mut o {
        *b = it.next()?.parse().ok()?;
    }
    it.next().is_none().then_some(Ipv4Addr::from(o))
}

fn parse_line(line: &str) -> Option<IpRange> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
        return None;
    }
    let (range, level, description) = match line.split(',').collect::<Vec<_>>()[..] {
        [r, l, ref d @ ..] => (r, l.trim().parse().ok()?, d.join(",").trim().to_owned()),
        _ => {
            // PeerGuardian: the description may itself contain ':'.
            let (d, r) = line.rsplit_once(':')?;
            (r, 0, d.trim().to_owned())
        }
    };
    let (a, b) = range.split_once('-')?;
    let (start, end) = (ip(a)?, ip(b)?);
    (start <= end).then_some(IpRange {
        start,
        end,
        level,
        description,
    })
}

/// Sorted, non-overlap-aware list of blocking ranges with binary search lookup.
#[derive(Debug, Default, Clone)]
pub struct IpFilter {
    ranges: Vec<IpRange>,
}

impl IpFilter {
    /// Parses a list, keeping only ranges that block at `level`. Bad lines are skipped
    /// (eMule does the same); the number of skipped lines is returned.
    pub fn parse(text: &str, level: u32) -> (Self, usize) {
        let mut bad = 0;
        let mut ranges: Vec<IpRange> = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .filter_map(|l| {
                let r = parse_line(l);
                bad += usize::from(r.is_none());
                r
            })
            .filter(|r| r.level < level)
            .collect();
        ranges.sort_by_key(|r| r.start);
        (Self { ranges }, bad)
    }

    pub fn len(&self) -> usize {
        self.ranges.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// Returns the matching range, if the address is blocked.
    pub fn lookup(&self, addr: Ipv4Addr) -> Option<&IpRange> {
        // Ranges may overlap, so scan back from the last start <= addr.
        // shortcut: linear back-scan is O(n) on pathological overlaps; switch to
        // a merged interval list if real-world lists make this slow.
        let i = self.ranges.partition_point(|r| r.start <= addr);
        self.ranges[..i].iter().rev().find(|r| r.end >= addr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_formats() {
        let text = "\
# comment
001.002.003.000 - 001.002.003.255 , 000 , Bad, Inc.
010.000.000.000 - 010.255.255.255 , 200 , allowed (level too high)
Evil corp:5.6.7.0-5.6.7.9
garbage line
";
        let (f, bad) = IpFilter::parse(text, DEFAULT_LEVEL);
        assert_eq!((f.len(), bad), (2, 1));
        assert_eq!(
            f.lookup(Ipv4Addr::new(1, 2, 3, 77)).unwrap().description,
            "Bad, Inc."
        );
        assert!(f.lookup(Ipv4Addr::new(10, 0, 0, 1)).is_none());
        assert!(f.lookup(Ipv4Addr::new(5, 6, 7, 9)).is_some());
        assert!(f.lookup(Ipv4Addr::new(5, 6, 7, 10)).is_none());
    }
}
