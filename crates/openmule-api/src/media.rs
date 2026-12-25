//! Playing and saving files from the web UI: the file itself with HTTP ranges, and a
//! live conversion with ffmpeg (when installed) for what the browser can't play.
//!
//! The files come from strangers: only known audio and video types are shown inline (an
//! HTML file on our origin could read the UI's token), and ffmpeg may only read the file
//! itself (a playlist in disguise could read others or call out).

use std::ffi::OsString;
use std::ops::Range;
use std::path::{Path as FsPath, PathBuf};
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::Duration;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use futures_util::stream;
use openmule_core::Media;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::{Semaphore, SemaphorePermit};
use tower_http::services::ServeFile;

use crate::{ApiError, ApiResult, App, bad, hash, not_found, ok};

/// Conversions at once: each may take every core of a small NAS.
static SLOTS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(3));

/// Demuxers that read one file and nothing else (no hls, dash, concat, image sequences…).
const FORMATS: &str = "matroska,mov,avi,mp3,flac,ogg,wav,w64,aiff,asf,mpegts,mpeg,mpegvideo,flv,aac,ac3,eac3,dts,ape,rm,m4v,wv,mpc,mpc8,tta,amr";

/// The type to show a file as; `None` is only offered as a download.
fn inline_type(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "mp4" | "m4v" | "mov" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "ogm" | "ogv" => "video/ogg",
        "avi" => "video/x-msvideo",
        "wmv" => "video/x-ms-wmv",
        "flv" => "video/x-flv",
        "mpg" | "mpeg" | "vob" => "video/mpeg",
        "ts" => "video/mp2t",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "wma" => "audio/x-ms-wma",
        "ape" => "audio/x-ape",
        // Not SVG: it can run scripts.
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        _ => return None,
    })
}

/// `name` for an address or a header.
fn percent(name: &str) -> String {
    let mut v = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            v.push(b as char);
        } else {
            v.push_str(&format!("%{b:02X}"));
        }
    }
    v
}

/// `attachment` with the name in UTF-8 (RFC 6266).
fn attachment(name: &str) -> HeaderValue {
    let v = format!("attachment; filename*=UTF-8''{}", percent(name));
    HeaderValue::from_str(&v).unwrap_or(HeaderValue::from_static("attachment"))
}

/// The range to answer for a file with `gaps`: what was asked, up to the first missing
/// byte. `Err` when it starts in one. Suffix and multiple ranges count as the whole file.
fn up_to_gap(range: Option<&str>, gaps: &[Range<u64>]) -> Result<String, ()> {
    let (start, end) = range
        .and_then(|r| r.strip_prefix("bytes=")?.split_once('-'))
        .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok())))
        .unwrap_or((0, None));
    let Some(gap) = gaps.iter().find(|g| g.end > start) else {
        return Ok(end.map_or(format!("bytes={start}-"), |e| format!("bytes={start}-{e}")));
    };
    if gap.start <= start {
        return Err(());
    }
    let last = end.map_or(gap.start - 1, |e| e.min(gap.start - 1));
    Ok(format!("bytes={start}-{last}"))
}

fn find(a: &App, h: &str) -> Result<Media, ApiError> {
    a.e.media(&hash(h)?).ok_or_else(not_found)
}

#[derive(Deserialize)]
pub struct FileQuery {
    /// Present: save it instead of playing it.
    download: Option<String>,
}

pub async fn file(
    State(a): State<App>,
    Path(h): Path<String>,
    Query(q): Query<FileQuery>,
    req: Request,
) -> ApiResult {
    send(find(&a, &h)?, q.download.is_some(), req).await
}

