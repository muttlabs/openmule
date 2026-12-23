//! Reads eD2K file names the way people write them ("Temporada 1 Capitulo 2", "1x02") and,
//! when one clearly is the episode or film asked for, gives it a name Sonarr and Radarr
//! understand.

use openmule_core::download::sanitize_name;

const ARTICLES: &[&str] = &[
    "the", "a", "an", "el", "la", "los", "las", "le", "les", "il", "lo", "gli", "der", "die",
    "das", "o", "os", "as",
];
const SEASON: &[&str] = &[
    "s",
    "t",
    "temp",
    "temporada",
    "season",
    "saison",
    "stagione",
    "staffel",
];
const EPISODE: &[&str] = &[
    "e", "ep", "epi", "episode", "episodio", "cap", "capitulo", "folge",
];
/// Words around a title that are not part of it.
const NOISE: &[&str] = &[
    "serie",
    "series",
    "tv",
    "pelicula",
    "peli",
    "film",
    "movie",
    "by",
    "hdtv",
    "dvb",
    "dvdrip",
    "dvd",
    "bdrip",
    "brrip",
    "bluray",
    "web",
    "webrip",
    "dl",
    "tvrip",
    "satrip",
    "vhsrip",
    "divx",
    "xvid",
    "x",
    "h",
    "264",
    "265",
    "x264",
    "480",
    "720",
    "1080",
    "2160",
    "p",
    "hd",
    "sd",
    "ac",
    "3",
    "ac3",
    "spanish",
    "espanol",
    "castellano",
    "latino",
    "english",
    "ingles",
    "french",
    "italian",
    "ita",
    "eng",
    "esp",
    "spa",
    "german",
    "dual",
    "vose",
    "vo",
    // Tags some clients put in front of names.
    "kad",
    "usenet",
    "torrent",
    "emule",
    "qt",
    "org",
];

/// Lower case without accents, cut into runs of letters and of digits.
fn tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last = None;
    for c in s.chars().flat_map(char::to_lowercase) {
        // Two code points: a letter and its accent.
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        let c = match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'ª' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'º' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        };
        // "Marvel's" and "Marvels" are the same word.
        if c == '\'' || c == '’' {
            continue;
        }
        let kind = c.is_alphanumeric().then_some(c.is_ascii_digit());
        if let Some(digit) = kind {
            if last == Some(digit) {
                out.last_mut().expect("a run is open").push(c);
            } else {
                out.push(c.into());
            }
        }
        last = kind;
    }
    out
}

fn without_article(t: &[String]) -> &[String] {
    match t {
        [first, rest @ ..] if !rest.is_empty() && ARTICLES.contains(&first.as_str()) => rest,
        _ => t,
    }
}

fn file_stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

struct Marker {
    /// First token of the marker: the title comes before.
    at: usize,
    season: u32,
    episode: u32,
    /// Written `S01E02` or `1x02`, which every program reads.
    standard: bool,
    /// More than one episode in the file.
    several: bool,
}

/// The first thing in a name that says which episode it is.
fn marker(t: &[String]) -> Option<Marker> {
    let word = |i: usize, list: &[&str]| t.get(i).is_some_and(|w| list.contains(&w.as_str()));
    let num = |i: usize, digits: std::ops::RangeInclusive<usize>| {
        t.get(i)
            .filter(|w| digits.contains(&w.len()) && w.as_bytes()[0].is_ascii_digit())
            .and_then(|w| w.parse::<u32>().ok())
    };
    for at in 0..t.len() {
        let (season, episode, end, standard) = if let (true, Some(s), true, Some(e)) = (
            word(at, SEASON),
            num(at + 1, 1..=2),
            word(at + 2, EPISODE),
            num(at + 3, 1..=3),
        ) {
            (s, e, at + 4, t[at] == "s" && t[at + 2] == "e")
        } else if let (Some(s), true, Some(e)) =
            (num(at, 1..=2), word(at + 1, &["x"]), num(at + 2, 1..=2))
        {
            (s, e, at + 3, t[at + 2].len() == 2)
        } else if let Some(s) = num(at, 1..=2) {
            // "1ª Temporada Capitulo 2"
            let i = at + 1 + usize::from(word(at + 1, &["a", "o"]));
            match num(i + 2, 1..=3) {
                Some(e) if word(i, SEASON) && t[i].len() > 1 && word(i + 1, EPISODE) => {
                    (s, e, i + 3, false)
                }
                _ => continue,
            }
        } else if let (true, Some(n)) = (word(at, EPISODE), num(at + 1, 3..=4)) {
            // "Cap.102"
            (n / 100, n % 100, at + 2, false)
        } else {
            continue;
        };
        let next = num(end, 1..=2).or_else(|| {
            (word(end, EPISODE) || word(end, &["x"]))
                .then(|| num(end + 1, 1..=2))
                .flatten()
        });
        return Some(Marker {
            at,
            season,
            episode,
            standard,
            several: next == Some(episode + 1),
        });
    }
    None
}

