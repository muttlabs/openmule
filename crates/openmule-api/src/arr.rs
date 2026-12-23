//! What Sonarr and Radarr need: a Torznab indexer (`/torznab/api`) and the aria2 remote
//! control (`/rpc/<program>`). Only the interfaces: the eD2K hash travels in a magnet link,
//! padded to the length of a BitTorrent hash.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use openmule_core::config::{Category, Scope};
use openmule_core::download::Status;
use openmule_core::util::{unix_now, write_atomic};
use openmule_core::{Engine, Network, SearchResult, trust};
use openmule_proto::Md4Hash;
use openmule_proto::link::{percent_decode, percent_encode};
use openmule_proto::msg::SearchQuery;
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use crate::{App, granted, local_page, release};

/// Fills an eD2K hash (32 digits) up to a BitTorrent one (40).
const PAD: &str = "00000000";
/// How long a search may take: the programs give up at 100 seconds.
const SEARCH_TIME: Duration = Duration::from_secs(40);
/// A search waits this long for another one to end.
const SEARCH_WAIT: Duration = Duration::from_secs(45);
/// How long results are given again: the programs ask once per title a series has, and
/// "The Wire" and "Wire" are the same search.
const FRESH: Duration = Duration::from_secs(600);
/// A download that got nothing in this long, while online, has failed: the programs then
/// look for another release.
/// shortcut: fixed; make it a setting if people ask for shorter or longer.
const STALLED: u32 = 3 * DAY;
/// How long failed and finished downloads stay in the list the programs see.
const KEEP_FAILED: u32 = DAY;
const KEEP_FINISHED: u32 = 30 * DAY;
const DAY: u32 = 24 * 3600;

fn xml(body: String) -> Response {
    ([(header::CONTENT_TYPE, "application/xml")], body).into_response()
}

/// Text for XML, without the control characters it does not allow.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\u{fffe}' | '\u{ffff}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Both interfaces start downloads or searches, so they need a token that may.
fn allowed(a: &App, from: SocketAddr, headers: &HeaderMap, token: Option<&str>) -> bool {
    // Browsers send no `Origin` with images and links from other sites, but do say this.
    let other_site = headers
        .get("sec-fetch-site")
        .is_some_and(|v| v == "cross-site");
    let loopback = from.ip().is_loopback() && local_page(headers) && !other_site;
    granted(&a.e.cfg(), token, loopback).is_some_and(|s| s >= Scope::Control)
}

// ---------------------------------------------------------------- Torznab

const CAPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<caps><server title="openmule"/><limits max="1000" default="1000"/><searching>
<search available="yes" supportedParams="q" searchEngine="raw"/>
<tv-search available="yes" supportedParams="q,season,ep" searchEngine="raw"/>
<movie-search available="yes" supportedParams="q" searchEngine="raw"/>
</searching><categories>
<category id="2000" name="Movies"><subcat id="2030" name="SD"/><subcat id="2040" name="HD"/></category>
<category id="5000" name="TV"><subcat id="5030" name="SD"/><subcat id="5040" name="HD"/></category>
</categories></caps>"#;

fn torznab_error(code: u16, text: &str) -> Response {
    xml(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><error code="{code}" description="{}"/>"#,
        esc(text)
    ))
}

