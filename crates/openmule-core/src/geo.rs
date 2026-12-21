//! Peers' countries, from DB-IP's free "IP to Country Lite" list (CC BY 4.0,
//! <https://db-ip.com>), kept in the data directory and refreshed monthly.

use std::io::Read;
use std::net::IpAddr;
use std::time::Duration;

use crate::Engine;

const FILE: &str = "dbip-country-lite.csv.gz";
/// DB-IP publishes a new list each month.
const MAX_AGE: Duration = Duration::from_secs(31 * 24 * 3600);

/// Range starts with their country code, sorted; each range runs to the next start
/// (the list covers the whole address space, unassigned ranges as "ZZ").
#[derive(Default)]
pub struct Countries {
    v4: Vec<(u32, [u8; 2])>,
    v6: Vec<(u128, [u8; 2])>,
}

impl Countries {
    /// Parses `start,end,CC` lines; bad lines are skipped.
    pub fn parse(csv: &str) -> Self {
        let mut c = Self::default();
        for line in csv.lines() {
            let mut f = line.split(',');
            let (Some(start), Some(_), Some(cc)) = (f.next(), f.next(), f.next()) else {
                continue;
            };
            let Ok(cc) = <[u8; 2]>::try_from(cc.trim().as_bytes()) else {
                continue;
            };
            match start.parse::<IpAddr>() {
                Ok(IpAddr::V4(ip)) => c.v4.push((ip.into(), cc)),
                Ok(IpAddr::V6(ip)) => c.v6.push((ip.into(), cc)),
                Err(_) => {}
            }
        }
        c.v4.sort_unstable_by_key(|r| r.0);
        c.v6.sort_unstable_by_key(|r| r.0);
        c
    }

    pub fn is_empty(&self) -> bool {
        self.v4.is_empty() && self.v6.is_empty()
    }

    /// The two-letter country code of `ip`, if known.
    pub fn lookup(&self, ip: IpAddr) -> Option<String> {
        let cc = match ip {
            IpAddr::V4(ip) => find(&self.v4, ip.into()),
            IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
                Some(v4) => find(&self.v4, v4.into()),
                None => find(&self.v6, ip.into()),
            },
        }?;
        (cc != *b"ZZ").then(|| String::from_utf8_lossy(&cc).into_owned())
    }
}

fn find<T: Ord + Copy>(v: &[(T, [u8; 2])], ip: T) -> Option<[u8; 2]> {
    let i = v.partition_point(|r| r.0 <= ip);
    i.checked_sub(1).map(|i| v[i].1)
}

fn gunzip(data: &[u8]) -> Option<String> {
    let mut s = String::new();
    flate2::read::GzDecoder::new(data)
        .read_to_string(&mut s)
        .ok()?;
    Some(s)
}

/// Loads the list, downloading it when missing or a month old; then checks daily.
pub async fn run(e: Engine) {
    let mut shutdown = e.shutdown.subscribe();
    let path = e.cfg().data_dir.join(FILE);
    loop {
        let old = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age > MAX_AGE);
        if old {
            let month = month_now();
            let url = format!("https://download.db-ip.com/free/dbip-country-lite-{month}.csv.gz");
            match e.fetch(&url).await {
                Ok(data) if gunzip(&data).is_some() => {
                    let _ = crate::util::write_atomic(&path, &data);
                    e.state().countries = None;
                }
                Ok(_) => tracing::info!("countries: {url} is not a gzip list"),
                Err(err) => tracing::info!("countries: could not download the list: {err}"),
            }
        }
        let loaded = e.state().countries.is_some();
        if !loaded && let Ok(data) = std::fs::read(&path) {
            let parsed =
                tokio::task::spawn_blocking(move || gunzip(&data).map(|t| Countries::parse(&t)))
                    .await
                    .ok()
                    .flatten()
                    .filter(|c| !c.is_empty());
            if let Some(c) = parsed {
                e.state().countries = Some(std::sync::Arc::new(c));
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(24 * 3600)) => {}
            _ = shutdown.changed() => return,
        }
    }
}

/// "YYYY-MM" of today (UTC), from the civil-from-days algorithm.
fn month_now() -> String {
    let days = i64::from(crate::util::unix_now()) / 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_both_families() {
        let c = Countries::parse(
            "0.0.0.0,0.255.255.255,ZZ\n1.0.0.0,1.0.0.255,AU\n1.0.1.0,1.0.3.255,CN\n\
             ::,1fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff,ZZ\n2001::,2001:0:ffff::,US\nbad\n",
        );
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert_eq!(c.lookup(ip("1.0.0.7")).as_deref(), Some("AU"));
        assert_eq!(c.lookup(ip("1.0.2.1")).as_deref(), Some("CN"));
        assert_eq!(c.lookup(ip("0.1.2.3")), None);
        assert_eq!(c.lookup(ip("2001::5")).as_deref(), Some("US"));
        assert_eq!(c.lookup(ip("::ffff:1.0.0.1")).as_deref(), Some("AU"));
        assert_eq!(month_now().len(), 7);
    }
}
