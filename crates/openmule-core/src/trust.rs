//! Spots likely fakes in search results from what the networks already tell us: the
//! names a file is published under, its type and size, and the ratings people gave it.
//! Every verdict carries its reasons, so the UI can say why.

use serde::Serialize;

use crate::Note;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    #[default]
    Ok,
    Suspicious,
    Fake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// A program dressed up as something else: "movie.avi.exe".
    DisguisedProgram,
    /// Scripts and shortcuts (.scr, .vbs, .lnk…) are rarely shared for good reasons.
    RiskyType,
    /// Far too small for the kind of file its name says it is.
    TooSmall,
    /// The same file is published under several unrelated names.
    ManyNames,
    /// People who have the file rated it as fake (eMule's lowest rating).
    RatedFake,
}

/// Extensions that run code when opened.
pub const PROGRAM_EXTENSIONS: &[&str] = &[
    "exe", "com", "scr", "pif", "bat", "cmd", "msi", "vbs", "vbe", "js", "jse", "wsf", "wsh",
    "ps1", "hta", "cpl", "lnk", "jar", "app", "dmg", "pkg", "apk", "deb", "rpm", "appimage", "sh",
    "run",
];

/// The subset that is almost never shared on purpose.
const RISKY: &[&str] = &[
    "scr", "pif", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "cpl", "lnk",
];

/// Extensions a disguised program pretends to have.
const BAIT: &[&str] = &[
    "avi", "mkv", "mp4", "mpg", "mpeg", "wmv", "mov", "divx", "xvid", "mp3", "flac", "ogg", "wav",
    "m4a", "pdf", "doc", "docx", "txt", "jpg", "jpeg", "png", "gif", "iso", "zip", "rar", "7z",
    "epub", "srt",
];

fn ext(name: &str) -> Option<String> {
    let (_, e) = name.rsplit_once('.')?;
    (!e.is_empty() && e.len() <= 10).then(|| e.to_ascii_lowercase())
}

pub fn is_program(name: &str) -> bool {
    ext(name).is_some_and(|e| PROGRAM_EXTENSIONS.contains(&e.as_str()))
}

/// Words of a name that say what it is (no extension, no short or numeric noise).
fn words(name: &str) -> Vec<String> {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    stem.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3 && !w.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_lowercase)
        .collect()
}

/// Judges one result. `names` are the other names the same file was published under;
/// `notes` the comments and ratings known for it.
pub fn judge(
    name: &str,
    size: u64,
    file_type: &str,
    names: &[String],
    notes: &[Note],
) -> (Verdict, Vec<Reason>) {
    let mut found = Vec::new();
    let e = ext(name).unwrap_or_default();
    if PROGRAM_EXTENSIONS.contains(&e.as_str()) {
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
        if ext(stem).is_some_and(|b| BAIT.contains(&b.as_str())) {
            found.push((Verdict::Fake, Reason::DisguisedProgram));
        } else if RISKY.contains(&e.as_str()) {
            found.push((Verdict::Suspicious, Reason::RiskyType));
        }
    }
    let tiny = match file_type.to_ascii_lowercase().as_str() {
        "video" => size < 1 << 20,
        "audio" => size < 32 << 10,
        _ => false,
    };
    if tiny {
        found.push((Verdict::Suspicious, Reason::TooSmall));
    }
    // Fakes are often one file published under whatever titles are popular. Translated
    // titles are legitimate, so one unrelated name is fine.
    let ours = words(name);
    let unrelated = names
        .iter()
        .filter(|n| {
            let w = words(n);
            !w.is_empty() && !ours.is_empty() && !w.iter().any(|x| ours.contains(x))
        })
        .count();
    match unrelated {
        0 | 1 => {}
        2 | 3 => found.push((Verdict::Suspicious, Reason::ManyNames)),
        _ => found.push((Verdict::Fake, Reason::ManyNames)),
    }
    let rated: Vec<u8> = notes.iter().map(|n| n.rating).filter(|r| *r > 0).collect();
    let fake_votes = rated.iter().filter(|r| **r == 1).count();
    if fake_votes > 0 {
        let v = if fake_votes * 2 >= rated.len() {
            Verdict::Fake
        } else {
            Verdict::Suspicious
        };
        found.push((v, Reason::RatedFake));
    }
    let verdict = found.iter().map(|f| f.0).max().unwrap_or_default();
    (verdict, found.into_iter().map(|f| f.1).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(rating: u8) -> Note {
        Note {
            by: String::new(),
            name: String::new(),
            rating,
            comment: String::new(),
        }
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn ordinary_files_are_ok() {
        let (v, r) = judge(
            "Big Buck Bunny 1080p.mkv",
            700 << 20,
            "Video",
            &names(&["big_buck_bunny.mkv", "Buck Bunny (2008).mkv"]),
            &[note(5), note(4)],
        );
        assert_eq!((v, r), (Verdict::Ok, vec![]));
        assert_eq!(judge("setup.exe", 30 << 20, "Pro", &[], &[]).0, Verdict::Ok);
        // One translated title is normal.
        assert_eq!(
            judge(
                "La vida es bella.avi",
                700 << 20,
                "Video",
                &names(&["Life is beautiful.avi"]),
                &[]
            )
            .0,
            Verdict::Ok
        );
    }

    #[test]
    fn disguised_and_risky_programs() {
        assert_eq!(
            judge("Movie 2026.avi.exe", 1 << 20, "Pro", &[], &[]),
            (Verdict::Fake, vec![Reason::DisguisedProgram])
        );
        assert_eq!(
            judge("photos.lnk", 2048, "", &[], &[]),
            (Verdict::Suspicious, vec![Reason::RiskyType])
        );
        assert!(is_program("Tool.MSI") && !is_program("song.mp3") && !is_program("noext"));
    }

    #[test]
    fn tiny_media_many_names_and_ratings() {
        assert_eq!(
            judge("Concert.mp4", 400 << 10, "Video", &[], &[]).1,
            vec![Reason::TooSmall]
        );
        let many = names(&[
            "Alpha Movie.avi",
            "Beta Film.avi",
            "Gamma Show.avi",
            "Delta Thing.avi",
        ]);
        assert_eq!(
            judge("Omega Story.avi", 700 << 20, "Video", &many, &[]),
            (Verdict::Fake, vec![Reason::ManyNames])
        );
        assert_eq!(
            judge("Omega Story.avi", 700 << 20, "Video", &many[..2], &[]).0,
            Verdict::Suspicious
        );
        assert_eq!(
            judge(
                "x song.mp3",
                4 << 20,
                "Audio",
                &[],
                &[note(1), note(5), note(1)]
            )
            .0,
            Verdict::Fake
        );
        assert_eq!(
            judge(
                "x song.mp3",
                4 << 20,
                "Audio",
                &[],
                &[note(1), note(5), note(4)]
            )
            .0,
            Verdict::Suspicious
        );
    }
}
