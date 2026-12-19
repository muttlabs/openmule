# Architecture

Decisions and their rationale are in [`adr/`](adr/README.md). This document
shows how the pieces fit.

## Overview

```
                ┌───────────────────────────── openmule desktop (Tauri 2) ─┐
                │  Svelte UI  ── same bundle ──►  served by openmuled      │
                │     │ HTTP/SSE (loopback + token)                        │
┌──────────┐    │  ┌──▼──────────────┐                                     │
│ Browser /│────┼─►│  openmule-api   │  REST + SSE, auth, OpenAPI          │
│ phone    │    │  └──┬──────────────┘                                     │
└──────────┘    │     │ commands / queries / events                        │
                │  ┌──▼──────────────────────────────────────────────┐     │
                │  │ openmule-core (engine)                           │     │
                │  │  servers · Kad driver · download queue · upload  │     │
                │  │  queue & credits · shared files & hashing ·      │     │
                │  │  search · scheduler · statistics · persistence   │     │
                │  └──┬───────────────┬──────────────────┬────────────┘     │
                │     │ sans-IO       │ sans-IO          │ files            │
                │  ┌──▼─────────┐ ┌───▼───────┐ ┌────────▼─────────┐        │
                │  │ proto      │ │ kad       │ │ storage           │       │
                │  └────────────┘ └───────────┘ └──────────────────┘        │
                │  ┌──────────────────────────────────────────────────┐     │
                │  │ core net: TCP/UDP, obfuscation, throttling,      │     │
                │  │ UPnP (tokio, inside openmule-core)               │     │
                │  └──────────────────────────────────────────────────┘     │
                └──────────────────────────────────────────────────────────┘
         openmuled = the same stack without the Tauri shell (headless: VPS, NAS, Docker).
         It also serves the web UI and an MCP endpoint; the desktop app can attach to it remotely.
```

## Engine design

- **Actor-ish core**: one engine task owns mutable state (download/upload
  queues, client list, servers). Network tasks decode packets and send them
  as messages; the engine replies with actions (send packet, open
  connection, write block, emit event). This mirrors eMule's single-threaded
  logic, avoids lock soup, and keeps the protocol testable (sans-IO).
- **Workers** for CPU/disk work: hashing (MD4 + AICH in one pass), part
  verification, block writes/reads with write-back buffering.
- **Bandwidth**: global token buckets for up/down (literal caps, as in
  aMule 3.0's fix), per-slot fairness, UDP accounted separately; optional
  scheduler profiles.
- **Task-level operations**: besides low-level commands, the engine offers the
  simple operations from [ux.md](ux.md) ("add any link", "share folder",
  "diagnose download", "fix reachability", "import eMule/aMule profile"), so
  every frontend (GUI, web, CLI, MCP) gets the same simplicity.
- **Events**: every state change produces a typed event; the API turns them
  into SSE messages and keeps a small replay buffer for reconnecting UIs.

## Deployment modes

| Mode | Engine runs in | Controlled by |
|---|---|---|
| Desktop | the desktop app (embedded `openmuled` core) | its own window; optionally the web UI, API and MCP too |
| Headless server | `openmuled` (binary, systemd service or Docker image) | web UI, REST API, MCP, `openmule-cli`, or the desktop app connected remotely |

Both modes run the same engine and API code (ADR 0005, ADR 0008).

## Data & directories

| Directory | Content |
|---|---|
| config (`~/.config/openmule`, `%APPDATA%\openmule`, `~/Library/Application Support/openmule`) | `openmule.toml`, met files, `nodes.dat`, keys |
| temp | `NNN.part` + `NNN.part.met` (+ `.bak`) – eMule-compatible |
| incoming (per category) | completed files |

## Testing strategy

1. Unit tests per format/codec (round-trip + malformed input), vectors from
   upstream and aMule's `unittests/`.
2. `cargo fuzz` targets on every parser (packets, tags, met files, links).
3. Simulated network: N sans-IO peers + fake server in one process, virtual
   time — downloads, SX2, Kad lookups, corruption recovery.
4. Interop: CI job running aMule's `amuled` (container) as peer and
   `ed2k-server`/Lugdunum-compatible test server.

## Cross-platform notes

- Sockets via Tokio (IOCP / epoll / kqueue). Sparse files where supported.
- File names: UTF-8 everywhere internally; Windows long paths enabled.
- Packaging: MSI/NSIS (Windows), DMG (universal, notarized), AppImage + Flatpak
  + .deb/.rpm (Linux); `openmuled` also as static musl binary and container.
