# Roadmap

Milestones are feature-complete slices; each ends with a tagged pre-release.

| Milestone | Scope | Exit criteria |
|---|---|---|
| **M0 – Foundations** (done) | Workspace, CI, docs/ADRs; hashing (MD4/AICH), tags, packet framing, ed2k links, met/dat parsers, Kad IDs | Parsers read real eMule/aMule files; tests + fuzz targets |
| **M1 – eD2K core** (done) | Networking in `openmule-core` (TCP/UDP, obfuscation), server login/search/sources, client handshake, download of a file from one peer, part/AICH verification, part.met persistence, `openmuled` headless binary (env/TOML config, stdout logs, graceful shutdown, /healthz) with minimal REST API | Download a file from an aMule peer via a server, resume after restart |
| **M2 – Full transfer engine** (done; a 90-minute live run stayed at 9–19 MB RSS with no errors; the 24 h soak is pending) | Upload queue + credits + SUI, SX2, multi-source, corruption handling, UDP re-asks, LowID callbacks, UPnP/PCP, bandwidth limits, shared folders + hashing pool, known.met; multi-arch Docker image (`edge`) | 24 h soak test on the live network with healthy ratios, no crashes |
| **M3 – Kad** (done: bootstrap, routing, keyword/source/notes search and publish, index, TCP and UDP firewall checks, buddies, callbacks; live-network acceptance pending) | Routing table, bootstrap, keyword/source/notes search & publish, firewall checks, buddies, index storage | Finds sources/keywords with ED2K disabled |
| **M4 – UI 1.0** (done: web UI, desktop app, tray, link handler, MCP, light/dark, scoped tokens, saved connections, first-run wizard; usability tests pending) | Svelte UI: downloads, search, shared, servers/Kad, stats, settings; Tauri desktop app with local or remote connection profiles; web remote served by `openmuled`; MCP server with scoped tokens; link handler; tray; first-run wizard; light/dark | Usability tests with veterans and newcomers pass the targets in [ux.md](ux.md); feature parity table green |
| **M5 – 1.0 release** (partial: release workflow with optional signing, self-installing updates, eMule/aMule importer, UI in 14 languages (`node ui/scripts/i18n-missing.cjs <lang>` lists gaps), docs site at [openmule.muttlabs.io](https://openmule.muttlabs.io), first security review; code signing on Windows and macOS pending) | Packaging/signing for 3 OSes, auto-update, importer from eMule/aMule, i18n, docs site, security review | 1.0.0 |
| **M6+ – Modern features** | Items picked from [modern-features.md](modern-features.md); IPv6/NAT traversal with aMule | per feature |
