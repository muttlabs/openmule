//! IP filter lists (`ipfilter.dat` and PeerGuardian `.p2p` text formats).
//!
//! ```text
//! 001.002.003.000 - 001.002.003.255 , 000 , Some description     (eMule .dat)
//! Some description:1.2.3.0-1.2.3.255                             (PeerGuardian)
//! 2001:db8::/32,000,Some description                             (IPv6, as aMule)
//! 2001:db8::/32                                                  (IPv6, as emule-qt)
//! 2001:db8:: - 2001:db8::ffff , 000 , Some description           (IPv6, as emule-qt)
//! ```
//! A range blocks when its level is below the filter level (default 127).
//! P2P-format ranges have no level and always block; a bare IPv6 CIDR has level 100.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const DEFAULT_LEVEL: u32 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpRange {
    pub start: IpAddr,
    pub end: IpAddr,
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

/// A native IPv6 address: no IPv4-mapped form, no scope.
fn ip6(s: &str) -> Option<Ipv6Addr> {
    s.trim()
        .parse::<Ipv6Addr>()
        .ok()
        .filter(|a| a.to_ipv4_mapped().is_none())
}

/// Either family; IPv4 may be zero-padded.
fn any_ip(s: &str) -> Option<IpAddr> {
    ip(s).map(IpAddr::V4).or_else(|| ip6(s).map(IpAddr::V6))
}

/// `addr/prefix` as its first and last address.
fn cidr6(s: &str) -> Option<(IpAddr, IpAddr)> {
    let (a, n) = s.split_once('/')?;
    let n: u32 = n.trim().parse().ok().filter(|n| *n <= 128)?;
    let mask = u128::MAX.checked_shl(128 - n).unwrap_or(0);
    let a = u128::from(ip6(a)?) & mask;
    Some((Ipv6Addr::from(a).into(), Ipv6Addr::from(a | !mask).into()))
}

fn parse_line(line: &str) -> Option<IpRange> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
        return None;
    }
    if !line.contains(',')
        && let Some((start, end)) = cidr6(line)
    {
        return Some(IpRange {
            start,
            end,
            level: 100,
            description: String::new(),
        });
    }
    let (range, level, description) = match line.split(',').collect::<Vec<_>>()[..] {
        [r, l, ref d @ ..] => (r, l.trim().parse().ok()?, d.join(",").trim().to_owned()),
        _ => {
            // PeerGuardian: the description may itself contain ':'.
            let (d, r) = line.rsplit_once(':')?;
            (r, 0, d.trim().to_owned())
        }
    };
    let (start, end) = match range.split_once('-') {
        Some((a, b)) => (any_ip(a)?, any_ip(b)?),
        None => cidr6(range)?,
    };
    (start <= end && start.is_ipv4() == end.is_ipv4()).then_some(IpRange {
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
    /// The highest `end` among `ranges[..=i]`, so a lookup knows when to stop scanning.
    max_end: Vec<IpAddr>,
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
        let max_end = ranges
            .iter()
            .scan(None::<IpAddr>, |m, r| {
                let e = m.map_or(r.end, |m| m.max(r.end));
                *m = Some(e);
                Some(e)
            })
            .collect();
        (Self { ranges, max_end }, bad)
    }

    pub fn len(&self) -> usize {
        self.ranges.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// Returns the matching range, if the address is blocked.
    pub fn lookup(&self, addr: impl Into<IpAddr>) -> Option<&IpRange> {
        let addr = addr.into();
        // Ranges may overlap, so scan back from the last start <= addr, while an earlier
        // range could still reach it. IPv4 sorts before IPv6, so families never mix.
        let i = self.ranges.partition_point(|r| r.start <= addr);
        (0..i)
            .rev()
            .take_while(|&j| self.max_end[j] >= addr)
            .map(|j| &self.ranges[j])
            .find(|r| r.end >= addr)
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

    #[test]
    fn parses_ipv6() {
        let text = "\
2001:db8::/32,000,Doc
2a00:1::/48
2a00:2:: - 2a00:2::ff , 010 , Range
2a00:3::/32,200,allowed
::ffff:1.2.3.4/128,000,mapped
2a00:4::/129,000,bad prefix
";
        let (f, bad) = IpFilter::parse(text, DEFAULT_LEVEL);
        assert_eq!((f.len(), bad), (3, 2));
        let v6 = |s: &str| s.parse::<Ipv6Addr>().unwrap();
        assert_eq!(f.lookup(v6("2001:db8:ffff::1")).unwrap().description, "Doc");
        assert!(f.lookup(v6("2001:db9::")).is_none());
        assert!(f.lookup(v6("2a00:1:0:ffff::1")).is_some());
        assert!(f.lookup(v6("2a00:1:1::")).is_none());
        assert!(f.lookup(v6("2a00:2::ff")).is_some());
        assert!(f.lookup(v6("2a00:2::100")).is_none());
        assert!(f.lookup(v6("2a00:3::1")).is_none());
        assert!(f.lookup(Ipv4Addr::new(1, 2, 3, 4)).is_none());
    }
}
