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
use tokio::sync::Semaphore;
use tower_http::services::ServeFile;

use crate::{ApiError, ApiResult, App, hash, not_found, ok};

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
        _ => return None,
    })
}

/// `attachment` with the name in UTF-8 (RFC 6266).
fn attachment(name: &str) -> HeaderValue {
    let mut v = String::from("attachment; filename*=UTF-8''");
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            v.push(b as char);
        } else {
            v.push_str(&format!("%{b:02X}"));
        }
    }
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
    mut req: Request,
) -> ApiResult {
    let m = find(&a, &h)?;
    let kind = inline_type(&m.name).filter(|_| q.download.is_none());
    if !m.gaps.is_empty() {
        let missing = || ApiError(StatusCode::CONFLICT, "not downloaded yet".into());
        if q.download.is_some() {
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
        Ok(Err(_)) => return ok(json!({ "convert": false })),
        Err(_) => Value::Null,
    };
    let none = Vec::new();
    let all = v["streams"].as_array().unwrap_or(&none);
    let of = |kind: &'static str| all.iter().filter(move |s| s["codec_type"] == kind);
    let video = of("video").find(|s| s["disposition"]["attached_pic"] != 1);
    ok(json!({
        "convert": true,
        "format": v["format"]["format_name"],
        "duration": v["format"]["duration"].as_str().and_then(|d| d.parse::<f64>().ok()),
        "video": video.map(|s| json!({ "codec": s["codec_name"], "pixels": s["pix_fmt"] })),
        "audio": of("audio").map(|s| json!({
            "codec": s["codec_name"],
            "language": s["tags"]["language"],
            "title": s["tags"]["title"],
        })).collect::<Vec<_>>(),
    }))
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
    let mut child = Command::new("ffmpeg")
        .args(ffmpeg_args(&path, &q))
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
    // The child and its slot live in the stream: the browser leaving drops both.
    let body = stream::try_unfold((out, child, slot), |(mut out, child, slot)| async move {
        let mut buf = Vec::with_capacity(64 * 1024);
        let n = out.read_buf(&mut buf).await?;
        Ok::<_, std::io::Error>((n > 0).then(|| (Bytes::from(buf), (out, child, slot))))
    });
    Ok((
        [(header::CONTENT_TYPE, "video/mp4")],
        Body::from_stream(body),
    )
        .into_response())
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