pub async fn torznab(
    State(a): State<App>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let get = |k: &str| q.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
    if !allowed(&a, from, &headers, get("apikey")) {
        return torznab_error(100, "Wrong API key: use an openmule access token");
    }
    let kind = get("t").unwrap_or_default();
    match kind {
        "caps" => return xml(CAPS.into()),
        "search" | "tvsearch" | "movie" => {}
        _ => return torznab_error(202, "No such function"),
    }
    let films = kind == "movie" || get("cat").is_some_and(|c| c.starts_with('2'));
    // Everything fits in the first page.
    if get("offset").is_some_and(|o| o != "0") {
        return feed(&[], films);
    }
    let Some(text) = get("q") else {
        return feed(&recent(&a.e, films), films);
    };
    let ask = match Ask::new(text, get("season"), get("ep"), films) {
        Ok(ask) => ask,
        Err(e) => return torznab_error(201, e),
    };
    // One at a time: servers refuse clients that search too fast.
    let Ok(mut past) = tokio::time::timeout(SEARCH_WAIT, a.jobs.searching.lock()).await else {
        let wait = [(header::RETRY_AFTER, "60")];
        return (StatusCode::TOO_MANY_REQUESTS, wait).into_response();
    };
    let queries = ask.queries();
    past.retain(|p| p.at.elapsed() < FRESH);
    if !past.iter().any(|p| p.queries == queries) {
        match search(&a.e, &queries).await {
            Ok(found) => past.push(Past {
                at: Instant::now(),
                queries: queries.clone(),
                found,
            }),
            Err(e) => return torznab_error(900, &e),
        }
    }
    let same = past.iter().filter(|p| p.queries == queries);
    let items: Vec<Item> = same
        .flat_map(|p| &p.found)
        .filter_map(|r| ask.item(r))
        .collect();
    feed(&items, films)
}

/// A search made a moment ago.
struct Past {
    at: Instant,
    queries: Vec<String>,
    found: Vec<SearchResult>,
}

/// What a program is looking for.
struct Ask<'a> {
    title: &'a str,
    what: What<'a>,
}

enum What<'a> {
    Anything,
    Episodes(u32, Option<u32>),
    /// Year and "month/day".
    Daily(u32, &'a str),
    Film(u32),
}

impl<'a> Ask<'a> {
    fn new(
        q: &'a str,
        season: Option<&str>,
        ep: Option<&'a str>,
        films: bool,
    ) -> Result<Self, &'static str> {
        let (title, year) = release::title_year(q);
        let what = match (season, ep) {
            (Some(s), ep) => {
                let season = s.trim_start_matches(['S', 's']).parse();
                let season = season.map_err(|_| "Incorrect parameter: season")?;
                match ep {
                    Some(day) if day.contains('/') => What::Daily(season, day),
                    Some(e) => {
                        let ep = e.parse().map_err(|_| "Incorrect parameter: ep")?;
                        What::Episodes(season, Some(ep))
                    }
                    None => What::Episodes(season, None),
                }
            }
            (None, _) => match year {
                Some(y) if films => {
                    return Ok(Self {
                        title,
                        what: What::Film(y),
                    });
                }
                _ => What::Anything,
            },
        };
        Ok(Self { title: q, what })
    }

    /// The first one goes to every network, the others to servers only: a node takes one
    /// Kad search per word, and these share the title's.
    fn queries(&self) -> Vec<String> {
        let t = release::keywords(self.title);
        match self.what {
            What::Episodes(s, Some(e)) => {
                vec![
                    t.clone(),
                    format!("{t} {s}x{e:02}"),
                    format!("{t} S{s:02}E{e:02}"),
                ]
            }
            What::Daily(y, day) => vec![format!("{t} {y} {}", day.replace('/', " "))],
            What::Film(y) => vec![t.clone(), format!("{t} {y}")],
            What::Anything | What::Episodes(_, None) => vec![t],
        }
    }

    fn item(&self, r: &SearchResult) -> Option<Item> {
        // The same file goes by several names: the first that fits.
        let name = std::iter::once(&r.name)
            .chain(&r.names)
            .find_map(|n| match self.what {
                What::Anything => Some(openmule_core::download::sanitize_name(n)),
                What::Episodes(s, e) => release::episode(n, self.title, s, e),
                What::Daily(y, day) => release::daily(n, self.title, y, day),
                What::Film(y) => release::film(n, self.title, y),
            })?;
        Item::new(r, name)
    }
}

/// Removes its searches however the request ends.
struct Searches<'a>(&'a Engine, Vec<u32>);

impl Drop for Searches<'_> {
    fn drop(&mut self) {
        for id in &self.1 {
            self.0.remove_search(*id);
        }
    }
}

