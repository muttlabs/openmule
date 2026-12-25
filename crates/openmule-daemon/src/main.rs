//! `openmuled`: runs the engine headless with the HTTP API and web UI.
//!
//! ```text
//! openmuled [--config FILE] [--data-dir DIR]   run the service
//! openmuled mcp [--url URL] [--token TOKEN]    MCP over stdio, proxied to a running openmuled
//! openmuled print-config                       effective settings as TOML
//! openmuled health                             exit 0 if the local service answers (container health checks)
//! ```
//! Every setting can also come from `OPENMULE_<KEY>` environment variables.

use std::path::PathBuf;

use openmule_core::{Config, Engine};

fn usage() -> ! {
    eprintln!(
        "usage: openmuled [--config FILE] [--data-dir DIR]\n       openmuled mcp [--url URL] [--token TOKEN]\n       openmuled print-config\n       openmuled health\n       openmuled --version"
    );
    std::process::exit(2)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut config: Option<PathBuf> = None;
    let mut cmd = None;
    let mut url = None;
    let mut token = None;
    let mut extra = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => config = Some(args.next().unwrap_or_else(|| usage()).into()),
            "--data-dir" => extra.push((
                "OPENMULE_DATA_DIR".into(),
                args.next().unwrap_or_else(|| usage()),
            )),
            "--url" => url = args.next(),
            "--token" => token = args.next(),
            "--version" | "-V" => {
                println!("openmuled {}", openmule_core::version_string());
                return;
            }
            "mcp" | "print-config" | "health" if cmd.is_none() => cmd = Some(a),
            _ => usage(),
        }
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let code = rt.block_on(async {
        match cmd.as_deref() {
            Some("mcp") => mcp_stdio(url, token).await,
            Some("print-config") => match Config::load_with(config.as_deref(), extra) {
                Ok(c) => {
                    print!("{}", c.to_toml());
                    0
                }
                Err(e) => {
                    eprintln!("config error: {e}");
                    2
                }
            },
            Some("health") => health(config, extra).await,
            _ => run(config, extra).await,
        }
    });
    std::process::exit(code);
}

fn init_logging() {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_env("OPENMULE_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let json = std::env::var("OPENMULE_LOG_FORMAT").is_ok_and(|v| v == "json");
    let b = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()));
    if json { b.json().init() } else { b.init() }
}

async fn run(config: Option<PathBuf>, extra: Vec<(String, String)>) -> i32 {
    init_logging();
    let mut cfg = match openmule_core::backup::load_config(config.as_deref(), extra) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("config error: {e}");
            return 2;
        }
    };
    if let Some(t) = openmule_api::ensure_token(&mut cfg) {
        tracing::warn!(
            "The API listens on {} without a token; generated one: {t}",
            cfg.api_bind
        );
        if let Err(e) = cfg.save() {
            tracing::warn!("could not save the generated token: {e}");
        }
    }
    let e = match Engine::start(cfg).await {
        Ok(e) => e,
        Err(err) => {
            tracing::error!("cannot start: {err} (is another instance using the same ports?)");
            return 1;
        }
    };
    let api = tokio::spawn(openmule_api::serve(e.clone()));
    tokio::select! {
        r = api => {
            if let Ok(Err(err)) = r {
                tracing::error!("API stopped: {err}");
                e.shutdown().await;
                return 1;
            }
        }
        _ = shutdown_signal() => tracing::info!("shutting down"),
    }
    e.shutdown().await;
    0
}

/// Calls `/healthz` on the configured API address (a wildcard bind is reached via loopback).
async fn health(config: Option<PathBuf>, extra: Vec<(String, String)>) -> i32 {
    let Ok(cfg) = Config::load_with(config.as_deref(), extra) else {
        return 2;
    };
    let addr = cfg
        .api_bind
        .replace("0.0.0.0:", "127.0.0.1:")
        .replace("[::]:", "[::1]:");
    match openmule_core::http::get(&format!("http://{addr}/healthz")).await {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("unhealthy: {e}");
            1
        }
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).expect("SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

/// MCP over stdio: one JSON-RPC message per line, forwarded to `<url>/mcp`.
async fn mcp_stdio(url: Option<String>, token: Option<String>) -> i32 {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let url = url
        .or_else(|| std::env::var("OPENMULE_URL").ok())
        .unwrap_or_else(|| "http://127.0.0.1:4680".into());
    let token = token
        .or_else(|| std::env::var("OPENMULE_API_TOKEN").ok())
        .unwrap_or_default();
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let reply = match openmule_core::http::post_json(
            &format!("{url}/mcp"),
            &token,
            line.as_bytes(),
        )
        .await
        {
            Ok(body) if body.is_empty() => continue,
            Ok(body) => body,
            Err(e) => {
                let id = serde_json::from_str::<serde_json::Value>(&line)
                    .ok()
                    .and_then(|v| v.get("id").cloned());
                let Some(id) = id else { continue };
                serde_json::json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": format!("openmuled not reachable at {url}: {e}") } })
                    .to_string()
                    .into_bytes()
            }
        };
        if out.write_all(&reply).await.is_err()
            || out.write_all(b"\n").await.is_err()
            || out.flush().await.is_err()
        {
            return 1;
        }
    }
    0
}