async fn send(m: Media, download: bool, mut req: Request) -> ApiResult {
    let kind = inline_type(&m.name).filter(|_| !download);
    if !m.gaps.is_empty() {
        let missing = || ApiError(StatusCode::CONFLICT, "not downloaded yet".into());
        if download {
            return Err(missing());
        }
        let asked = req.headers().get(header::RANGE);
        let range = up_to_gap(asked.and_then(|v| v.to_str().ok()), &m.gaps.0);
        let range = range.map_err(|()| missing())?;
        let range = HeaderValue::from_str(&range).map_err(|_| missing())?;
        req.headers_mut().insert(header::RANGE, range);
    }
    let mut res = ServeFile::new(&m.path)
        .try_call(req)
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map(Body::new);
    let head = res.headers_mut();
    head.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(kind.unwrap_or("application/octet-stream")),
    );
    if !m.gaps.is_empty()
        && let Some(sent) = head
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
        && let Some((range, _)) = sent.split_once('/')
        && let Ok(v) = HeaderValue::from_str(&format!("{range}/{}", m.size))
    {
        head.insert(header::CONTENT_RANGE, v);
    }
    if kind.is_none() {
        head.insert(header::CONTENT_DISPOSITION, attachment(&m.name));
    }
    Ok(res)
}

/// Options that keep ffmpeg and ffprobe to this one file, and the file.
fn input(path: &FsPath) -> [OsString; 6] {
    let mut file = OsString::from("file:");
    file.push(path);
    [
        "-protocol_whitelist".into(),
        "file".into(),
        "-format_whitelist".into(),
        FORMATS.into(),
        "-i".into(),
        file,
    ]
}

/// What is inside, so the UI can tell whether the browser plays it. `convert` is whether
/// ffmpeg is there; without it nothing else is known.
pub async fn info(State(a): State<App>, Path(h): Path<String>) -> ApiResult {
    let m = find(&a, &h)?;
    let probe = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_format",
            "-show_streams",
            "-of",
            "json",
        ])
        .args(input(&m.path))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let v: Value = match tokio::time::timeout(Duration::from_secs(20), probe).await {
        Ok(Ok(out)) => serde_json::from_slice(&out.stdout).unwrap_or_default(),
        Ok(Err(_)) => return ok(json!({ "convert": false, "subtitles": beside(&m) })),
        Err(_) => Value::Null,
    };
    let mut subtitles: Vec<Value> = Vec::new();
    let none = Vec::new();
    let all = v["streams"].as_array().unwrap_or(&none);
    let of = |kind: &'static str| all.iter().filter(move |s| s["codec_type"] == kind);
    let video = of("video").find(|s| s["disposition"]["attached_pic"] != 1);
    for (n, s) in of("subtitle").enumerate() {
        // The rest are pictures (DVD, Blu-ray), which no browser shows.
        if matches!(
            s["codec_name"].as_str(),
            Some("subrip" | "ass" | "ssa" | "mov_text" | "webvtt" | "text")
        ) {
            let tags = &s["tags"];
            subtitles
                .push(json!({ "track": n, "language": tags["language"], "title": tags["title"] }));
        }
    }
    subtitles.extend(beside(&m));
    ok(json!({
        "convert": true,
        "format": v["format"]["format_name"],
        "duration": v["format"]["duration"].as_str().and_then(|d| d.parse::<f64>().ok()),
        "video": video.map(|s| json!({ "codec": s["codec_name"], "pixels": s["pix_fmt"], "width": s["width"], "height": s["height"] })),
        "bitrate": v["format"]["bit_rate"].as_str().and_then(|b| b.parse::<u64>().ok()),
        "subtitles": subtitles,
        "audio": of("audio").map(|s| json!({
            "codec": s["codec_name"],
            "channels": s["channels"],
            "language": s["tags"]["language"],
            "title": s["tags"]["title"],
        })).collect::<Vec<_>>(),
    }))
}

