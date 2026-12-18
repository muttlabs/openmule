# ADR 0005 – Daemon-first engine with a REST + SSE API

## Context
aMule users love `amuled` (headless) + remote GUIs; eMule's built-in web
server is widely used too. aMule 3.1 moved to a REST API + SSE event stream
(`amuleapi`) and deprecated its old template web server.

## Decision
- The engine (`openmule-core`) is a library with a typed command/query/event
  interface. Every frontend uses it through **`openmule-api`**:
  - REST/JSON for commands and queries (`/api/v1/downloads`, `/search`, …),
    documented with OpenAPI.
  - **Server-Sent Events** (`/api/v1/events`) for live deltas (transfer
    progress, new search results, log lines). SSE over WebSocket: one-way
    push is all we need, works through reverse proxies, reconnects with
    `Last-Event-ID` for free.
- Binaries: `openmuled` (headless), desktop app (embedded engine, API on a
  loopback port with a random token, or attached to a remote daemon),
  `openmule-cli` (scripting, later).
- Security defaults: bind to `127.0.0.1`; remote access requires enabling it,
  a password (Argon2-hashed) and is served over TLS (rustls, self-signed by
  default with fingerprint shown in the UI) or behind a reverse proxy.
  CSRF-safe token auth (no cookie auth for writes from other origins),
  rate-limited login, read-only "guest" role, allow-list for folders that
  remote clients may set (lessons from aMule 3.2 security advisories).

## Consequences
One code path for local and remote; the API becomes a stable, documented
integration point (automation, home-server dashboards, mobile apps).
We do **not** implement aMule's binary EC protocol (could be added later as
a compatibility shim if there is demand).
