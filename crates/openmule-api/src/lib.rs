//! HTTP API: REST under `/api/v1`, server-sent events at `/api/v1/events`,
//! MCP (streamable HTTP) at `/mcp`, health at `/healthz`, and the web UI at `/`.
//!
//! Auth: `Authorization: Bearer <token>` (or `?token=` for `EventSource`).
//! Without a configured token the API only accepts loopback clients.

mod archive;
mod arr;
mod links;
mod media;
mod release;
mod zip;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{ConnectInfo, Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use futures_util::stream::{self, Stream};
use openmule_core::config::{ApiToken, Scope};
use openmule_core::{Config, Engine, Network};
use openmule_proto::Md4Hash;
use openmule_proto::msg::SearchQuery;
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

type ApiResult = Result<Response, ApiError>;

pub struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

fn not_found() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "not found".into())
}

fn ok(v: impl serde::Serialize) -> ApiResult {
    Ok(Json(v).into_response())
}

fn hash(s: &str) -> Result<Md4Hash, ApiError> {
    s.parse().map_err(|_| bad("invalid hash"))
}

#[derive(Clone)]
struct App {
    e: Engine,
    links: Arc<links::Links>,
    jobs: Arc<arr::Jobs>,
}

pub fn router(e: Engine, web_dir: PathBuf) -> Router {
    let links = Arc::new(links::Links::load(e.cfg().data_dir.join("links.json")));
    let jobs = Arc::new(arr::Jobs::load(e.cfg().data_dir.join("arr.json")));
    let app = App { e, links, jobs };
    let api = Router::new()
        .route("/status", get(status))
        .route(
            "/diagnosis",
            get(|State(a): State<App>| async move { ok(a.e.diagnosis().await) }).post(
                |State(a): State<App>| async move {
                    a.e.test_connection();
                    ok(a.e.diagnosis().await)
                },
            ),
        )
        .route(
            "/stats",
            get(|State(a): State<App>| async move { ok(a.e.stats()) }),
        )
        .route(
            "/logs",
            get(|State(a): State<App>| async move { ok(a.e.logs()) }),
        )
        .route("/links", post(add_link))
        .route("/collections", post(import_collection))
        .route(
            "/import/profiles",
            get(|| async { ok(openmule_core::migrate::find_profiles()) }),
        )
        .route("/import", post(import_profile))
        .route("/collections/export", post(export_collection))
        .route("/servers", get(servers).post(add_server))
        .route("/servers/connect", post(connect))
        .route("/servers/disconnect", post(disconnect))
        .route("/servers/{addr}", axum::routing::delete(remove_server))
        .route("/searches", get(searches).post(start_search))
        .route("/searches/{id}", get(search).delete(remove_search))
        .route("/searches/{id}/more", post(search_more))
        .route(
            "/saved-searches",
            get(|State(a): State<App>| async move { ok(a.e.saved_searches()) }).post(save_search),
        )
        .route(
            "/saved-searches/{index}",
            axum::routing::delete(remove_saved_search),
        )
        .route("/downloads", get(downloads).post(add_download))
        .route("/downloads/clear-completed", post(clear_completed))
        .route("/downloads/pause-all", post(|s| all(s, false)))
        .route("/downloads/resume-all", post(|s| all(s, true)))
        .route("/downloads/{hash}", get(download).delete(cancel))
        .route(
            "/downloads/{hash}/priority",
            axum::routing::put(download_priority),
        )
        .route(
            "/downloads/{hash}/preview",
            axum::routing::put(download_preview),
        )
        .route(
            "/downloads/{hash}/category",
            axum::routing::put(download_category),
        )
        .route("/downloads/{hash}/{action}", post(download_action))
        .route("/profiles/{name}/use", post(use_profile))
        .route(
            "/library",
            get(|State(a): State<App>| async move { ok(a.e.library()) }),
        )
        .route("/media/{hash}", get(media::file))
        .route("/media/{hash}/info", get(media::info))
        .route("/media/{hash}/stream", get(media::stream))
        .route("/media/{hash}/subtitles", get(media::subtitles))
        .route("/media/{hash}/frame", get(media::frame))
        .route("/media/{hash}/contents", get(media::contents))
        .route("/media/{hash}/link", post(media::link))
        .route("/media/zip", get(media::zip))
        .route("/folders", get(folders))
        .route("/notify", post(notify))
        .route(
            "/library/{hash}/file",
            axum::routing::put(move_file).delete(delete_file),
        )
        .route("/library/rescan", post(rescan))
        .route("/library/{hash}/note", axum::routing::put(set_note))
        .route(
            "/library/{hash}/priority",
            axum::routing::put(upload_priority),
        )
        .route("/notes/{hash}", get(notes).post(find_notes))
        .route(
            "/uploads",
            get(|State(a): State<App>| async move { ok(a.e.uploads()) }),
        )
        .route(
            "/people",
            get(|State(a): State<App>| async move { ok(a.e.people()) }),
        )
        .route(
            "/people/{user}/friend",
            axum::routing::put(set_friend).delete(remove_friend),
        )
        .route("/people/{user}/messages", post(send_message))
        .route("/people/{user}/chat", post(read_chat).delete(close_chat))
        .route("/people/{user}/browse", post(browse))
        .route("/config", get(get_config).put(put_config))
        .route("/backup", get(backup))
        .route(
            "/restore",
            post(restore).layer(axum::extract::DefaultBodyLimit::max(MAX_BACKUP)),
        )
        .route("/tokens", get(list_tokens).post(create_token))
        .route("/tokens/{name}", axum::routing::delete(delete_token))
        .route("/events", get(events));
    let web = ServeDir::new(&web_dir).fallback(ServeFile::new(web_dir.join("index.html")));
    Router::new()
        .nest("/api/v1", api)
        .route(
            "/mcp",
            post(mcp).get(|| async { StatusCode::METHOD_NOT_ALLOWED }),
        )
        .route("/metrics", get(metrics))
        .layer(middleware::from_fn_with_state(app.clone(), auth))
        .route("/healthz", get(|| async { "ok" }))
        .route("/s/{token}/{name}", get(media::linked))
        // For Sonarr and Radarr; they carry their token their own way.
        .route("/torznab/api", get(arr::torznab))
        .route("/rpc", post(arr::rpc))
        .route("/rpc/{client}", post(arr::rpc))
        .fallback_service(web)
        // The web UI keeps its token in the page: no other site may frame it.
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            header::HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            header::HeaderValue::from_static("frame-ancestors 'none'"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            header::HeaderValue::from_static("nosniff"),
        ))
        // Token auth (not cookies), so any origin may call the API: the desktop
        // app and remote web UIs need this.
        .layer(CorsLayer::permissive())
        .with_state(app)
}