/// Subtitle files next to a video that carry its name: `Film.srt`, `Film.es.srt`…
fn sidecars(video: &FsPath) -> Vec<(String, PathBuf)> {
    let stem = |p: &FsPath| Some(p.file_stem()?.to_string_lossy().to_lowercase());
    let (Some(dir), Some(own)) = (video.parent(), stem(video)) else {
        return Vec::new();
    };
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| {
            let ext = p.extension().unwrap_or_default().to_ascii_lowercase();
            let rest = stem(p).and_then(|s| Some(s.strip_prefix(&own)?.to_owned()));
            (ext == "srt" || ext == "vtt")
                && rest
                    .is_some_and(|r| r.is_empty() || r.starts_with(['.', '-', '_', ' ', '(', '[']))
        })
        .filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), p)))
        .collect();
    v.sort();
    v
}

fn beside(m: &Media) -> Vec<Value> {
    if !m.gaps.is_empty() {
        return Vec::new(); // still in the temp folder
    }
    let own = m.path.file_stem().unwrap_or_default().to_string_lossy();
    let label = |name: &str| {
        let rest: String = name.chars().skip(own.chars().count()).collect();
        let rest = rest.rsplit_once('.').map_or("", |(a, _)| a);
        rest.trim_matches(|c: char| !c.is_alphanumeric()).to_owned()
    };
    let found = sidecars(&m.path).into_iter();
    found
        .map(|(name, _)| json!({ "file": name, "title": label(&name) }))
        .collect()
}

/// Text of a subtitle file: UTF-8, UTF-16 or, as old ones are, the Western Windows set.
// shortcut: other old alphabets (Cyrillic, Greek…) come out wrong; guess them if someone asks.
fn decode(b: &[u8]) -> String {
    let wide = |f: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = b[2..].as_chunks::<2>().0.iter().map(|c| f(*c)).collect();
        String::from_utf16_lossy(&units)
    };
    match b {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => std::str::from_utf8(b).map_or_else(
            |_| b.iter().map(|&c| c as char).collect(),
            |s| s.trim_start_matches('\u{feff}').to_owned(),
        ),
    }
}

/// SubRip as the WebVTT browsers read: a first line, points in the times, and none of
/// the `{\an8}` position marks they would show as text.
fn to_vtt(srt: &str) -> String {
    if srt.starts_with("WEBVTT") {
        return srt.to_owned();
    }
    let mut out = String::from("WEBVTT\n\n");
    for line in srt.lines() {
        if line.contains("-->") {
            out.push_str(&line.replace(',', "."));
        } else {
            let mut rest = line;
            while let Some((before, mark)) = rest.split_once("{\\") {
                out.push_str(before);
                rest = mark.split_once('}').map_or("", |(_, after)| after);
            }
            out.push_str(rest);
        }
        out.push('\n');
    }
    out
}

#[derive(Deserialize)]
pub struct SubtitleQuery {
    /// One inside the video…
    track: Option<u32>,
    /// …or the name of a file next to it.
    file: Option<String>,
}

/// Subtitles as WebVTT.
pub async fn subtitles(
    State(a): State<App>,
    Path(h): Path<String>,
    Query(q): Query<SubtitleQuery>,
) -> ApiResult {
    let m = find(&a, &h)?;
    let kind = [(header::CONTENT_TYPE, "text/vtt; charset=utf-8")];
    if let Some(n) = q.track {
        let slot = LIGHT.acquire().await.map_err(|_| not_found())?;
        let mut c = Command::new("ffmpeg");
        c.args(["-v", "error", "-nostdin", "-copyts"])
            .args(input(&m.path))
            .args(["-map", &format!("0:s:{n}"), "-f", "webvtt", "pipe:1"]);
        return Ok((kind, output(c, slot)?).into_response());
    }
    // Only one we listed: the name comes from outside.
    let (_, path) = sidecars(&m.path)
        .into_iter()
        .find(|(name, _)| Some(name) == q.file.as_ref())
        .ok_or_else(not_found)?;
    if tokio::fs::metadata(&path)
        .await
        .is_ok_and(|m| m.len() > 10 << 20)
    {
        return Err(not_found());
    }
    let text = tokio::fs::read(&path).await.map_err(|_| not_found())?;
    Ok((kind, to_vtt(&decode(&text))).into_response())
}

