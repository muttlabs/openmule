# Architecture

Decisions and their rationale are in [`adr/`](adr/README.md). This document
shows how the pieces fit.

## Overview

```
                ┌───────────────────────────── openmule desktop (Tauri 2) ─┐
                │  Svelte UI  ── same bundle ──►  served by openmuled      │
                │     │ HTTP/SSE (loopback + token)                        │
┌──────────┐    │  ┌──▼──────────────┐                                     │
│ Browser /│────┼─►│  openmule-api   │  REST + SSE, auth, MCP              │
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
  into SSE messages. Rates come every second, and the download and upload lists
  every 2 s while they change, so open windows don't poll them. Nothing is
  replayed: a UI that reconnects reads the current state again.

## Deployment modes

| Mode | Engine runs in | Controlled by |
|---|---|---|
| Desktop | the desktop app (embedded `openmuled` core) | its own window; optionally the web UI, API and MCP too |
| Headless server | `openmuled` (binary, systemd service or Docker image) | web UI, REST API, MCP, or the desktop app connected remotely |

Both modes run the same engine and API code (ADR 0005, ADR 0008).

## Data & directories

| Directory | Content |
|---|---|
| config (`~/.config/openmule`, `%APPDATA%\openmule`, `~/Library/Application Support/openmule`) | `openmule.toml`, met files, `nodes.dat`, keys |
| temp | `NNN.part` + `NNN.part.met` (+ `.bak`) – eMule-compatible |
| incoming (per category) | completed files |

## Testing strategy

1. Unit tests per format and codec (round-trip and malformed input), with vectors
   from upstream and aMule's `unittests/`.
2. A deterministic fuzz-style test (`crates/openmule-core/tests/robustness.rs`) feeds
   random and mutated input to every parser that reads network or disk data.
   `OPENMULE_FUZZ_ROUNDS` raises the round count for longer runs.
3. Integration tests run two engines on localhost: transfers, AICH corruption
   recovery, UDP re-asks, eMule/aMule import.
4. Interop: `scripts/interop-amule.sh` transfers files both ways with aMule's
   `amuled` in Docker.
5. UI unit tests with Vitest (`ui/`, `npm test`).

## Cross-platform notes

- Sockets via Tokio (IOCP / epoll / kqueue). Sparse files where supported.
- File names: UTF-8 everywhere internally; Windows long paths enabled.
- Packaging: NSIS and MSI (Windows), DMG for Apple silicon and Intel (macOS),
  AppImage, .deb and .rpm (Linux); `openmuled` also as static musl binaries and a
  container image. See [releasing.md](releasing.md).