/// Whether `before`, what a name has before its episode or year, is just this title.
fn is_title(before: &[String], title: &[String]) -> bool {
    let mut want = without_article(title).iter().peekable();
    for w in before {
        if want.peek() == Some(&w) {
            want.next();
        } else if !NOISE.contains(&w.as_str()) && !ARTICLES.contains(&w.as_str()) {
            return false;
        }
    }
    want.peek().is_none()
}

/// Whether one of the pieces `cuts` leaves of a name is just this title, as in
/// "Origen (Inception) (2010)".
fn has_piece(name: &str, title: &[String], cuts: &[char]) -> bool {
    let title = without_article(title);
    // "[It]" is a language, "(Up)" could be anything.
    title.iter().map(String::len).sum::<usize>() >= 4
        && name
            .split(cuts)
            .any(|p| without_article(&tokens(p)) == title)
}

fn has_title(name: &[String], title: &[String]) -> bool {
    without_article(title).iter().all(|w| name.contains(w))
}

/// Whether a name says which episode it is: a series, not a film.
pub fn is_episode(name: &str) -> bool {
    marker(&tokens(file_stem(name))).is_some()
}

/// The name to offer `name` under when `title`, `season` and `episode` (none: any) were asked
/// for. `None` when it is something else. Doubtful names stay as they are: the program that
/// asked judges them.
pub fn episode(name: &str, title: &str, season: u32, episode: Option<u32>) -> Option<String> {
    let (t, want) = (tokens(file_stem(name)), tokens(title));
    if !has_title(&t, &want) {
        return None;
    }
    let Some(m) = marker(&t) else {
        // "Title 102"
        let bare = format!("{season}{:02}", episode?);
        return t.contains(&bare).then(|| sanitize_name(name));
    };
    if m.season != season || episode.is_some_and(|e| e != m.episode) {
        return None;
    }
    let before = &t[..m.at];
    // Only between brackets: "CSI - Miami" is not "CSI".
    let in_brackets = name
        .split(['(', '['])
        .skip(1)
        .filter_map(|p| p.split_once([')', ']']))
        .any(|(p, _)| has_piece(p, &want, &[]));
    let titled = is_title(before, &want) || in_brackets;
    if m.several || !titled || (m.standard && before == want) {
        return Some(sanitize_name(name));
    }
    Some(sanitize_name(&format!(
        "{title} S{season:02}E{:02} {name}",
        m.episode
    )))
}

/// The daily show's episode of a date, `day` being "12/23".
pub fn daily(name: &str, title: &str, year: u32, day: &str) -> Option<String> {
    let (t, want) = (tokens(file_stem(name)), tokens(title));
    let (m, d) = day.split_once('/')?;
    let year = year.to_string();
    let dated = t
        .windows(3)
        .any(|w| w == [year.as_str(), m, d] || w == [d, m, year.as_str()]);
    (dated && has_title(&t, &want)).then(|| sanitize_name(name))
}

/// Splits "The Matrix 1999".
pub fn title_year(q: &str) -> (&str, Option<u32>) {
    match q.trim().rsplit_once(' ') {
        Some((title, y)) if is_year(y) => (title.trim(), y.parse().ok()),
        _ => (q.trim(), None),
    }
}

fn is_year(w: &str) -> bool {
    w.len() == 4 && w.parse().is_ok_and(|y: u32| (1900..2100).contains(&y))
}

/// Like [`episode`], for a film. One without its year stays as it is: it could be a remake.
pub fn film(name: &str, title: &str, year: u32) -> Option<String> {
    let (t, want) = (tokens(file_stem(name)), tokens(title));
    if !has_title(&t, &want) {
        return None;
    }
    let years: Vec<(usize, u32)> = t
        .iter()
        .enumerate()
        .filter(|(_, w)| is_year(w) && !want.contains(w))
        .filter_map(|(i, w)| Some((i, w.parse().ok()?)))
        .collect();
    if let Some(&(at, _)) = years.iter().find(|(_, y)| *y == year)
        && t[..at] != want
        && (is_title(&t[..at], &want) || has_piece(name, &want, &['(', ')', '[', ']', '-']))
    {
        return Some(sanitize_name(&format!("{title} ({year}) {name}")));
    }
    // Release years differ by one between countries.
    (years.is_empty() || years.iter().any(|(_, y)| y.abs_diff(year) <= 1))
        .then(|| sanitize_name(name))
}

