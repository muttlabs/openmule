# ADR 0002 – Rust 2024 + Tokio

## Context
The engine juggles thousands of TCP connections, two UDP sockets, timers
(re-asks every 29 min, publish cycles), disk I/O and an HTTP API.

## Decision
- Rust edition 2024, MSRV = latest stable minus two releases (currently 1.90
  floor), `unsafe_code = "forbid"` workspace-wide.
- **Tokio** (multi-threaded runtime) for sockets, timers and the API server.
- Protocol and file-format crates stay **runtime-agnostic and synchronous**
  (see ADR 0003); only `openmule-net`, `openmule-core` and the binaries depend
  on Tokio.
- Hashing and disk-heavy work runs on `spawn_blocking` / a bounded worker pool
  (aMule 3.x showed that off-main-thread disk I/O gives 100×+ throughput).
- Errors: `thiserror` in libraries, `anyhow`-style only in binaries.
  Logging: `tracing`.

## Consequences
Tokio is the de-facto standard (axum, hyper, quinn, reqwest all build on it),
so we avoid adapter layers. Its dependency tree is moderate; we enable only
needed features.

## Alternatives
`async-std`/`smol` (smaller, but ecosystem consolidated on Tokio);
thread-per-connection (does not scale to thousands of peers).