/// Short jobs at once: single pictures and subtitles.
static LIGHT: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

#[derive(Deserialize)]
pub struct FrameQuery {
    /// Seconds in.
    at: f64,
}

/// One small picture of a video, to see what it is without playing it.
pub async fn frame(
    State(a): State<App>,
    Path(h): Path<String>,
    Query(q): Query<FrameQuery>,
) -> ApiResult {
    let m = find(&a, &h)?;
    let _slot = LIGHT.acquire().await.map_err(|_| not_found())?;
    let at = if q.at.is_finite() { q.at.max(0.0) } else { 0.0 };
    let job = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-ss", &format!("{at:.3}")])
        .args(input(&m.path))
        .args(["-map", "0:V:0", "-frames:v", "1", "-vf", "scale=320:-2"])
        .args(["-c:v", "mjpeg", "-q:v", "5", "-f", "image2pipe", "pipe:1"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(Duration::from_secs(20), job).await {
        Ok(Ok(out)) if !out.stdout.is_empty() => {
            let keep = if m.gaps.is_empty() {
                "private, max-age=86400"
            } else {
                "no-store"
            };
            let head = [
                (header::CONTENT_TYPE, "image/jpeg"),
                (header::CACHE_CONTROL, keep),
            ];
            Ok((head, out.stdout).into_response())
        }
        _ => Err(not_found()),
    }
}

/// The names inside a ZIP or RAR.
pub async fn contents(State(a): State<App>, Path(h): Path<String>) -> ApiResult {
    let m = find(&a, &h)?;
    let list = tokio::task::spawn_blocking(move || {
        crate::archive::list(std::io::BufReader::new(std::fs::File::open(m.path)?))
    });
    match list.await {
        Ok(Ok(l)) => ok(l),
        Ok(Err(e)) => Err(bad(e.to_string())),
        Err(e) => Err(bad(e.to_string())),
    }
}

#[derive(Deserialize)]
pub struct ZipQuery {
    /// Comma-separated.
    hashes: String,
}

/// Several files as one ZIP.
pub async fn zip(State(a): State<App>, Query(q): Query<ZipQuery>) -> ApiResult {
    let mut files = Vec::new();
    for h in q.hashes.split(',') {
        let m = find(&a, h)?;
        if !m.gaps.is_empty() {
            return Err(ApiError(StatusCode::CONFLICT, "not downloaded yet".into()));
        }
        files.push(crate::zip::File {
            path: m.path,
            name: m.name,
            size: m.size,
        });
    }
    crate::zip::unique_names(&mut files);
    Ok(zipped(files, "openmule.zip"))
}

/// The answer that sends `files` as a ZIP called `name`.
pub fn zipped(files: Vec<crate::zip::File>, name: &str) -> axum::response::Response {
    let len = crate::zip::len(&files);
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    tokio::spawn(crate::zip::write(files, tx));
    let body = stream::unfold(rx, |mut rx| async move { Some((rx.recv().await?, rx)) });
    let head = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/zip"),
        ),
        (header::CONTENT_LENGTH, HeaderValue::from(len)),
        (header::CONTENT_DISPOSITION, attachment(name)),
    ];
    (head, Body::from_stream(body)).into_response()
}

#[derive(Deserialize)]
pub struct LinkBody {
    hours: u32,
}

/// Makes a link to the file that needs no token, for up to a week.
pub async fn link(
    State(a): State<App>,
    Path(h): Path<String>,
    Json(b): Json<LinkBody>,
) -> ApiResult {
    let m = find(&a, &h)?;
    if !(1..=24 * 7).contains(&b.hours) {
        return Err(bad("a link lasts from one hour to a week"));
    }
    let until = openmule_core::util::unix_now() + b.hours * 3600;
    let token = crate::new_token();
    a.links
        .add(token.clone(), h, until)
        .map_err(|e| bad(e.to_string()))?;
    ok(json!({ "path": format!("/s/{token}/{}", percent(&m.name)), "until": until }))
}