/// Serves until the engine shuts down.
pub async fn serve(e: Engine) -> std::io::Result<()> {
    let bind = e.cfg().api_bind.clone();
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    serve_on(e, listener).await
}

/// Serves the API on a listener the caller bound (the desktop app picks a free port).
pub async fn serve_on(e: Engine, listener: tokio::net::TcpListener) -> std::io::Result<()> {
    let web_dir = e.cfg().web_dir.clone();
    e.log(
        "info",
        format!("API listening on http://{}", listener.local_addr()?),
    );
    let mut shutdown = e.shutdown.subscribe();
    axum::serve(
        listener,
        router(e, web_dir).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = shutdown.changed().await;
    })
    .await
}

/// Generates a token when the API is reachable from other machines.
pub fn ensure_token(cfg: &mut Config) -> Option<String> {
    let loopback = cfg
        .api_bind
        .parse::<SocketAddr>()
        .is_ok_and(|a| a.ip().is_loopback())
        || cfg.api_bind.starts_with("localhost:");
    if cfg.api_token.is_empty() && !loopback {
        cfg.api_token = new_token();
        return Some(cfg.api_token.clone());
    }
    None
}

fn new_token() -> String {
    let mut b = [0u8; 24];
    getrandom_fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn getrandom_fill(b: &mut [u8]) {
    // Reuse the engine's OS-backed generator.
    for chunk in b.chunks_mut(4) {
        let r = openmule_core::util::random_u32().to_le_bytes();
        chunk.copy_from_slice(&r[..chunk.len()]);
    }
}

/// The rights a request carries: the main token (or loopback when there is
/// none) is admin; scoped tokens carry their own scope.
fn granted(cfg: &Config, presented: Option<&str>, loopback: bool) -> Option<Scope> {
    match presented {
        Some(t)
            if !cfg.api_token.is_empty() && constant_eq(t.as_bytes(), cfg.api_token.as_bytes()) =>
        {
            Some(Scope::Admin)
        }
        Some(t) => cfg
            .api_tokens
            .iter()
            .find(|s| constant_eq(t.as_bytes(), s.token.as_bytes()))
            .map(|s| s.scope)
            .or((cfg.api_token.is_empty() && loopback).then_some(Scope::Admin)),
        None => (cfg.api_token.is_empty() && loopback).then_some(Scope::Admin),
    }
}

/// The scope a request needs: settings and tokens are admin, other changes control.
fn needed(method: &axum::http::Method, path: &str) -> Scope {
    // Importing reads folders on the daemon's machine and replaces our identity.
    let admin = path.starts_with("/api/v1/tokens")
        || path.starts_with("/api/v1/import")
        || path.starts_with("/api/v1/backup")
        || path.starts_with("/api/v1/restore")
        // The whole disk's folders, the user's own files, and requests to anywhere.
        || path.starts_with("/api/v1/folders")
        || path.starts_with("/api/v1/notify")
        || (path.starts_with("/api/v1/library/") && path.ends_with("/file"))
        || (path.starts_with("/api/v1/config") && method != axum::http::Method::GET);
    // Read-only tokens are for dashboards: they see the lists, not what is in the files or
    // what people write.
    let contents = path.starts_with("/api/v1/media") || path.starts_with("/api/v1/people");
    if admin {
        Scope::Admin
    } else if contents {
        Scope::Control
    } else if method == axum::http::Method::GET || method == axum::http::Method::HEAD {
        Scope::Read
    } else {
        Scope::Control
    }
}

async fn auth(State(a): State<App>, mut req: Request, next: Next) -> Response {
    let loopback = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .is_none_or(|c| c.0.ip().is_loopback())
        && local_page(req.headers());
    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_owned);
    let query = req.uri().query().and_then(|q| {
        q.split('&')
            .find_map(|kv| kv.strip_prefix("token="))
            .map(str::to_owned)
    });
    let presented = bearer.or(query);
    let has = granted(&a.e.cfg(), presented.as_deref(), loopback);
    let want = needed(req.method(), req.uri().path());
    match has {
        Some(s) if s >= want => {
            req.extensions_mut().insert(s);
            next.run(req).await
        }
        Some(_) => ApiError(
            StatusCode::FORBIDDEN,
            "this API token is not allowed to do that".into(),
        )
        .into_response(),
        None => ApiError(
            StatusCode::UNAUTHORIZED,
            "missing or wrong API token".into(),
        )
        .into_response(),
    }
}