/// The words to search for: no article and no single letters, which names often lack.
pub fn keywords(title: &str) -> String {
    let words: Vec<&str> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let rest = match words.as_slice() {
        [first, rest @ ..]
            if !rest.is_empty() && ARTICLES.contains(&first.to_lowercase().as_str()) =>
        {
            rest
        }
        all => all,
    };
    let long: Vec<&str> = rest
        .iter()
        .copied()
        .filter(|w| w.chars().count() > 1 || w.chars().all(|c| c.is_ascii_digit()))
        .collect();
    if long.is_empty() { rest } else { &long }.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episodes_get_a_name_the_programs_read() {
        let bbt = |n: &str| episode(n, "The Big Bang Theory", 1, Some(2));
        let same = |n: &str| assert_eq!(bbt(n).as_deref(), Some(n));
        let renamed = |n: &str| {
            let new = format!("The Big Bang Theory S01E02 {n}");
            assert_eq!(bbt(n), Some(new), "{n}");
        };
        same("The.Big.Bang.Theory.S01E02.720p.HDTV.x264-GRP.mkv");
        same("The Big Bang Theory 1x02 [Spanish] by Pepito.mkv");
        renamed("Big Bang Theory - 1x02 - La hipotesis del batido.avi");
        renamed("(Serie) The Big Bang Theory - 1x02.avi");
        renamed("The Big Bang Theory Temporada 1 Capitulo 2 DVB.avi");
        renamed("The Big Bang Theory T1 Cap 02.avi");
        renamed("The Big Bang Theory [HDTV][Cap.102][Español Castellano].avi");
        renamed("La teoria (The Big Bang Theory) 1x02.avi");
        renamed("[kad emule-qt.org] The Big Bang Theory - S01E02.avi");
        renamed("The Big Bang Theory 1ª Temporada Capítulo 2.avi");
        // Doubtful: left for the program to judge.
        same("the_big_bang_theory_102.avi");
        same("The Big Bang Theory 1x02-03.avi");
        same("The Big Bang Theory Fans Podcast 1x02.avi");
        same("The Big Bang Theory - Miami 1x02.avi");
        // Something else.
        assert_eq!(bbt("The Big Bang Theory 1x03.avi"), None);
        assert_eq!(bbt("The Big Bang Theory 2x02.avi"), None);
        assert_eq!(bbt("Young Sheldon 1x02.avi"), None);
        assert_eq!(bbt("The Big Bang Theory 1920x1080.avi"), None);
        assert_eq!(bbt("The Big Bang Theory.avi"), None);
        // A whole season: each episode by itself.
        assert_eq!(
            episode("Big Bang Theory 1x07.avi", "The Big Bang Theory", 1, None).as_deref(),
            Some("The Big Bang Theory S01E07 Big Bang Theory 1x07.avi")
        );
        assert!(is_episode("Dark T2 Cap 3.mkv") && !is_episode("Blade Runner 2049 (2017).mkv"));
        let news = |n: &str| daily(n, "The News", 2026, "12/23").is_some();
        assert!(news("The News 2026.12.23.mkv") && news("News 23-12-2026.avi"));
        assert!(!news("The News 2026.12.22.mkv"));
    }

    #[test]
    fn films_need_their_year_to_be_renamed() {
        assert_eq!(title_year("The Matrix 1999"), ("The Matrix", Some(1999)));
        assert_eq!(title_year("1917"), ("1917", None));
        let m = |n: &str| film(n, "The Matrix", 1999);
        let same = |n: &str| assert_eq!(m(n).as_deref(), Some(n));
        same("The Matrix (1999) [Spanish] DVDRip.avi");
        same("Matrix - Castellano.avi");
        same("The Matrix Revisited 1999.avi");
        for n in [
            "Matrix [DVDRip][1999][Castellano].avi",
            "(Pelicula) The Matrix 1999.avi",
            "Origen.(Matrix).(1999).Spanish.mkv",
            "The Matrix - La matriz - 1999.mkv",
        ] {
            assert_eq!(m(n), Some(format!("The Matrix (1999) {n}")));
        }
        assert_eq!(m("The Matrix Reloaded 2003.avi"), None);
        assert_eq!(
            film("1917 (2019).mkv", "1917", 2019).as_deref(),
            Some("1917 (2019).mkv")
        );
    }

    #[test]
    fn keywords_skip_what_names_lack() {
        assert_eq!(keywords("The Big Bang Theory"), "Big Bang Theory");
        assert_eq!(keywords("Marvel's Daredevil"), "Marvel Daredevil");
        assert_eq!(keywords("It"), "It");
        assert_eq!(keywords("V"), "V");
        assert_eq!(keywords("Toy Story 3"), "Toy Story 3");
    }
}
