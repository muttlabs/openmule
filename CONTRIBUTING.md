# Contributing to openmule

Thanks for your interest in openmule! Bug reports, translations, documentation and code
are all welcome, and you don't need to know the eD2K protocol to help.

By taking part you agree to follow the [code of conduct](CODE_OF_CONDUCT.md).

## Ways to help

- **Report a bug.** Open an [issue](https://github.com/muttlabs/openmule/issues/new/choose)
  with your system, the openmule version (on the Network page, or `openmuled --version`), what you did
  and what happened. Logs help a lot: the **Log** panel on the Network page, or the daemon's
  output with `OPENMULE_LOG=debug`. Remove anything private (IP addresses, file names) first.
- **Suggest a feature.** Open an issue and describe the problem it solves. Bigger ideas
  are collected in [docs/modern-features.md](docs/modern-features.md).
- **Translate.** See [Translations](#translations) below.
- **Improve the docs.** Fixes to wording, missing steps and outdated screenshots are
  welcome as small pull requests.
- **Write code.** Issues labelled `good first issue` are a gentle start. For anything large,
  open an issue first so we can agree on the approach before you invest time.

Security problems are the exception: report them privately as described in
[SECURITY.md](SECURITY.md).

## Development setup

You need:

- [Rust](https://rustup.rs) 1.90 or newer (the minimum supported version is checked in CI);
- [Node.js](https://nodejs.org) 22.12 or newer, for the web UI;
- for the desktop app, the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
  for your system (WebKitGTK 4.1 on Linux, WebView2 on Windows, Xcode tools on macOS);
- optionally Docker, for the interoperability test with aMule.

```sh
git clone https://github.com/muttlabs/openmule.git
cd openmule
(cd ui && npm ci && npm run build)
cargo run -p openmule-daemon            # engine + web UI on http://127.0.0.1:4680
```

For UI work, run the Vite dev server against a running daemon; it reloads on every save:

```sh
cd ui && npm run dev                    # proxies /api to OPENMULE_URL (default http://127.0.0.1:4680)
```

The desktop app is not a default workspace member, so build it explicitly:
`cargo run -p openmule-desktop`.

## Project layout

| Path | What |
|---|---|
| `crates/openmule-proto` | MD4/ed2k and AICH hashing, tags, packet framing, opcodes, messages, obfuscation, `ed2k://` links |
| `crates/openmule-kad` | Kad IDs, routing table, lookups, Kad2 packets, `nodes.dat` |
| `crates/openmule-storage` | eMule/aMule file formats: `server.met`, `known.met`, `*.part.met`, `clients.met`, IP filter, collections |
| `crates/openmule-core` | The engine: servers, Kad, peers, downloads, uploads and credits, sharing, search, bandwidth, NAT mapping, import |
| `crates/openmule-api` | REST and SSE API, authentication, web UI hosting |
| `crates/openmule-mcp` | MCP tools over the engine |
| `crates/openmule-daemon` | the `openmuled` binary |
| `crates/openmule-tool` | developer CLI: `hash` files, `dump` data files, parse `link`s |
| `apps/desktop` | Tauri 2 desktop app |
| `ui/` | Svelte 5 + TypeScript web UI, shared by the daemon and the desktop app |
| `docs/` | architecture, decision records, protocol notes |
| `design/` | brand assets and design references |
| `website/` | the project website (Astro + Starlight); its docs pages are built from `docs/` |

[docs/architecture.md](docs/architecture.md) explains how the pieces fit together.

## Checks

CI runs these on Linux, Windows and macOS; run them before you open a pull request:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ui && npm run check && npm test
```

`crates/openmule-core/tests/robustness.rs` feeds mutated input to every parser and to a running engine.
Add new parsers there. CI repeats it every night with other inputs and many more rounds; the log gives
the `OPENMULE_FUZZ_SEED` and `OPENMULE_FUZZ_ROUNDS` to reproduce a failure.

`scripts/interop-amule.sh` transfers files both ways between openmule and a real aMule
in Docker. Run it when you change the protocol code.

## Coding guidelines

- **English everywhere:** code, comments, docs, commit messages and issues.
- **Treat input as hostile.** Every length and count read from the network or from disk is
  checked before use. Parser and protocol changes come with tests, including malformed
  input.
- **No `unsafe`.** It is forbidden workspace-wide.
- **Few dependencies.** A new crate or npm package needs a reason (size, maintenance, a
  license compatible with GPL-3.0-or-later). Check how much `cargo tree` grows.
- **Match eMule and aMule.** Protocol behaviour must stay compatible with them. You may read
  their sources (`scripts/fetch-upstream.sh` clones them outside this repository; see
  [docs/upstream.md](docs/upstream.md)) and should cite the upstream file in a comment when
  you port non-obvious logic. Never copy upstream files into this repository.
- **UI text** is plain language for people, not protocol jargon, and goes through `t()` so it
  can be translated. [docs/ux.md](docs/ux.md) has the principles.
- **Decisions.** Significant design decisions are recorded as
  [ADRs](docs/adr/README.md). Propose a new one, or an amendment, in your pull request when
  you change one.

## Commits and pull requests

- Keep each pull request focused on one change, and each commit on one logical step.
- Commit subjects are in the imperative, at most 72 characters, optionally with a scope:
  `proto: decode OP_HELLOANSWER tags`. The body explains *why*.
- Describe what you changed and how you tested it in the pull request. Screenshots help for
  UI changes (light and dark theme if colours changed).
- A maintainer reviews every pull request. Expect questions; they are not a rejection.

## Translations

The UI uses the English text as the key. Each language is one file in
[`ui/src/lib/locales/`](ui/src/lib/locales), mapping English to the translation.

- **Fix or complete a language:** edit its file. `node scripts/i18n-missing.cjs <code>`
  (run in `ui/`) lists texts that have no translation yet.
- **Add a language:** copy `es.ts` to `<code>.ts` (an ISO 639-1 code such as `pl`),
  translate the values, add the language with its own name to `languages` in
  [`ui/src/lib/i18n.ts`](ui/src/lib/i18n.ts), and add the two tray menu texts in
  `tray_texts()` in [`apps/desktop/src/main.rs`](apps/desktop/src/main.rs).
- Keep `{placeholders}` exactly as they are; `npm test` checks this.
- Prefer the words people already know from eMule and aMule in your language (High ID,
  Low ID and Kad usually stay untranslated).

The guide (`docs/README.md` and `docs/guide/`) is translated in `docs/i18n/<code>/`, with the same
file names. When you change a page in English, update its translations too, or say in the pull
request which ones you could not. Name buttons and settings exactly as the UI does in that
language. A new language also goes in
[`website/src/languages.mjs`](website/src/languages.mjs), the sidebar titles in
`website/astro.config.mjs` and the landing page's texts in `website/src/landing.mjs`.

## License

openmule is licensed under GPL-3.0-or-later. By contributing, you agree that your
contributions are licensed under the same terms.