/// Whether a loopback request may use the token-free admin grant. A web page on any
/// other site can reach loopback through the user's browser (and DNS rebinding can
/// make it look same-origin), so the `Host` must be a loopback name and the `Origin`,
/// which browsers always send on cross-site calls, our own UI's.
fn local_page(headers: &axum::http::HeaderMap) -> bool {
    fn name(authority: &str) -> String {
        let end = if authority.starts_with('[') {
            authority.find(']').map_or(authority.len(), |i| i + 1)
        } else {
            authority.find(':').unwrap_or(authority.len())
        };
        authority[..end].to_ascii_lowercase()
    }
    let loopback_name = |n: &str| matches!(n, "localhost" | "127.0.0.1" | "[::1]");
    let header = |h| headers.get(h).map(|v| v.to_str().unwrap_or("?"));
    let host_ok = header(header::HOST).is_none_or(|h| loopback_name(&name(h)));
    let origin_ok = header(header::ORIGIN).is_none_or(|o| {
        // The desktop app's webview: tauri://localhost, or http(s)://tauri.localhost on Windows.
        o == "tauri://localhost"
            || o.strip_prefix("http://")
                .or_else(|| o.strip_prefix("https://"))
                .is_some_and(|a| loopback_name(&name(a)) || name(a) == "tauri.localhost")
    });
    host_ok && origin_ok
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ---------------------------------------------------------------- handlers

async fn status(State(a): State<App>) -> ApiResult {
    let mut v = serde_json::to_value(a.e.status()).unwrap_or_default();
    v["hashing"] = json!(a.e.hashing());
    ok(v)
}

#[derive(Deserialize)]
struct LinkBody {
    link: String,
    /// Skip the download validator ("you downloaded / cancelled this before").
    #[serde(default)]
    force: bool,
}

/// A refusal the user may override with `force`: 409, so the UI can ask.
fn refused(msg: String) -> ApiError {
    if msg == openmule_core::DOWNLOADED_BEFORE || msg == openmule_core::CANCELLED_BEFORE {
        ApiError(StatusCode::CONFLICT, msg)
    } else {
        bad(msg)
    }
}

async fn add_link(State(a): State<App>, Json(b): Json<LinkBody>) -> ApiResult {
    let msg = a.e.add_link_as(&b.link, b.force).await.map_err(refused)?;
    ok(json!({ "message": msg }))
}

#[derive(Deserialize)]
struct ImportBody {
    /// The collection file, base64.
    data: String,
}

async fn import_collection(State(a): State<App>, Json(b): Json<ImportBody>) -> ApiResult {
    let data = openmule_core::util::from_base64(&b.data).map_err(bad)?;
    let (name, added, skipped) = a.e.import_collection(&data).await.map_err(bad)?;
    ok(json!({ "name": name, "added": added, "skipped": skipped }))
}

#[derive(Deserialize)]
struct ProfileBody {
    path: PathBuf,
    #[serde(flatten)]
    opts: openmule_core::migrate::ImportOptions,
}

/// Imports an eMule/aMule profile folder (see `/import/profiles`).
async fn import_profile(State(a): State<App>, Json(b): Json<ProfileBody>) -> ApiResult {
    ok(a.e.import_profile(&b.path, b.opts).await.map_err(bad)?)
}

#[derive(Deserialize)]
struct ExportBody {
    #[serde(default)]
    name: String,
    /// Shared files to include; empty = all.
    #[serde(default)]
    hashes: Vec<String>,
}

/// `{"file_name", "data"}`: an `.emulecollection` file, base64.
async fn export_collection(State(a): State<App>, Json(b): Json<ExportBody>) -> ApiResult {
    let hashes = b
        .hashes
        .iter()
        .map(|h| hash(h))
        .collect::<Result<Vec<_>, _>>()?;
    let name = if b.name.trim().is_empty() {
        "openmule"
    } else {
        b.name.trim()
    };
    let data = a.e.export_collection(name, &hashes).map_err(bad)?;
    ok(json!({
        "file_name": format!("{name}.emulecollection"),
        "data": openmule_core::util::to_base64(&data),
    }))
}

#[derive(Deserialize)]
struct NoteBody {
    #[serde(default)]
    rating: u8,
    #[serde(default)]
    comment: String,
}

async fn set_note(
    State(a): State<App>,
    Path(h): Path<String>,
    Json(b): Json<NoteBody>,
) -> ApiResult {
    a.e.set_note(&hash(&h)?, b.rating, &b.comment)
        .map_err(bad)?;
    ok(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct PriorityBody {
    priority: openmule_core::Priority,
}

/// `{"priority": "low" | "normal" | "high" | "auto"}`.
async fn download_priority(
    State(a): State<App>,
    Path(h): Path<String>,
    Json(b): Json<PriorityBody>,
) -> ApiResult {
    a.e.set_download_priority(&hash(&h)?, b.priority)
        .map_err(bad)?;
    ok(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct PreviewBody {
    preview: bool,
}

/// `{"preview": true}`: first and last parts first, then the file in order.
async fn download_preview(
    State(a): State<App>,
    Path(h): Path<String>,
    Json(b): Json<PreviewBody>,
) -> ApiResult {
    a.e.set_preview(&hash(&h)?, b.preview).map_err(bad)?;
    ok(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct CategoryBody {
    category: String,
}

/// Switch to a connection profile from the config (Control scope, like any limit toggle).
async fn use_profile(State(a): State<App>, Path(name): Path<String>) -> ApiResult {
    a.e.use_profile(&name).map_err(bad)?;
    ok(json!({ "ok": true }))
}

/// `{"category": "Movies"}` ("" = none); categories are edited in the config.
async fn download_category(
    State(a): State<App>,
    Path(h): Path<String>,
    Json(b): Json<CategoryBody>,
) -> ApiResult {
    a.e.set_category(&hash(&h)?, &b.category).map_err(bad)?;
    ok(json!({ "ok": true }))
}

/// Upload priority: also `very_low` and `very_high` ("release").
async fn upload_priority(
    State(a): State<App>,
    Path(h): Path<String>,
    Json(b): Json<PriorityBody>,
) -> ApiResult {
    a.e.set_upload_priority(&hash(&h)?, b.priority)
        .map_err(bad)?;
    ok(json!({ "ok": true }))
}

async fn notes(State(a): State<App>, Path(h): Path<String>) -> ApiResult {
    ok(a.e.notes(&hash(&h)?))
}

/// Starts a Kad lookup for the file's comments; poll GET for the results.
async fn find_notes(State(a): State<App>, Path(h): Path<String>) -> ApiResult {
    if a.e.find_notes(&hash(&h)?) {
        ok(json!({ "ok": true }))
    } else {
        Err(not_found())
    }
}

#[derive(Deserialize)]
struct FriendBody {
    nick: Option<String>,
    /// `ip:port`, for somebody openmule has not met.
    address: Option<String>,
    slot: Option<bool>,
}

async fn set_friend(
    State(a): State<App>,
    Path(u): Path<String>,
    Json(b): Json<FriendBody>,
) -> ApiResult {
    a.e.set_friend(hash(&u)?, b.nick.as_deref(), b.address.as_deref(), b.slot)
        .map_err(bad)?;
    ok(json!({ "ok": true }))
}

async fn remove_friend(State(a): State<App>, Path(u): Path<String>) -> ApiResult {
    if a.e.remove_friend(&hash(&u)?) {
        ok(json!({ "ok": true }))
    } else {
        Err(not_found())
    }
}

#[derive(Deserialize)]
struct MessageBody {
    text: String,
}

async fn send_message(
    State(a): State<App>,
    Path(u): Path<String>,
    Json(b): Json<MessageBody>,
) -> ApiResult {
    a.e.send_message(hash(&u)?, &b.text).map_err(bad)?;
    ok(json!({ "ok": true }))
}

/// The conversation was read.
async fn read_chat(State(a): State<App>, Path(u): Path<String>) -> ApiResult {
    a.e.read_chat(&hash(&u)?);
    ok(json!({ "ok": true }))
}

async fn close_chat(State(a): State<App>, Path(u): Path<String>) -> ApiResult {
    if a.e.close_chat(&hash(&u)?) {
        ok(json!({ "ok": true }))
    } else {
        Err(not_found())
    }
}

/// `{"id"}`: a search whose results are the files this user shares.
async fn browse(State(a): State<App>, Path(u): Path<String>) -> ApiResult {
    ok(json!({ "id": a.e.browse(hash(&u)?).map_err(bad)? }))
}

async fn servers(State(a): State<App>) -> ApiResult {
    ok(a.e.servers())
}

#[derive(Deserialize)]
struct ServerBody {
    address: Option<String>,
    name: Option<String>,
    /// A server.met URL to import.
    url: Option<String>,
}

async fn add_server(State(a): State<App>, Json(b): Json<ServerBody>) -> ApiResult {
    if let Some(url) = b.url {
        let n = a.e.import_server_met(&url).await.map_err(bad)?;
        return ok(json!({ "added": n }));
    }
    let addr: std::net::SocketAddrV4 = b
        .address
        .as_deref()
        .unwrap_or("")
        .parse()
        .map_err(|_| bad("address must be ip:port"))?;
    let added = a.e.add_server(*addr.ip(), addr.port(), b.name.as_deref());
    a.e.save_servers();
    ok(json!({ "added": u32::from(added) }))
}

async fn remove_server(State(a): State<App>, Path(addr): Path<String>) -> ApiResult {
    let addr = addr.parse().map_err(|_| bad("address must be ip:port"))?;
    if !a.e.remove_server(addr) {
        return Err(not_found());
    }
    a.e.save_servers();
    ok(json!({ "ok": true }))
}

#[derive(Deserialize, Default)]
struct ConnectBody {
    address: Option<String>,
}

async fn connect(State(a): State<App>, body: Option<Json<ConnectBody>>) -> ApiResult {
    let addr = body
        .and_then(|b| b.0.address)
        .map(|s| s.parse().map_err(|_| bad("address must be ip:port")))
        .transpose()?;
    a.e.connect_server(addr);
    ok(json!({ "ok": true }))
}

async fn disconnect(State(a): State<App>) -> ApiResult {
    a.e.disconnect_server();
    ok(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct SearchBody {
    text: String,
    #[serde(rename = "type")]
    file_type: Option<String>,
    min_size: Option<u64>,
    max_size: Option<u64>,
    extension: Option<String>,
    min_sources: Option<u32>,
    #[serde(default)]
    network: Network,
}

async fn start_search(State(a): State<App>, Json(b): Json<SearchBody>) -> ApiResult {
    let q = SearchQuery {
        text: b.text,
        file_type: b.file_type.filter(|s| !s.is_empty()),
        min_size: b.min_size,
        max_size: b.max_size,
        extension: b.extension.filter(|s| !s.is_empty()),
        min_sources: b.min_sources,
    };
    let id = a.e.start_search(q, b.network).map_err(bad)?;
    ok(json!({ "id": id }))
}

async fn save_search(
    State(a): State<App>,
    Json(b): Json<openmule_core::config::SavedSearch>,
) -> ApiResult {
    a.e.add_saved_search(b).map_err(bad)?;
    ok(a.e.saved_searches())
}

async fn remove_saved_search(State(a): State<App>, Path(index): Path<usize>) -> ApiResult {
    a.e.remove_saved_search(index).map_err(bad)?;
    ok(a.e.saved_searches())
}

/// Prometheus text format, for dashboards (see `docker/grafana-dashboard.json`).
async fn metrics(State(a): State<App>) -> Response {
    use std::fmt::Write;
    let s = a.e.status();
    let up = a.e.uploads();
    let all = a.e.state().totals.all();
    let mut by_status = std::collections::BTreeMap::<String, usize>::new();
    for d in a.e.downloads() {
        let k = serde_json::to_value(d.status)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        *by_status.entry(k).or_default() += 1;
    }
    let mut out = String::new();
    let mut m = |name: &str, kind: &str, help: &str, samples: &[(&str, f64)]| {
        let _ = writeln!(
            out,
            "# HELP openmule_{name} {help}\n# TYPE openmule_{name} {kind}"
        );
        for (labels, v) in samples {
            let _ = writeln!(out, "openmule_{name}{labels} {v}");
        }
    };
    let b = |x: bool| f64::from(u8::from(x));
    let version = format!("{{version=\"{}\"}}", s.version);
    m(
        "info",
        "gauge",
        "Version of the running openmule.",
        &[(&version, 1.0)],
    );
    m(
        "download_rate_bytes",
        "gauge",
        "Current download speed in bytes per second.",
        &[("", s.download_rate as f64)],
    );
    m(
        "upload_rate_bytes",
        "gauge",
        "Current upload speed in bytes per second.",
        &[("", s.upload_rate as f64)],
    );
    m(
        "downloaded_bytes_total",
        "counter",
        "Bytes downloaded, all time.",
        &[("", all.downloaded as f64)],
    );
    m(
        "uploaded_bytes_total",
        "counter",
        "Bytes uploaded, all time.",
        &[("", all.uploaded as f64)],
    );
    m(
        "connections",
        "gauge",
        "Open peer connections.",
        &[("", s.connections as f64)],
    );
    m(
        "shared_files",
        "gauge",
        "Files shared.",
        &[("", s.shared_files as f64)],
    );
    let labels: Vec<String> = by_status
        .keys()
        .map(|k| format!("{{status=\"{k}\"}}"))
        .collect();
    let samples: Vec<(&str, f64)> = labels
        .iter()
        .zip(by_status.values())
        .map(|(l, n)| (l.as_str(), *n as f64))
        .collect();
    m("downloads", "gauge", "Downloads by status.", &samples);
    m(
        "uploads_active",
        "gauge",
        "Peers being uploaded to.",
        &[("", up.active.len() as f64)],
    );
    m(
        "uploads_waiting",
        "gauge",
        "Peers in the upload queue.",
        &[("", up.waiting.len() as f64)],
    );
    m(
        "server_connected",
        "gauge",
        "Connected to an eD2K server.",
        &[("", b(s.server.is_some()))],
    );
    m(
        "server_high_id",
        "gauge",
        "The server gave us a High ID (reachable).",
        &[("", b(s.server.as_ref().is_some_and(|x| x.high_id)))],
    );
    m(
        "server_users",
        "gauge",
        "Users on the connected server.",
        &[("", s.server.as_ref().map_or(0.0, |x| f64::from(x.users)))],
    );
    m(
        "kad_connected",
        "gauge",
        "Connected to Kad.",
        &[("", b(s.kad.connected))],
    );
    m(
        "kad_firewalled",
        "gauge",
        "Kad nodes cannot reach us directly.",
        &[("", b(s.kad.firewalled))],
    );
    m(
        "kad_contacts",
        "gauge",
        "Contacts in the Kad routing table.",
        &[("", s.kad.contacts as f64)],
    );
    m(
        "issues",
        "gauge",
        "Problems the status page reports.",
        &[("", s.issues.len() as f64)],
    );
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], out).into_response()
}

async fn searches(State(a): State<App>) -> ApiResult {
    let v: Vec<Value> =
        a.e.searches()
            .into_iter()
            .map(|(id, text, n)| json!({ "id": id, "text": text, "results": n }))
            .collect();
    ok(v)
}

async fn search(State(a): State<App>, Path(id): Path<u32>) -> ApiResult {
    ok(a.e.search(id).ok_or_else(not_found)?)
}

async fn remove_search(State(a): State<App>, Path(id): Path<u32>) -> ApiResult {
    if a.e.remove_search(id) {
        ok(json!({ "ok": true }))
    } else {
        Err(not_found())
    }
}

async fn search_more(State(a): State<App>, Path(id): Path<u32>) -> ApiResult {
    a.e.search_more(id);
    ok(json!({ "ok": true }))
}

async fn downloads(State(a): State<App>) -> ApiResult {
    ok(a.e.downloads())
}

#[derive(Deserialize)]
struct DownloadBody {
    link: Option<String>,
    search_id: Option<u32>,
    hash: Option<String>,
    #[serde(default)]
    force: bool,
}

async fn add_download(State(a): State<App>, Json(b): Json<DownloadBody>) -> ApiResult {
    if let Some(link) = b.link {
        let msg = a.e.add_link_as(&link, b.force).await.map_err(refused)?;
        return ok(json!({ "message": msg }));
    }
    let (Some(sid), Some(h)) = (b.search_id, b.hash) else {
        return Err(bad("give a link, or search_id and hash"));
    };
    let h =
        a.e.download_result_as(sid, hash(&h)?, b.force)
            .map_err(refused)?;
    ok(json!({ "hash": h.to_string() }))
}

async fn download(State(a): State<App>, Path(h): Path<String>) -> ApiResult {
    let (d, sources) = a.e.download(&hash(&h)?).ok_or_else(not_found)?;
    let mut v = serde_json::to_value(d).unwrap_or_default();
    v["source_list"] = serde_json::to_value(sources).unwrap_or_default();
    ok(v)
}

async fn cancel(State(a): State<App>, Path(h): Path<String>) -> ApiResult {
    if a.e.cancel(&hash(&h)?) {
        ok(json!({ "ok": true }))
    } else {
        Err(not_found())
    }
}

async fn download_action(
    State(a): State<App>,
    Path((h, action)): Path<(String, String)>,
) -> ApiResult {
    let h = hash(&h)?;
    let done = match action.as_str() {
        "pause" => a.e.pause(&h),
        "resume" => a.e.resume(&h),
        _ => return Err(bad("action must be pause or resume")),
    };
    if done {
        ok(json!({ "ok": true }))
    } else {
        Err(bad("not possible in the current state"))
    }
}

/// Pauses or resumes every download.
async fn all(State(a): State<App>, resume: bool) -> ApiResult {
    let n =
        a.e.downloads()
            .iter()
            .filter(|d| {
                if resume {
                    a.e.resume(&d.hash)
                } else {
                    a.e.pause(&d.hash)
                }
            })
            .count();
    ok(json!({ "changed": n }))
}

async fn clear_completed(State(a): State<App>) -> ApiResult {
    ok(json!({ "removed": a.e.clear_completed() }))
}

async fn rescan(State(a): State<App>) -> ApiResult {
    tokio::spawn(a.e.clone().rescan());
    ok(json!({ "ok": true }))
}

/// `socks5://user:password@host` without the user and password.
fn without_login(url: &str) -> String {
    match (url.find("://"), url.rfind('@')) {
        (Some(i), Some(j)) if i < j => format!("{}{}", &url[..i + 3], &url[j + 1..]),
        (None, Some(j)) => url[j + 1..].to_owned(),
        _ => url.to_owned(),
    }
}

async fn get_config(State(a): State<App>, Extension(scope): Extension<Scope>) -> ApiResult {
    let mut c = a.e.cfg().clone();
    c.api_token = String::new(); // never echo secrets
    c.api_tokens.clear(); // listed (without values) at /tokens
    if scope != Scope::Admin {
        c.proxy = without_login(&c.proxy);
        // Its address and token let anyone write there.
        c.notify = openmule_core::notify::Target {
            kind: c.notify.kind,
            ..Default::default()
        };
    }
    ok(c)
}

async fn put_config(State(a): State<App>, Json(mut c): Json<Config>) -> ApiResult {
    if c.api_token.is_empty() {
        c.api_token = a.e.cfg().api_token.clone();
    }
    // Tokens are managed at /tokens only.
    c.api_tokens = a.e.cfg().api_tokens.clone();
    // Likewise at /saved-searches: a settings page opened earlier must not undo those
    // saved since.
    c.saved_searches = a.e.cfg().saved_searches.clone();
    let restart = a.e.update_config(c).map_err(|e| bad(e.to_string()))?;
    ok(json!({ "restart_required": restart }))
}

const MAX_BACKUP: usize = 256 << 20;

/// Identity, credits and settings as a ZIP (see [`openmule_core::backup`]).
async fn backup(State(a): State<App>) -> ApiResult {
    let e = a.e.clone();
    let files = tokio::task::spawn_blocking(move || {
        e.prepare_backup()?;
        let dir = e.cfg().data_dir.clone();
        let files = openmule_core::backup::FILES.into_iter().filter_map(|name| {
            let path = dir.join(name);
            let size = path.metadata().ok()?.len();
            let name = name.to_owned();
            Some(zip::File { path, name, size })
        });
        Ok::<_, std::io::Error>(files.collect())
    });
    let files = files.await.map_err(|e| bad(e.to_string()))?;
    let files = files.map_err(|e| bad(e.to_string()))?;
    Ok(media::zipped(files, "openmule-backup.zip"))
}

/// Takes a backup's ZIP; it is put in place at the next start.
async fn restore(State(a): State<App>, body: axum::body::Bytes) -> ApiResult {
    let done = tokio::task::spawn_blocking(move || {
        let files = archive::unzip(&body, MAX_BACKUP as u64)
            .map_err(|_| "this is not an openmule backup".to_owned())?;
        a.e.stage_restore(files)
    });
    done.await.map_err(|e| bad(e.to_string()))?.map_err(bad)?;
    ok(json!({ "restart_required": true }))
}

/// Sends a test message to the target in the body, before it is saved.
async fn notify(State(a): State<App>, Json(t): Json<openmule_core::notify::Target>) -> ApiResult {
    a.e.notify(&t, "test", "👋 openmule").await.map_err(bad)?;
    ok(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct FolderQuery {
    path: Option<PathBuf>,
}

/// The folders inside `path` (the finished downloads' by default), to choose one on the
/// machine openmule runs on. An empty path lists Windows' drives.
async fn folders(State(a): State<App>, Query(q): Query<FolderQuery>) -> ApiResult {
    let path = q.path.unwrap_or_else(|| a.e.cfg().incoming_dir.clone());
    let list = tokio::task::spawn_blocking(move || {
        if path.as_os_str().is_empty() {
            let drives = ('A'..='Z').map(|c| format!("{c}:\\"));
            let drives = drives.filter(|d| cfg!(windows) && std::path::Path::new(d).exists());
            return Ok(json!({ "path": "", "up": null, "folders": drives.collect::<Vec<_>>() }));
        }
        let path = std::path::absolute(path)?;
        let mut names: Vec<String> = std::fs::read_dir(&path)?
            .flatten()
            .filter(|e| e.path().is_dir()) // also through a link
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.starts_with('.'))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        let folders: Vec<_> = names.iter().map(|n| path.join(n)).collect();
        let up = match path.parent() {
            None if cfg!(windows) => Some(std::path::Path::new("")),
            up => up,
        };
        Ok::<_, std::io::Error>(json!({ "path": path, "up": up, "folders": folders }))
    });
    match list.await {
        Ok(Ok(v)) => ok(v),
        Ok(Err(e)) => Err(bad(e.to_string())),
        Err(e) => Err(bad(e.to_string())),
    }
}

#[derive(Deserialize)]
struct MoveBody {
    name: Option<String>,
    folder: Option<PathBuf>,
}

/// Renames a shared file (`name`), moves it to another shared folder (`folder`), or both.
async fn move_file(
    State(a): State<App>,
    Path(h): Path<String>,
    Json(b): Json<MoveBody>,
) -> ApiResult {
    let h = hash(&h)?;
    on_disk(move || a.e.move_shared(&h, b.name.as_deref(), b.folder.as_deref())).await
}

/// Deletes a shared file from the disk.
async fn delete_file(State(a): State<App>, Path(h): Path<String>) -> ApiResult {
    let h = hash(&h)?;
    on_disk(move || a.e.delete_file(&h)).await
}

async fn on_disk(f: impl FnOnce() -> Result<(), String> + Send + 'static) -> ApiResult {
    let done = tokio::task::spawn_blocking(f).await;
    done.map_err(|e| bad(e.to_string()))?.map_err(bad)?;
    ok(json!({ "ok": true }))
}

async fn list_tokens(State(a): State<App>) -> ApiResult {
    let v: Vec<_> = a
        .e
        .cfg()
        .api_tokens
        .iter()
        .map(|t| json!({ "name": t.name, "scope": t.scope, "hint": t.token.chars().take(4).collect::<String>() }))
        .collect();
    ok(v)
}

#[derive(Deserialize)]
struct TokenBody {
    name: String,
    scope: Scope,
}

/// Creates a scoped token; its value is shown only in this answer.
async fn create_token(State(a): State<App>, Json(b): Json<TokenBody>) -> ApiResult {
    let name = b.name.trim().to_owned();
    if name.is_empty() {
        return Err(bad("the token needs a name"));
    }
    let token = new_token();
    {
        let mut c = a.e.cfg();
        if c.api_tokens.iter().any(|t| t.name == name) {
            return Err(bad("a token with that name exists"));
        }
        c.api_tokens.push(ApiToken {
            name: name.clone(),
            token: token.clone(),
            scope: b.scope,
        });
        c.save().map_err(|e| bad(e.to_string()))?;
    }
    ok(json!({ "name": name, "scope": b.scope, "token": token }))
}

async fn delete_token(State(a): State<App>, Path(name): Path<String>) -> ApiResult {
    let mut c = a.e.cfg();
    let n = c.api_tokens.len();
    c.api_tokens.retain(|t| t.name != name);
    if c.api_tokens.len() == n {
        return Err(not_found());
    }
    c.save().map_err(|e| bad(e.to_string()))?;
    ok(json!({ "ok": true }))
}

async fn events(State(a): State<App>) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    let rx = a.e.subscribe();
    let s = stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let data = serde_json::to_string(&ev).unwrap_or_default();
                    return Some((Ok(SseEvent::default().data(data)), rx));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return None,
            }
        }
    });
    Sse::new(s).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

async fn mcp(
    State(a): State<App>,
    Extension(scope): Extension<Scope>,
    Json(msg): Json<Value>,
) -> Response {
    let admin = scope == Scope::Admin;
    // Batches are allowed by JSON-RPC; MCP clients send single messages.
    let reply = if let Value::Array(items) = msg {
        let mut out = Vec::new();
        for m in items {
            out.extend(openmule_mcp::handle(&a.e, m, admin).await);
        }
        (!out.is_empty()).then_some(Value::Array(out))
    } else {
        openmule_mcp::handle(&a.e, msg, admin).await
    };
    match reply {
        Some(v) => Json(v).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Method;

    #[test]
    fn scopes_gate_requests() {
        let mut c = Config {
            api_token: "main".into(),
            ..Config::default()
        };
        c.api_tokens.push(ApiToken {
            name: "dash".into(),
            token: "ro".into(),
            scope: Scope::Read,
        });
        assert_eq!(granted(&c, Some("main"), false), Some(Scope::Admin));
        assert_eq!(granted(&c, Some("ro"), false), Some(Scope::Read));
        assert_eq!(granted(&c, Some("nope"), true), None);
        assert_eq!(granted(&c, None, true), None);
        assert_eq!(needed(&Method::GET, "/api/v1/downloads"), Scope::Read);
        assert_eq!(needed(&Method::POST, "/api/v1/links"), Scope::Control);
        assert_eq!(needed(&Method::POST, "/mcp"), Scope::Control);
        assert_eq!(needed(&Method::GET, "/api/v1/config"), Scope::Read);
        assert_eq!(needed(&Method::PUT, "/api/v1/config"), Scope::Admin);
        assert_eq!(needed(&Method::GET, "/api/v1/tokens"), Scope::Admin);
        assert_eq!(needed(&Method::GET, "/api/v1/media/00"), Scope::Control);
        assert_eq!(needed(&Method::GET, "/api/v1/media/zip"), Scope::Control);
        assert_eq!(needed(&Method::GET, "/api/v1/people"), Scope::Control);
        for path in [
            "/api/v1/folders",
            "/api/v1/library/00/file",
            "/api/v1/notify",
            "/api/v1/backup",
            "/api/v1/restore",
        ] {
            assert_eq!(needed(&Method::DELETE, path), Scope::Admin);
            assert_eq!(needed(&Method::GET, path), Scope::Admin);
        }
        assert_eq!(
            needed(&Method::PUT, "/api/v1/library/00/note"),
            Scope::Control
        );
        assert_eq!(
            needed(&Method::GET, "/api/v1/import/profiles"),
            Scope::Admin
        );
        // Without a main token, loopback is admin and scoped tokens still work.
        c.api_token.clear();
        assert_eq!(granted(&c, None, true), Some(Scope::Admin));
        assert_eq!(granted(&c, None, false), None);
        assert_eq!(granted(&c, Some("ro"), false), Some(Scope::Read));
    }

    #[test]
    fn proxy_login_is_removed() {
        assert_eq!(without_login("socks5://u:p@x@host:1"), "socks5://host:1");
        assert_eq!(without_login("http://host:1"), "http://host:1");
        assert_eq!(without_login("u:p@host:1"), "host:1");
        assert_eq!(without_login(""), "");
    }

    #[test]
    fn token_only_for_remote_binds() {
        let mut c = Config {
            api_bind: "127.0.0.1:4711".into(),
            ..Config::default()
        };
        assert_eq!(ensure_token(&mut c), None);
        c.api_bind = "localhost:4711".into();
        assert_eq!(ensure_token(&mut c), None);
        c.api_bind = "0.0.0.0:4711".into();
        let t = ensure_token(&mut c).expect("remote bind gets a token");
        assert_eq!(t.len(), 48);
        assert!(t.bytes().all(|b| b.is_ascii_hexdigit()));
        // An existing token is kept.
        assert_eq!(ensure_token(&mut c), None);
        assert_eq!(c.api_token, t);
    }

    #[test]
    fn only_local_pages_get_the_loopback_grant() {
        use axum::http::{HeaderMap, HeaderValue};
        let h = |host: Option<&'static str>, origin: Option<&'static str>| {
            let mut m = HeaderMap::new();
            if let Some(v) = host {
                m.insert(header::HOST, HeaderValue::from_static(v));
            }
            if let Some(v) = origin {
                m.insert(header::ORIGIN, HeaderValue::from_static(v));
            }
            local_page(&m)
        };
        // curl, scripts and MCP clients send no Origin.
        assert!(h(None, None));
        assert!(h(Some("127.0.0.1:4680"), None));
        assert!(h(Some("[::1]:4680"), Some("http://[::1]:4680")));
        assert!(h(Some("LOCALHOST:4680"), Some("http://localhost:5173")));
        assert!(h(Some("127.0.0.1:4680"), Some("tauri://localhost")));
        assert!(h(Some("127.0.0.1:4680"), Some("http://tauri.localhost")));
        // Another site in the user's browser, and DNS rebinding.
        assert!(!h(Some("127.0.0.1:4680"), Some("https://evil.example")));
        assert!(!h(
            Some("127.0.0.1:4680"),
            Some("http://localhost.evil.example")
        ));
        assert!(!h(Some("127.0.0.1:4680"), Some("null")));
        assert!(!h(
            Some("evil.example:4680"),
            Some("http://evil.example:4680")
        ));
        assert!(!h(Some("evil.example:4680"), None));
    }

    #[test]
    fn constant_eq_compares_whole_values() {
        assert!(constant_eq(b"abc", b"abc"));
        assert!(!constant_eq(b"abc", b"abd"));
        assert!(!constant_eq(b"abc", b"ab"));
        assert!(constant_eq(b"", b""));
    }

    #[test]
    fn hashes_parse_or_fail_as_bad_request() {
        assert!(hash("31d6cfe0d16ae931b73c59d7e0c089c0").is_ok());
        assert!(matches!(
            hash("zz"),
            Err(ApiError(StatusCode::BAD_REQUEST, _))
        ));
    }
}