async fn search(e: &Engine, queries: &[String]) -> Result<Vec<SearchResult>, String> {
    let start = |text: &String, network| {
        let q = SearchQuery {
            text: text.clone(),
            file_type: Some("Video".into()),
            ..Default::default()
        };
        e.start_hidden_search(q, network)
    };
    let started = Instant::now();
    let mut open = Searches(e, vec![start(&queries[0], Network::All)?]);
    let mut left = queries[1..].iter();
    let mut last = (0, started);
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let took = started.elapsed();
        // A server answers one search at a time: give each a few seconds.
        if took.as_secs() >= 5 * open.1.len() as u64
            && let Some(q) = left.next()
        {
            // Without a server there is nobody else to ask.
            open.1.extend(start(q, Network::Server));
        }
        let views: Vec<_> = open.1.iter().filter_map(|id| e.search(*id)).collect();
        let n = views.iter().map(|v| v.results.len()).sum();
        if n != last.0 {
            last = (n, Instant::now());
        }
        let quiet = took.as_secs() >= 25 && n > 0 && last.1.elapsed().as_secs() >= 10;
        let ended = left.len() == 0 && views.iter().all(|v| !v.running);
        if ended || quiet || took >= SEARCH_TIME {
            let mut seen = HashSet::new();
            let all = views.into_iter().flat_map(|v| v.results);
            return Ok(all.filter(|r| seen.insert(r.hash)).collect());
        }
    }
}

struct Item {
    hash: String,
    name: String,
    size: u64,
    sources: u64,
}

impl Item {
    fn new(r: &SearchResult, name: String) -> Option<Self> {
        (r.trust != trust::Verdict::Fake).then(|| Self {
            hash: r.hash.to_string(),
            name,
            size: r.size,
            sources: r.sources,
        })
    }
}

/// eD2K has no list of new files: what the user's saved searches found stands in for it.
fn recent(e: &Engine, films: bool) -> Vec<Item> {
    let ids = e.saved_searches().into_iter().filter_map(|s| s.search_id);
    let mut seen = HashSet::new();
    let mut items: Vec<Item> = ids
        .filter_map(|id| e.search(id))
        .flat_map(|v| v.results)
        .filter(|r| r.file_type.eq_ignore_ascii_case("video"))
        .filter(|r| release::is_episode(&r.name) != films && seen.insert(r.hash))
        .filter_map(|r| Item::new(&r, openmule_core::download::sanitize_name(&r.name)))
        .collect();
    if items.is_empty() {
        // The programs refuse an indexer whose list is empty.
        items.push(Item {
            hash: "0".repeat(32),
            name: "openmule has no recent files".into(),
            size: 1,
            sources: 0,
        });
    }
    items
}

fn magnet(i: &Item) -> String {
    format!(
        "magnet:?xt=urn:btih:{}{PAD}&dn={}&xl={}",
        i.hash,
        // Theirs to read as well: "+" would be a space.
        percent_encode(&i.name).replace('+', "%2B"),
        i.size
    )
}

fn feed(items: &[Item], films: bool) -> Response {
    let cat = if films { 2000 } else { 5000 };
    // eD2K knows no dates.
    let date = http_date(u64::from(unix_now()));
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:torznab="http://torznab.com/schemas/2015/feed"><channel><title>openmule</title>"#,
    );
    for i in items {
        let link = esc(&magnet(i));
        let _ = write!(
            out,
            r#"<item><title>{}</title><guid isPermaLink="false">ed2k:{}</guid><pubDate>{date}</pubDate><size>{size}</size><category>{cat}</category><enclosure url="{link}" length="{size}" type="application/x-bittorrent"/><torznab:attr name="category" value="{cat}"/><torznab:attr name="infohash" value="{}{PAD}"/><torznab:attr name="seeders" value="{n}"/><torznab:attr name="peers" value="{n}"/></item>"#,
            esc(&i.name),
            i.hash,
            i.hash,
            size = i.size,
            n = i.sources,
        );
    }
    out.push_str("</channel></rss>");
    xml(out)
}

