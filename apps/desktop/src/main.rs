//! openmule desktop app: the web UI in a native window, the engine running in-process.
//!
//! On start it runs the engine with the user's settings and serves the API on loopback;
//! the window loads the bundled UI and talks to that API. If another openmule (for
//! example `openmuled`) already holds the ports, the window attaches to it instead.
//! The UI's connection screen can point it at a remote openmuled as well.
//!
//! Closing the window keeps openmule running in the tray, like eMule and aMule.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::{Duration, Instant};

use openmule_core::{Config, Engine};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;

/// Passed when the system opens openmule at sign-in: it starts in the tray.
const HIDDEN: &str = "--hidden";

/// Left before a restart the user asked for. The restarted app gets the same arguments, and
/// without this one that began at sign-in would come back with no window.
fn show_mark() -> std::path::PathBuf {
    openmule_core::config::default_data_dir().join("show-window")
}

/// The engine this window controls, when it runs in-process.
struct Local(Option<Engine>);

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("OPENMULE_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .init();
    let restarted = std::fs::remove_file(show_mark()).is_ok();
    let hidden = !restarted && std::env::args().any(|a| a == HIDDEN);

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let (engine, url) = rt.block_on(start_engine());
    tauri::async_runtime::set(rt.handle().clone());
    if let Some(e) = engine.clone() {
        std::thread::spawn(move || keep_awake(&e));
    }

    tauri::Builder::default()
        // A second launch (e.g. a clicked ed2k:// link on Windows/Linux) hands its
        // arguments to this instance instead.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            for a in argv.iter().filter(|a| a.starts_with("ed2k://")) {
                add_link(app, a);
            }
            show(app);
        }))
        .plugin(tauri_plugin_autostart::Builder::new().arg(HIDDEN).build())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![install_update, restart])
        .manage(Local(engine))
        .setup(move |app| {
            #[cfg(any(windows, target_os = "linux"))]
            let _ = app.deep_link().register_all();
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for u in event.urls() {
                    add_link(&handle, u.as_str());
                }
            });
            // Links passed on the command line at first launch.
            for a in std::env::args().filter(|a| a.starts_with("ed2k://")) {
                add_link(app.handle(), &a);
            }
            let mut init = format!("window.__OPENMULE_URL__ = {:?};", url);
            if cfg!(target_os = "macos") {
                init.push_str("document.documentElement.classList.add('overlay-titlebar');");
            }
            let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("openmule")
                .inner_size(1280.0, 820.0)
                .min_inner_size(380.0, 500.0)
                .visible(!hidden)
                .initialization_script(&init)
                // Web pages (e.g. the release notes) open in the browser, not in the app;
                // so do files saved from another openmule.
                .on_navigation(|u| {
                    if u.scheme() == "https"
                        || u.path().contains("/api/v1/media/")
                        || u.path().ends_with("/api/v1/backup")
                    {
                        open_in_browser(u.as_str());
                        return false;
                    }
                    true
                });
            // macOS: no separate title bar, the window buttons float over the sidebar.
            #[cfg(target_os = "macos")]
            let win = win
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true)
                .traffic_light_position(tauri::LogicalPosition::new(18.0, 22.0));
            win.build()?;
            tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building openmule")
        .run(|app, event| {
            // A click on the Dock icon brings the closed window back.
            #[cfg(target_os = "macos")]
            if let RunEvent::Reopen { .. } = event {
                show(app);
            }
            // Save part files and unmap router ports however the app ends.
            if let RunEvent::Exit = event
                && let Some(e) = app.state::<Local>().0.clone()
            {
                tauri::async_runtime::block_on(e.shutdown());
            }
        });
}

/// Downloads the release the engine found on GitHub, checks its signature, installs it and restarts.
/// Returns `false` when there is nothing newer. The engine saves its part files first, since
/// the Windows installer closes the app by itself.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_updater::UpdaterExt;
    let engine = app.state::<Local>().0.clone();
    let mut updater = app.updater_builder();
    // The configured address only knows final releases, not test versions.
    if let Some(u) = engine.as_ref().and_then(|e| e.state().update.clone()) {
        let repo = openmule_core::update::REPO;
        let url = format!("{repo}/releases/download/v{}/latest.json", u.version);
        updater = updater
            .endpoints(vec![url.parse().map_err(|_| "bad version")?])
            .map_err(|e| e.to_string())?;
    }
    let Some(update) = updater
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(false);
    };
    tracing::info!("installing openmule {}", update.version);
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    if let Some(e) = engine {
        e.shutdown().await;
    }
    let _ = std::fs::write(show_mark(), "");
    update.install(bytes).map_err(|e| e.to_string())?;
    app.restart()
}

/// Restarts the app, to put a restored backup in place.
#[tauri::command]
async fn restart(app: AppHandle) {
    if let Some(e) = app.state::<Local>().0.clone() {
        e.shutdown().await;
    }
    let _ = std::fs::write(show_mark(), "");
    app.restart()
}

