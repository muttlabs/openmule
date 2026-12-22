# ADR 0004 – UI technology

## Requirements
1. Windows, Linux, macOS with one code base (project requirement).
2. Modern, attractive, themeable (light/dark), accessible, localizable.
3. Data-heavy views: virtualized tables with 100k+ rows (shared files,
   search results), live progress bars, charts.
4. **Remote control** from another computer or a phone — users run the client
   on a NAS/server (aMule's amuled + Web UI is a major reason people use it).
5. Readable for contributors; reasonable binary size and RAM.

## Options evaluated

| Option | Look & feel | Big tables / charts | Remote/web reuse | Maturity | Notes |
|---|---|---|---|---|---|
| **Tauri 2 + web SPA (Svelte/TS)** | Excellent (CSS) | Excellent (virtual lists, mature chart libs) | **Same SPA served by the daemon** | Stable (2.x) | System webview: ~10 MB app; WebKitGTK on Linux is the weakest platform |
| Dioxus 0.7 (Rust, webview desktop + WASM web) | Very good (CSS) | Good, fewer ready components | Yes (WASM build) | Pre-1.0, API churn | All-Rust; slower edit-compile loop; small component ecosystem |
| Slint | Very good, native feel | Good tables, charts DIY | No (web target is canvas/WASM, not a remote UI) | Stable 1.x | GPLv3/royalty-free license OK; would need a *second* web UI |
| Iced | Good | Weak tables, charts DIY | No | Pre-1.0 | Elm architecture, frequent breaking changes |
| egui | Utilitarian ("tool" look) | Good | Partly (WASM canvas) | Stable | Immediate mode; hard to make consumer-polished; accessibility limited |
| Native per platform (WinUI 3 / SwiftUI / GTK4) | Best native | Best | No | Stable | 3× the UI work in 3 languages; infeasible for a small team |

## Decision
**One web UI (Svelte 5 + TypeScript + Vite) that talks only to the openmule
API**, delivered two ways:
- **Desktop app**: Tauri 2 shell that embeds the engine in-process (or attaches
  to a remote `openmuled`), adds tray icon, notifications, `ed2k://`/magnet
  URL-scheme registration, auto-start and file dialogs.
- **Web/mobile remote**: the same static bundle served by `openmuled` (responsive
  layout, installable as a PWA).

Why this and not the quickest option: requirement 4 forces a browser UI to
exist anyway; making it *the* UI means one design system, one set of views,
and feature parity between local and remote use by construction. Svelte
compiles to small, fast vanilla JS (no virtual DOM), which keeps the desktop
footprint low. The Rust side stays 100% Rust; the UI layer is the only
non-Rust code and is strictly a client of a typed API (TypeScript types are
generated from Rust DTOs, e.g. with `ts-rs`/`specta`).

## Consequences
- Contributors need Node (npm) only for UI work; engine work needs Rust only.
- Linux desktop depends on WebKitGTK 4.1; we test on it in CI.
- Every UI action is an API call ⇒ the API is complete and scriptable.

## Alternatives / revisit
**Dioxus** is the runner-up: same delivery model in Rust only. If the project
ever prefers "Rust everywhere" over ecosystem maturity, the API-first architecture
makes switching cheap because no engine code depends on the UI. Re-evaluate
at milestone M3 when the UI work starts.

**Revisited in December 2026.** A native Slint UI was prototyped with the engine
built in, and measured against the Tauri app on macOS with the same data:

| Scenario | Tauri (all processes) | Slint prototype |
|---|---|---|
| 1000 downloads, at rest | 0.8 % CPU, 145 MB | 2.6 % CPU, 221 MB |
| 1000 downloads, changing | 3.4 % CPU, 172 MB | 4.9 % CPU, 223 MB |

The prototype re-read its tables every second. Fixed, it would come close to the
engine's own CPU, and its software renderer would cut memory to about 100 MB. That
saves tens of MB at most. It is not worth a second UI that lacks right-to-left
layouts and would trail the web UI. Tauri stays.