/// "Wed, 23 Dec 2026 10:00:00 GMT"
fn http_date(unix: u64) -> String {
    let days = unix / 86400;
    let secs = unix % 86400;
    // Civil date from days, counting years from March.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = (mp + 2) % 12;
    let year = yoe + era * 400 + u64::from(month < 2);
    let week = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(days % 7) as usize];
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][month as usize];
    format!(
        "{week}, {day:02} {month} {year} {:02}:{:02}:{:02} GMT",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

// ---------------------------------------------------------------- aria2

/// A download a program asked for. Kept on disk: finished downloads leave the engine's list
/// at a restart, maybe before the program imported them.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Job {
    name: String,
    size: u64,
    /// It started this download, so it may cancel it.
    ours: bool,
    /// Where the finished file is, and since when (unix time).
    path: Option<PathBuf>,
    finished: u32,
    /// Bytes it had when it last got any, and seconds online without getting more.
    completed: u64,
    idle: u32,
    /// Since when it counts as failed (unix time).
    failed: Option<u32>,
    /// When it was last looked at (unix time).
    #[serde(skip)]
    seen: u32,
}

/// By program, then by file hash.
type Map = BTreeMap<String, BTreeMap<String, Job>>;

pub struct Jobs {
    path: PathBuf,
    map: Mutex<Map>,
    /// Held while searching.
    searching: tokio::sync::Mutex<Vec<Past>>,
}

/// A download as aria2 tells it.
struct Told {
    hash: String,
    job: Job,
    status: &'static str,
    completed: u64,
    rate: u64,
    error: String,
    path: PathBuf,
}