/// A file through its link. The name in the address is only for the player's title.
pub async fn linked(
    State(a): State<App>,
    Path((token, _name)): Path<(String, String)>,
    req: Request,
) -> ApiResult {
    let h = a.links.get(&token).ok_or_else(not_found)?;
    send(find(&a, &h)?, false, req).await
}

#[derive(Deserialize)]
pub struct StreamQuery {
    /// Seconds to start from.
    #[serde(default)]
    start: f64,
    /// Which audio track.
    #[serde(default)]
    audio: u32,
    /// How to send the picture: `h264` or `hevc` if it is that already and the browser
    /// plays it (costs nothing), anything else converts it.
    #[serde(default)]
    copy: String,
}

fn ffmpeg_args(path: &FsPath, q: &StreamQuery) -> Vec<OsString> {
    let start = if q.start.is_finite() {
        q.start.max(0.0)
    } else {
        0.0
    };
    let mut v: Vec<OsString> = Vec::new();
    let mut add = |s: &str| v.extend(s.split(' ').map(OsString::from));
    // -copyts and the last three movflags keep the file's own times, so the UI can put
    // each piece where it belongs after a jump.
    add(&format!(
        "-v error -nostdin -ss {start:.3} -noaccurate_seek -copyts"
    ));
    v.extend(input(path));
    let mut add = |s: &str| v.extend(s.split(' ').map(OsString::from));
    add(&format!("-map 0:V:0? -map 0:a:{}? -sn -dn", q.audio));
    add(match q.copy.as_str() {
        "h264" => "-c:v copy",
        "hevc" => "-c:v copy -tag:v hvc1",
        // shortcut: converts on the processor; use the hardware encoder if a NAS can't keep up.
        _ => {
            "-c:v libx264 -preset veryfast -crf 23 -g 50 -pix_fmt yuv420p -vf scale=-2:trunc(min(720\\,ih)/2)*2"
        }
    });
    add("-c:a aac -ac 2 -b:a 160k");
    // One second later: the sound's lead-in would start before zero, which MP4 can't say.
    add("-output_ts_offset 1");
    add(
        "-movflags frag_keyframe+empty_moov+default_base_moof+delay_moov+frag_discont+negative_cts_offsets",
    );
    // Sound alone has no key frames to cut at.
    add("-frag_duration 1000000 -f mp4 pipe:1");
    v
}

pub async fn stream(
    State(a): State<App>,
    Path(h): Path<String>,
    Query(q): Query<StreamQuery>,
) -> ApiResult {
    let path: PathBuf = find(&a, &h)?.path;
    // A jump closes one conversion and opens another: wait for the old one to go.
    let slot = tokio::time::timeout(Duration::from_secs(5), SLOTS.acquire()).await;
    let Ok(Ok(slot)) = slot else {
        return Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "too many files are being converted at once".into(),
        ));
    };
    let mut c = Command::new("ffmpeg");
    c.args(ffmpeg_args(&path, &q));
    let body = output(c, slot)?;
    Ok(([(header::CONTENT_TYPE, "video/mp4")], body).into_response())
}

