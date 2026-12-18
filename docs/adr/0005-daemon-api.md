# ADR 0005 – Headless-first engine with a REST + SSE API

## Context
Many users run eD2K clients on VPSes and home servers (NAS, mini PCs), where
there is no display. aMule users rely on `amuled` and remote GUIs, and eMule's
built-in web server is widely used. aMule 3.1 moved to a REST API with an SSE
event stream (`amuleapi`). openmule must run **headless as a first-class mode,
not an afterthought**, and be controllable from:

1. its REST API (scripts, home automation, dashboards),
2. an **MCP server** (AI assistants/agents),
3. the web UI (browser, phone),
4. the desktop GUI connected to a **remote** instance,

and be easy to deploy with **Docker**.

## Decision
- The engine (`openmule-core`) is a library with no UI dependency. It exposes
  typed commands, queries and events. **`openmuled`** is the canonical way to
  run it: one headless binary that hosts the engine, the API, the web UI
  bundle and the MCP endpoint. The desktop app is *a client*: it either
  starts an embedded engine (same code as `openmuled`) or connects to a remote
  `openmuled` (saved connection profiles). There is no feature that only
  works in-process.
- **`openmule-api`** is the single control surface:
  - REST/JSON for commands and queries (`/api/v1/downloads`, `/search`, …),
    documented with OpenAPI generated from the Rust types.
  - **Server-Sent Events** (`/api/v1/events`) for live updates, such as
    transfer progress, search results and log lines. SSE is used instead of
    WebSockets because one-way push is enough, it passes through reverse
    proxies, and it reconnects with `Last-Event-ID` for free.
  - Health and metrics: `/healthz`, `/readyz`, optional Prometheus `/metrics`.
- **MCP** (`openmule-mcp`) is a thin adapter over the same command/query
  layer, never a second implementation:
  - Streamable-HTTP transport at `/mcp` on `openmuled`.
  - A stdio mode (`openmuled mcp --connect <url>`) for local agent hosts.
  - Its tools mirror the API: search, add link, pause/resume, list
    transfers, stats, and so on.
  - It uses API tokens with **scopes** (`read`, `control`, `admin`), so an
    assistant can be given read-only access.
- Security defaults:
  - Bind the API to `127.0.0.1`. Remote access requires enabling it, a
    password (Argon2) or API tokens, and TLS (rustls, self-signed by default
    with the fingerprint shown in the UI) or a reverse proxy.
  - Token-based authentication for writes. Cookie-authenticated writes from
    other origins are refused.
  - Rate-limited login, and a read-only role.
  - An allow-list of folders that remote clients may set (lessons from the
    aMule 3.2 security advisories).
- Headless operation rules (they also make Docker deployment trivial):
  - Configuration comes from `openmule.toml`, overridable with
    `OPENMULE_*` environment variables and CLI flags. The first run works
    with no config file: it generates the API token and logs it once.
  - The config, temp and incoming directories are separately configurable,
    so they can be separate volumes.
  - Logs go to stdout/stderr, human-readable or JSON (`--log-format json`).
  - SIGTERM/SIGINT trigger a graceful shutdown that flushes buffers and
    `part.met` files within a bounded time.
  - It never requires a TTY, a GUI library, a system tray or D-Bus.

## Consequences
- Local and remote use follow one code path; the API becomes a stable,
  documented integration point.
- The engine and API crates must never depend on Tauri or webview crates.
  CI builds `openmuled` alone to enforce this.
- We do **not** implement aMule's binary EC protocol (possible later as a
  compatibility shim if there is demand).
- See [ADR 0008](0008-container-deployment.md) for Docker images.