impl Jobs {
    pub fn load(path: PathBuf) -> Self {
        let map = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            map: Mutex::new(map),
            searching: Default::default(),
        }
    }

    fn save(&self, m: &Map) -> std::io::Result<()> {
        write_atomic(&self.path, &serde_json::to_vec(m)?)
    }

    /// `client`'s downloads right now, noting which finished, failed or are gone.
    fn list(&self, e: &Engine, client: &str) -> Vec<Told> {
        let mut m = self.map.lock().expect("jobs lock");
        let Some(jobs) = m.get_mut(client) else {
            return Vec::new();
        };
        let now = unix_now();
        let downloads: HashMap<_, _> = e
            .downloads()
            .into_iter()
            .map(|d| (d.hash.to_string(), d))
            .collect();
        let online = {
            let st = e.state();
            st.server.is_some() || st.kad.connected
        };
        let incoming = e.cfg().incoming_for(client);
        let mut told = Vec::new();
        let mut changed = false;
        jobs.retain(|hash, job| {
            let id: Option<Md4Hash> = hash.parse().ok();
            let Some(id) = id else { return false };
            let mut say = |job: &Job, status, completed, rate, error: &str| {
                told.push(Told {
                    hash: hash.clone(),
                    job: job.clone(),
                    status,
                    completed,
                    rate,
                    error: error.into(),
                    path: job.path.clone().unwrap_or_else(|| incoming.join(&job.name)),
                });
            };
            if let Some(since) = job.failed {
                if now.saturating_sub(since) > KEEP_FAILED {
                    changed = true;
                    return false;
                }
                say(job, "error", job.completed, 0, "Nothing received for days");
                return true;
            }
            if let Some(d) = downloads.get(hash).filter(|d| d.status != Status::Complete) {
                // At 100% it would be imported; it still has to be checked and moved.
                let done = d.completed.min(d.size - 1);
                let away = now.saturating_sub(std::mem::replace(&mut job.seen, now));
                if d.completed != job.completed {
                    // Not worth a write each time: at worst `idle` starts over after a restart.
                    changed |= job.idle >= 3600;
                    (job.completed, job.idle) = (d.completed, 0);
                } else if d.status == Status::Downloading && online {
                    // Time nobody was looking (openmule was closed, say) does not count.
                    let idle = job.idle + if away > 600 { 0 } else { away };
                    changed |= idle / 3600 != job.idle / 3600;
                    job.idle = idle;
                }
                match d.status {
                    Status::Downloading if job.idle >= STALLED => {
                        job.failed = Some(now);
                        changed = true;
                        // What it got is kept, for the user to decide.
                        if job.ours && d.completed == 0 {
                            e.cancel(&id);
                        } else {
                            e.pause(&id);
                        }
                        e.log(
                            "info",
                            format!(
                                "{}: nothing received for days, {client} may look for another file",
                                job.name
                            ),
                        );
                        say(job, "error", done, 0, "Nothing received for days");
                    }
                    // A full disk, say: another release would not help.
                    Status::Error => say(
                        job,
                        "paused",
                        done,
                        0,
                        d.error.as_deref().unwrap_or_default(),
                    ),
                    Status::Paused => say(job, "paused", done, 0, ""),
                    _ => say(job, "active", done, d.rate, ""),
                }
                return true;
            }
            if let Some(f) = e.media(&id)
                && job.path.as_ref() != Some(&f.path)
            {
                job.path = Some(f.path);
                changed = true;
            }
            match &job.path {
                Some(p) if p.exists() => {
                    if job.finished == 0 {
                        job.finished = now;
                        changed = true;
                    }
                    if now.saturating_sub(job.finished) > KEEP_FINISHED {
                        changed = true;
                        return false;
                    }
                    say(job, "active", job.size, 0, "");
                    true
                }
                // Deleted: stop sharing it too.
                Some(_) => {
                    tokio::spawn(e.clone().rescan());
                    changed = true;
                    false
                }
                // Cancelled in openmule: the program should not insist.
                None if e.state().cancelled.contains(&id) => {
                    changed = true;
                    false
                }
                // Finished right before a restart; the shared folders are still being read.
                None => {
                    say(job, "waiting", 0, 0, "");
                    true
                }
            }
        });
        if changed && let Err(err) = self.save(&m) {
            e.log("error", format!("cannot save arr.json: {err}"));
        }
        told
    }

    /// Starts the download a magnet of ours names.
    fn add(&self, e: &Engine, client: &str, link: &str) -> Result<String, String> {
        const NOT_OURS: &str = "openmule only downloads what its own indexer finds: choose it \
             as the download client in that indexer's settings, and another for the rest";
        let params = link.strip_prefix("magnet:?").ok_or(NOT_OURS)?;
        let get = |k: &str| {
            params
                .split('&')
                .find_map(|kv| kv.strip_prefix(k)?.strip_prefix('='))
        };
        let hash = get("xt")
            .and_then(|x| {
                percent_decode(x)
                    .strip_prefix("urn:btih:")
                    .map(str::to_owned)
            })
            .filter(|h| h.len() == 40)
            .and_then(|h| h.strip_suffix(PAD).map(str::to_lowercase))
            .ok_or(NOT_OURS)?;
        let id: Md4Hash = hash.parse().map_err(|_| NOT_OURS)?;
        let size: u64 = get("xl").and_then(|s| s.parse().ok()).ok_or(NOT_OURS)?;
        if id == Md4Hash([0; 16]) {
            return Err("this is not a file".into());
        }
        let name =
            openmule_core::download::sanitize_name(&percent_decode(get("dn").unwrap_or_default()));
        let mut m = self.map.lock().expect("jobs lock");
        // Asked again: it may still be here, paused as failed.
        let had = m
            .get(client)
            .and_then(|j| j.get(&hash))
            .is_some_and(|j| j.ours);
        let unfinished = |e: &Engine| {
            let st = e.state();
            let d = st.downloads.get(&id);
            d.is_some_and(|d| d.status != Status::Complete)
        };
        let mut ours = false;
        if unfinished(e) {
            ours = had;
            e.resume(&id);
        } else if let Some(f) = e.media(&id) {
            if !f.path.exists() {
                tokio::spawn(e.clone().rescan());
                return Err("this file was just deleted: try again in a minute".into());
            }
        } else {
            // The program has its own list of files not to take again.
            if e.downloads().iter().any(|d| d.hash == id) {
                // Finished, then deleted.
                e.cancel(&id);
            }
            e.add_download_as(id, &name, size, true)?;
            ours = true;
            category(e, client)?;
            e.set_category(&id, client)?;
        }
        let job = Job {
            name,
            size,
            ours,
            ..Default::default()
        };
        let gid = gid(&hash).to_owned();
        m.entry(client.into()).or_default().insert(hash, job);
        self.save(&m).map_err(|err| err.to_string())?;
        Ok(gid)
    }

    /// Forgets a download, and cancels it if it had not finished. A finished file stays.
    fn remove(&self, e: &Engine, client: &str, id: &str) -> Result<(), String> {
        let mut m = self.map.lock().expect("jobs lock");
        let jobs = m.get_mut(client).ok_or(UNKNOWN)?;
        let hash = jobs.keys().find(|h| gid(h) == id).ok_or(UNKNOWN)?.clone();
        let job = jobs.remove(&hash).ok_or(UNKNOWN)?;
        let wanted = m.values().any(|j| j.contains_key(&hash));
        self.save(&m).map_err(|err| err.to_string())?;
        if let Ok(h) = hash.parse::<Md4Hash>()
            && job.ours
            && !wanted
        {
            let unfinished = {
                let st = e.state();
                let d = st.downloads.get(&h);
                d.is_some_and(|d| !matches!(d.status, Status::Complete | Status::Completing))
            };
            if unfinished {
                e.cancel(&h);
            }
        }
        Ok(())
    }
}