/// While the setting is on, keeps the computer from sleeping as long as files move, and two
/// minutes more; the screen may turn off. It has its own thread because Windows ties the
/// request to the thread that made it.
fn keep_awake(e: &Engine) {
    let mut awake = None;
    let mut last = None;
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let moving = {
            let t = &e.state().totals;
            t.down_rate + t.up_rate > 0
        };
        if moving {
            last = Some(Instant::now());
        }
        let wanted = e.cfg().keep_awake
            && last.is_some_and(|t: Instant| t.elapsed() < Duration::from_secs(120));
        if !wanted {
            awake = None;
        } else if awake.is_none() {
            // An error (no desktop service, say) is not tried again until the next transfer.
            awake = Some(
                keepawake::Builder::default()
                    .idle(true)
                    .reason("Transferring files")
                    .app_name("openmule")
                    .app_reverse_domain("org.openmule.desktop")
                    .create()
                    .inspect_err(|err| tracing::warn!("cannot keep the computer awake: {err}")),
            );
        }
    }
}

fn open_in_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        tracing::warn!("cannot open {url}: {e}");
    }
}

/// Starts the engine and its API on loopback. Returns the API base URL for the UI.
async fn start_engine() -> (Option<Engine>, String) {
    let mut cfg = match openmule_core::backup::load_config(None, Vec::new()) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("config error: {e}; using defaults");
            // Changing a setting now saves over the file: keep what the user had.
            let c = Config::default();
            let path = c.data_dir.join("openmule.toml");
            let _ = std::fs::copy(&path, path.with_extension("toml.bak"));
            c
        }
    };
    let configured = cfg.api_bind.clone();
    if openmule_api::ensure_token(&mut cfg).is_some() {
        let _ = cfg.save();
    }
    match Engine::start(cfg).await {
        Ok(e) => {
            // The configured address (it may be reachable remotely), else any free loopback port.
            let listener = match tokio::net::TcpListener::bind(&configured).await {
                Ok(l) => l,
                Err(_) => tokio::net::TcpListener::bind("127.0.0.1:0")
                    .await
                    .expect("loopback listener"),
            };
            let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
            tokio::spawn(openmule_api::serve_on(e.clone(), listener));
            (Some(e), format!("http://127.0.0.1:{port}"))
        }
        Err(err) => {
            // Most likely openmuled already runs with these ports: attach to it.
            tracing::warn!("engine not started ({err}); attaching to {configured}");
            let addr = configured.replace("0.0.0.0:", "127.0.0.1:");
            (None, format!("http://{addr}"))
        }
    }
}

fn add_link(app: &AppHandle, link: &str) {
    let Some(e) = app.state::<Local>().0.clone() else {
        return;
    };
    let link = link.to_owned();
    tauri::async_runtime::spawn(async move {
        match e.add_link(&link).await {
            Ok(msg) => e.log("info", msg),
            Err(err) => e.log("warn", format!("Could not add the link: {err}")),
        }
    });
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Tray menu texts in the system language (English unless it is Spanish).
fn tray_texts() -> (&'static str, &'static str) {
    match sys_locale::get_locale()
        .as_deref()
        .map(|l| &l[..l.len().min(2)])
    {
        // Same languages as the UI (ui/src/lib/locales).
        Some("ar") => ("فتح openmule", "خروج"),
        Some("de") => ("openmule öffnen", "Beenden"),
        Some("es") => ("Abrir openmule", "Salir"),
        Some("fr") => ("Ouvrir openmule", "Quitter"),
        Some("hi") => ("openmule खोलें", "बंद करें"),
        Some("id") => ("Buka openmule", "Keluar"),
        Some("it") => ("Apri openmule", "Esci"),
        Some("ja") => ("openmule を開く", "終了"),
        Some("ko") => ("openmule 열기", "종료"),
        Some("pt") => ("Abrir o openmule", "Sair"),
        Some("ru") => ("Открыть openmule", "Выход"),
        Some("tr") => ("openmule'ı aç", "Çık"),
        Some("zh") => ("打开 openmule", "退出"),
        _ => ("Open openmule", "Quit"),
    }
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let (open_text, quit_text) = tray_texts();
    let open = MenuItem::with_id(app, "open", open_text, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_text, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    // Tray marks from design/brand: a template image macOS tints to the menu bar,
    // a light mark for the (usually dark) Windows taskbar and Linux panels.
    #[cfg(target_os = "macos")]
    let icon = Image::from_bytes(include_bytes!("../icons/tray/macos-template.png"))?;
    #[cfg(windows)]
    let icon = Image::from_bytes(include_bytes!("../icons/tray/windows.ico"))?;
    #[cfg(all(unix, not(target_os = "macos")))]
    let icon = Image::from_bytes(include_bytes!("../icons/tray/linux.png"))?;
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip("openmule")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => show(app),
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            } = ev
            {
                show(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}
