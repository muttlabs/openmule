<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/openmule-brio/svg/wordmark-dark.svg">
    <img alt="openmule" src="design/openmule-brio/svg/wordmark-light.svg" height="64">
  </picture>
</h1>

A modern, cross-platform client for the **eD2K** and **Kademlia (Kad)**
networks, written in Rust. openmule aims to speak everything eMule and aMule
speak — servers, Kad, source exchange, AICH, obfuscation, LowID callbacks — with
a clean, modern UI for Windows, Linux and macOS, a headless daemon and a
web/mobile remote.

> **Status: pre-release.** openmule connects to eD2K servers (plain or
> obfuscated) and Kad, searches, downloads from and uploads to real eMule/aMule
> peers with AICH repair, a corruption black box, priorities, categories,
> preview and endgame, maps ports with UPnP, PCP or NAT-PMP, imports
> eMule/aMule profiles and collections, and ships a web UI (English, Spanish),
> a desktop app, an HTTP/MCP API with scoped tokens and a container image. It
> has not had a 1.0 release or a 24-hour soak test yet. See the
> [roadmap](docs/roadmap.md).

## Ways to run it

| | What | How |
|---|---|---|
| Desktop | Tauri app with the engine built in, tray icon, `ed2k://` handler. Attaches to a running `openmuled` instead if one holds the ports | `cd ui && npm ci && npm run build`, then `cargo run -p openmule-desktop` |
| Headless | `openmuled` daemon: REST + SSE API, web UI and MCP on port 4680 | `cargo run -p openmule-daemon --release` |
| Docker | 14 MB static image, non-root, health check | `docker build -t openmule .`, then see [docker/compose.yaml](docker/compose.yaml) |
| Remote | Any browser (phone too) on `http://<host>:4680`, or the desktop app pointed at a remote daemon | log in with the API token printed on first start |
| AI agents | MCP over streamable HTTP at `/mcp`, or stdio via `openmuled mcp --url … --token …` | |

Settings live in `openmule.toml` in the data directory (`openmuled
print-config` shows them); every key can be set with an `OPENMULE_<KEY>`
environment variable, e.g. `OPENMULE_TCP_PORT`, `OPENMULE_API_BIND`,
`OPENMULE_API_TOKEN`, `OPENMULE_SHARED_DIRS`, `OPENMULE_LOG`.

## What's here

| Path | Purpose |
|---|---|
| `crates/openmule-proto` | MD4/ed2k and AICH hashing, tags, packet framing (incl. zlib), opcodes, messages, obfuscation, `ed2k://` links |
| `crates/openmule-kad` | Kad IDs, routing table, lookups, Kad2 packets, `nodes.dat` |
| `crates/openmule-storage` | `server.met`, `known.met`, `known2_64.met`, `*.part.met`, `clients.met`, IP filter, collections |
| `crates/openmule-core` | The engine: servers, Kad, peers, downloads, uploads and credits, sharing, search, bandwidth, UPnP/PCP/NAT-PMP, eMule/aMule import |
| `crates/openmule-api` | REST + SSE API, auth, web UI hosting |
| `crates/openmule-mcp` | MCP tools over the engine |
| `crates/openmule-daemon` | `openmuled` |
| `crates/openmule-tool` | Developer CLI: `hash`, `dump` data files, parse `link`s |
| `apps/desktop` | Tauri 2 desktop shell (not a default workspace member) |
| `ui/` | Svelte 5 + TypeScript web UI shared by the daemon and the desktop app |
| `scripts/interop-amule.sh` | End-to-end test: transfers files both ways with aMule in Docker |

```sh
cargo test --workspace                 # everything except the desktop app
cd ui && npm ci && npm run dev         # UI dev server, proxies /api to OPENMULE_URL
scripts/interop-amule.sh               # needs Docker
```

## Documentation

Start at [`docs/`](docs/README.md): architecture, decision records (ADRs),
protocol notes, the eMule/aMule feature inventory, the roadmap and the list of
proposed modern features. Releases: [docs/releasing.md](docs/releasing.md).

## Credits

openmule stands on the shoulders of the projects that built and still maintain
the eD2K/Kad ecosystem. Its protocol logic is derived from:

- **eMule** — Merkur, the eMule team and the eMule Community developers
  (<https://github.com/irwir/eMule>).
- **aMule** — the aMule team and contributors, now maintained at
  <https://github.com/amule-org/amule>.

openmule is an independent project, not affiliated with or endorsed by either.

## License

GPL-3.0-or-later (see [LICENSE](LICENSE) and
[ADR 0001](docs/adr/0001-license.md)). eMule and aMule are licensed
GPL-2.0-or-later.