/// Runs `c` and sends what it writes. The child and its slot live in the stream: the
/// browser leaving drops both.
fn output(mut c: Command, slot: SemaphorePermit<'static>) -> Result<Body, ApiError> {
    let mut child = c
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| {
            ApiError(
                StatusCode::NOT_IMPLEMENTED,
                "ffmpeg is not installed".into(),
            )
        })?;
    let out = child.stdout.take().ok_or_else(not_found)?;
    let parts = (out, child, slot);
    Ok(Body::from_stream(stream::try_unfold(
        parts,
        |(mut out, child, slot)| async move {
            let mut buf = Vec::with_capacity(64 * 1024);
            let n = out.read_buf(&mut buf).await?;
            Ok::<_, std::io::Error>((n > 0).then(|| (Bytes::from(buf), (out, child, slot))))
        },
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_stop_at_the_first_gap() {
        let gaps = [100..200, 500..900];
        assert_eq!(up_to_gap(None, &gaps), Ok("bytes=0-99".into()));
        assert_eq!(up_to_gap(Some("bytes=0-"), &gaps), Ok("bytes=0-99".into()));
        assert_eq!(
            up_to_gap(Some("bytes=0-49"), &gaps),
            Ok("bytes=0-49".into())
        );
        assert_eq!(
            up_to_gap(Some("bytes=99-300"), &gaps),
            Ok("bytes=99-99".into())
        );
        assert_eq!(up_to_gap(Some("bytes=100-"), &gaps), Err(()));
        assert_eq!(up_to_gap(Some("bytes=199-"), &gaps), Err(()));
        assert_eq!(
            up_to_gap(Some("bytes=200-"), &gaps),
            Ok("bytes=200-499".into())
        );
        assert_eq!(
            up_to_gap(Some("bytes=900-"), &gaps),
            Ok("bytes=900-".into())
        );
        assert_eq!(
            up_to_gap(Some("bytes=950-999"), &gaps),
            Ok("bytes=950-999".into())
        );
        assert_eq!(up_to_gap(Some("bytes=-5"), &gaps), Ok("bytes=0-99".into()));
    }

    #[test]
    fn only_media_is_shown_inline() {
        assert_eq!(inline_type("a.b.MP4"), Some("video/mp4"));
        for name in ["x.html", "x.svg", "x.mp4.htm", "x.xml", "mp4", "x.js", "x."] {
            assert_eq!(inline_type(name), None, "{name}");
        }
        assert_eq!(
            attachment("a\"\r\nñ.txt"),
            "attachment; filename*=UTF-8''a%22%0D%0A%C3%B1.txt"
        );
    }

    #[test]
    fn subtitle_files_are_found_and_turned_into_webvtt() {
        let dir = std::env::temp_dir().join(format!("om-subs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in [
            "Film.mkv",
            "film.srt",
            "Film.es.SRT",
            "Film 2.mkv",
            "Films.srt",
            "Film.txt",
        ] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let found = sidecars(&dir.join("Film.mkv"));
        let names: Vec<_> = found.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Film.es.SRT", "film.srt"]);
        let _ = std::fs::remove_dir_all(dir);

        let srt = b"1\r\n00:00:01,500 --> 00:00:02,000\r\n{\\an8}Ma\xf1ana, <i>s\xed</i>\r\n";
        assert_eq!(
            to_vtt(&decode(srt)),
            "WEBVTT\n\n1\n00:00:01.500 --> 00:00:02.000\nMa\u{f1}ana, <i>s\u{ed}</i>\n"
        );
        assert_eq!(decode(b"\xff\xfeh\0i\0"), "hi");
        assert_eq!(decode("\u{feff}WEBVTT".as_bytes()), "WEBVTT");
    }

    #[test]
    fn ffmpeg_reads_only_the_file() {
        let q = StreamQuery {
            start: f64::NAN,
            audio: 1,
            copy: "-i /etc/passwd".into(),
        };
        let args = ffmpeg_args(FsPath::new("/a b/-i http:x.mkv"), &q);
        assert_eq!(args.iter().filter(|a| *a == "-i").count(), 1);
        let i = args.iter().position(|a| a == "-i").unwrap();
        assert_eq!(args[i + 1], "file:/a b/-i http:x.mkv");
        let i = args
            .iter()
            .position(|a| a == "-protocol_whitelist")
            .unwrap();
        assert_eq!(args[i + 1], "file");
        assert!(args.iter().any(|a| a == "libx264"));
    }
}