const UNKNOWN: &str = "no such download";

/// aria2's short name for a download.
fn gid(hash: &str) -> &str {
    &hash[..16]
}

/// Each program's downloads go to a category of its name, made on first use.
fn category(e: &Engine, name: &str) -> Result<(), String> {
    let mut c = e.cfg();
    if c.categories.iter().any(|x| x.name == name) {
        return Ok(());
    }
    c.categories.push(Category {
        name: name.into(),
        incoming_dir: PathBuf::new(),
    });
    c.save().map_err(|err| err.to_string())
}

impl Told {
    fn xml(&self) -> String {
        let text = |k: &str, v: &str| {
            format!(
                "<member><name>{k}</name><value><string>{}</string></value></member>",
                esc(v)
            )
        };
        let any = |k: &str, v: &str| format!("<member><name>{k}</name><value>{v}</value></member>");
        let of = |members: String| format!("<struct>{members}</struct>");
        let file = of(text("path", &self.path.to_string_lossy()));
        of([
            text("gid", gid(&self.hash)),
            text("infoHash", &format!("{}{PAD}", self.hash)),
            text("status", self.status),
            text("totalLength", &self.job.size.to_string()),
            text("completedLength", &self.completed.to_string()),
            text("uploadLength", "0"),
            text("downloadSpeed", &self.rate.to_string()),
            text("errorMessage", &self.error),
            any(
                "files",
                &format!("<array><data><value>{file}</value></data></array>"),
            ),
            any(
                "bittorrent",
                &of(any("info", &of(text("name", &self.job.name)))),
            ),
        ]
        .concat())
    }
}

/// The method and the strings of an XML-RPC call, in order: all these methods need.
fn call(body: &str) -> Option<(&str, Vec<String>)> {
    let (_, rest) = body.split_once("<methodName>")?;
    let (method, mut rest) = rest.split_once("</methodName>")?;
    let mut strings = Vec::new();
    while let Some((_, r)) = rest.split_once("<string") {
        if let Some(r) = r.trim_start().strip_prefix("/>") {
            strings.push(String::new());
            rest = r;
            continue;
        }
        let (text, r) = r.strip_prefix('>')?.split_once("</string>")?;
        strings.push(
            text.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&amp;", "&"),
        );
        rest = r;
    }
    Some((method.trim(), strings))
}

