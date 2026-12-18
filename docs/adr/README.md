# Architecture Decision Records

| # | Decision | Status |
|---|---|---|
| [0001](0001-license.md) | License: GPL-3.0-or-later | Accepted (confirm before first public release) |
| [0002](0002-rust-tokio.md) | Rust 2024 + Tokio | Accepted |
| [0003](0003-workspace-layout.md) | Workspace layout and sans-IO protocol core | Accepted |
| [0004](0004-ui-technology.md) | UI: one web UI (Svelte + TypeScript) shipped in Tauri 2 and served by the daemon | Proposed – owner to confirm |
| [0005](0005-daemon-api.md) | Headless-first engine; REST + SSE API, MCP adapter, remote GUI | Accepted |
| [0008](0008-container-deployment.md) | Official multi-arch `openmuled` container image | Accepted |
| [0006](0006-storage.md) | Upstream-compatible data files, TOML config, no database (yet) | Accepted |
| [0007](0007-protocol-scope.md) | Protocol scope: what we implement and what we drop | Accepted |

Template: Context → Decision → Consequences → Alternatives considered.
