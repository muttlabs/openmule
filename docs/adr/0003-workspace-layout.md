# ADR 0003 – Workspace layout and a sans-IO protocol core

## Decision
```
crates/
  openmule-proto     wire primitives: hashes, tags, framing, opcodes, links   (no I/O)
  openmule-kad       Kad IDs, routing table, lookups, index, nodes.dat         (no I/O)
  openmule-storage   met/dat file formats, IP filter                           (no I/O)
  openmule-core      engine: servers, downloads, uploads, shares, search,
                     credits, scheduler, sockets, obfuscation, throttling,
                     UPnP; owns state and persistence                           (tokio)
  openmule-api       REST + SSE server, DTOs, auth, health                     (axum)
  openmule-mcp       MCP tools over the engine (HTTP + stdio), hand-written JSON-RPC
  openmule-daemon    `openmuled` binary
  openmule-tool      developer CLI (hash, dump, link)
apps/desktop         Tauri shell (excluded from default members)
ui/                  Svelte + TypeScript SPA shared by desktop and web remote
```

Protocol logic is written **sans-IO**: state machines take decoded packets and
time as input and return packets/actions as output. Benefits: deterministic
unit tests, a simulated network for multi-peer tests, fuzzing
(`cargo fuzz` targets on every parser), and reuse from any runtime.

Crates are only created when they get real code (no empty placeholders).

The planned `openmule-net` crate was folded into `openmule-core`: the socket
code is small and tightly bound to engine state, so a separate crate only
added an API surface. MCP is a small hand-written JSON-RPC layer instead of
`rmcp`, to keep the dependency tree lean.

## Consequences
- Heavy dependencies (Tauri, axum) never enter the protocol crates; `cargo
  test` on the core stays fast and lean.
- `apps/desktop` is outside `default-members` so CI and contributors without
  webview SDKs can build/test everything else.

## Alternatives
A single crate (faster to start, but couples UI/IO to protocol code and makes
reuse by third parties impossible).