pub async fn rpc(
    State(a): State<App>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    client: Option<Path<String>>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let client = client.map_or_else(|| "aria2".into(), |Path(c)| c.to_lowercase());
    let named = (1..=32).contains(&client.len())
        && client
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !named {
        return StatusCode::NOT_FOUND.into_response();
    }
    // Looking at the files, and saving the list, wait for the disk.
    let done = tokio::runtime::Handle::current()
        .spawn_blocking(move || answer(&a, from, &headers, &client, &body))
        .await;
    match done.unwrap_or_else(|e| Err(e.to_string())) {
        Ok(v) => xml(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><methodResponse><params><param><value>{v}</value></param></params></methodResponse>"#
        )),
        Err(e) => xml(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><methodResponse><fault><value><struct><member><name>faultCode</name><value><int>1</int></value></member><member><name>faultString</name><value><string>{}</string></value></member></struct></value></fault></methodResponse>"#,
            esc(&e)
        )),
    }
}

/// Runs one aria2 method; gives the value's XML.
fn answer(
    a: &App,
    from: SocketAddr,
    headers: &HeaderMap,
    client: &str,
    body: &str,
) -> Result<String, String> {
    let (method, args) = call(body).ok_or("not an XML-RPC call")?;
    let token = args.first().and_then(|t| t.strip_prefix("token:"));
    if !allowed(a, from, headers, token.filter(|t| !t.is_empty())) {
        return Err("Unauthorized: the secret token must be an openmule access token".into());
    }
    let arg = args.get(1).map(String::as_str).unwrap_or_default();
    let string = |s: &str| format!("<string>{}</string>", esc(s));
    let one = |k: &str, v: &str| {
        format!(
            "<struct><member><name>{k}</name><value>{}</value></member></struct>",
            string(v)
        )
    };
    let told = |status: &[&str]| {
        let all = a.jobs.list(&a.e, client);
        let some = all.iter().filter(|t| status.contains(&t.status));
        let values: String = some
            .map(|t| format!("<value>{}</value>", t.xml()))
            .collect();
        format!("<array><data>{values}</data></array>")
    };
    Ok(match method {
        // The version whose calls these are.
        "aria2.getVersion" => one("version", "1.37.0"),
        "aria2.getGlobalOption" => {
            let dir = a.e.cfg().incoming_for(client);
            one("dir", &dir.to_string_lossy())
        }
        "aria2.addUri" => string(&a.jobs.add(&a.e, client, arg)?),
        "aria2.tellStatus" => {
            let all = a.jobs.list(&a.e, client);
            all.iter()
                .find(|t| gid(&t.hash) == arg)
                .ok_or(UNKNOWN)?
                .xml()
        }
        "aria2.tellActive" => told(&["active"]),
        "aria2.tellWaiting" => told(&["waiting", "paused"]),
        "aria2.tellStopped" => told(&["error"]),
        "aria2.forceRemove" | "aria2.remove" => {
            a.jobs.remove(&a.e, client, arg)?;
            string(arg)
        }
        "aria2.removeDownloadResult" => {
            a.jobs.remove(&a.e, client, arg)?;
            string("OK")
        }
        "aria2.addTorrent" => return Err("openmule does not download torrents".into()),
        _ => return Err(format!("no such method: {method}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use openmule_core::Config;

    #[test]
    fn dates() {
        assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(http_date(1_798_020_000), "Wed, 23 Dec 2026 10:00:00 GMT");
        assert_eq!(http_date(1_709_210_096), "Thu, 29 Feb 2024 12:34:56 GMT");
    }

    #[test]
    fn calls_are_read() {
        let body = "<methodCall><methodName>aria2.addUri</methodName><params><param><value>\
            <string>token:a&lt;b</string></value></param><param><value><array><data><value>\
            <string>magnet:?xt=1&amp;dn=2</string></value></data></array></value></param>\
            </params></methodCall>";
        let (method, args) = call(body).unwrap();
        assert_eq!(method, "aria2.addUri");
        assert_eq!(args, ["token:a<b", "magnet:?xt=1&dn=2"]);
        assert!(call("<methodCall/>").is_none());
        assert_eq!(esc("a\u{1}<&\"b"), "a&lt;&amp;&quot;b");
    }

    fn item(hash: &str, name: &str) -> Item {
        Item {
            hash: hash.into(),
            name: name.into(),
            size: 1000,
            sources: 3,
        }
    }

    #[tokio::test]
    async fn a_download_is_followed_to_its_end() {
        let root =
            std::env::temp_dir().join(format!("om-arr-{}", openmule_core::util::random_u32()));
        let cfg = Config {
            data_dir: root.clone(),
            temp_dir: root.join("temp"),
            incoming_dir: root.join("inc"),
            tcp_port: 0,
            udp_port: 0,
            kad: false,
            upnp: false,
            auto_connect: false,
            check_updates: false,
            countries: false,
            ..Config::default()
        };
        std::fs::create_dir_all(root.join("inc")).unwrap();
        let e = Engine::start(cfg).await.unwrap();
        let file = root.join("arr.json");
        let jobs = Jobs::load(file.clone());
        let status = |j: &Jobs, c| j.list(&e, c).first().map(|t| (t.status, t.completed));

        // Not ours: a torrent, and the entry that stands for "nothing new".
        for bad in [
            "http://x",
            "magnet:?xt=urn:btih:0123456789012345678901234567890123456789&xl=5",
        ] {
            assert!(jobs.add(&e, "sonarr", bad).unwrap_err().contains("indexer"));
        }
        assert!(
            jobs.add(&e, "sonarr", &magnet(&item(&"0".repeat(32), "x")))
                .is_err()
        );

        let h = "0123456789abcdef0123456789abcdef";
        let link = magnet(&item(h, "Ñu & C+ 1x02.mkv"));
        let id = jobs.add(&e, "sonarr", &link).unwrap();
        assert_eq!(id, "0123456789abcdef");
        let d = &e.downloads()[0];
        assert_eq!(
            (d.name.as_str(), d.category.as_str()),
            ("Ñu & C+ 1x02.mkv", "sonarr")
        );
        assert_eq!(status(&jobs, "sonarr"), Some(("active", 0)));
        assert_eq!(status(&jobs, "radarr"), None);
        // Both programs may want it: it lasts until the last one lets go.
        jobs.add(&e, "radarr", &link).unwrap();
        jobs.remove(&e, "radarr", &id).unwrap();
        assert_eq!(e.downloads().len(), 1);

        // Nothing for days: failed, also after a restart, and tried again when asked.
        let set = |f: &dyn Fn(&mut Job)| {
            f(jobs
                .map
                .lock()
                .unwrap()
                .get_mut("sonarr")
                .unwrap()
                .get_mut(h)
                .unwrap())
        };
        set(&|j| j.idle = STALLED);
        assert_eq!(status(&jobs, "sonarr"), Some(("error", 0)));
        assert!(e.downloads().is_empty(), "it had nothing");
        assert_eq!(
            status(&Jobs::load(file.clone()), "sonarr"),
            Some(("error", 0))
        );
        jobs.add(&e, "sonarr", &link).unwrap();
        assert_eq!(status(&jobs, "sonarr"), Some(("active", 0)));

        // Cancelled by the user: gone.
        e.cancel(&h.parse().unwrap());
        assert_eq!(status(&jobs, "sonarr"), None);

        // Already here: finished at once, still so after a restart, gone when deleted.
        let path = root.join("inc/b.mkv");
        std::fs::write(&path, [7; 1000]).unwrap();
        while e.library().is_empty() {
            e.clone().rescan().await;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let h = e.library()[0].file.hash.to_string();
        let id = jobs.add(&e, "sonarr", &magnet(&item(&h, "b.mkv"))).unwrap();
        for j in [&jobs, &Jobs::load(file.clone())] {
            assert_eq!(status(j, "sonarr"), Some(("active", 1000)));
            assert_eq!(j.list(&e, "sonarr")[0].path, path);
        }
        jobs.remove(&e, "sonarr", &id).unwrap();
        assert!(path.exists() && status(&jobs, "sonarr").is_none());
        jobs.add(&e, "sonarr", &magnet(&item(&h, "b.mkv"))).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(status(&jobs, "sonarr"), None);
        e.shutdown().await;
        let _ = std::fs::remove_dir_all(root);
    }
}
