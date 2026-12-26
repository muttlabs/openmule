<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/svg/wordmark-dark.svg">
    <img alt="openmule" src="design/brand/svg/wordmark-light.svg" height="64">
  </picture>
</h1>

<p align="center">
  A modern, open-source client for the <b>eD2K</b> and <b>Kad</b> file-sharing networks.<br>
  Desktop app for Windows, macOS and Linux, a headless daemon, and a web UI for any browser.
  <br><a href="https://openmule.net"><b>openmule.net</b></a>
</p>

<p align="center">
  <a href="https://github.com/muttlabs/openmule/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/muttlabs/openmule"></a>
  <a href="https://github.com/muttlabs/openmule/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/muttlabs/openmule/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-orange">
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/transfers-dark.png">
    <img alt="The openmule desktop app: a list of downloads with progress, speed and sources, and the details of the selected download" src="docs/images/transfers-light.png" width="900">
  </picture>
</p>

---

openmule speaks the same protocols as eMule and aMule, so it shares files with everyone
already on those networks. It is written from scratch in
Rust, with a clean interface, sensible defaults and no ads, bundled toolbars or
telemetry.

> [!NOTE]
> **openmule is young software.** It downloads from and uploads to real eMule and aMule
> users, but it has not reached 1.0 yet. Expect rough edges, and please
> [report what you find](https://github.com/muttlabs/openmule/issues).

<p align="center">
  <img alt="A tour of openmule: searching for Debian, downloading it, the connection check, the statistics and the light theme" src="docs/images/demo.gif" width="900">
</p>

## Features

- **Both networks at once.** eD2K servers and the serverless Kad network, searched and
  used for sources together.
- **Compatible with eMule and aMule.** Source exchange, credits and secure
  identification, protocol obfuscation, Low ID callbacks, Kad buddies, comments and
  ratings.
- **Downloads that repair themselves.** Corrupt data is caught by part hashes, pinned to
  the exact block with AICH and fetched again; peers that keep sending bad data are
  banned.
- **Gets a High ID for you.** Opens its ports on the router with UPnP, PCP or NAT-PMP, checks
  from outside that others can reach you, and explains in plain words what to do when they can't. Gets
  through the shared address (CGNAT) of some providers. Stuck with a Low ID, it
  still reaches other Low IDs over QUIC or uTP, through a server that coordinates a hole
  punch or through the other side's Kad buddy.
- **Move over in one step.** Imports credits, servers, already hashed files, shared folders
  and unfinished downloads from eMule or aMule.
- **Runs where you need it.** Desktop app with a tray icon and `ed2k://` link handling, a
  headless daemon for servers and NAS boxes, a Docker image, and a web UI that also
  works on phones, plays your videos and music with subtitles, previews and manages your
  files, and shares one with a temporary link.
- **Tells you when it's done.** Messages to your phone through ntfy, Telegram or a webhook.
- **Remote control and automation.** A REST API with scoped access tokens, and an
  [MCP](https://modelcontextprotocol.io) server so AI assistants can search and download
  for you. [Sonarr and Radarr](docs/guide/sonarr-radarr.md) can use it too.
- **People, not only files.** Friends, chat and looking at what somebody shares, with other
  openmule, eMule and aMule users.
- **Everyday comforts.** Categories, priorities, in-order download for previews, bandwidth
  profiles on a schedule, all-time statistics, backup and restore, light and dark themes,
  14 languages.

## Install

Builds for every platform are published on the
[Releases](https://github.com/muttlabs/openmule/releases) page.

| Platform | Download |
|---|---|
| Windows 10 and 11 (x64, Arm64) | `.exe` installer (or `.msi` for x64) |
| macOS (Apple silicon, Intel) | `.dmg` |
| Linux (x64, Arm64) | `.AppImage`, `.deb` or `.rpm` |
| Headless (Linux, Windows, macOS; x64, Arm64, Armv7) | `openmuled` archive, or the Docker image below |

The installers are not signed with paid Apple or Microsoft certificates, so your system
asks for confirmation the first time; see [Desktop app](docs/guide/desktop.md). Updates are
signed with openmule's own key and the desktop app installs them for you.

### Docker

```sh
mkdir -p config incoming temp
docker run -d --name openmule --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
```

Then open `http://<host>:4680` and sign in with the access token printed in the log
(`docker logs openmule`). A fuller example is in [docker/compose.yaml](docker/compose.yaml).

## Getting started

1. Open openmule. A short first-run assistant asks for your name on the network, your
   folders, and whether to import an existing eMule or aMule profile.
2. Paste an `ed2k://` link anywhere, or type in the search box at the top.
3. Check the **Network** page: a High ID on eD2K and an open Kad mean others can reach
   you, which gives you more sources and faster downloads.

Everything else is explained in the [guide](docs/README.md).

## Build from source

You need [Rust](https://rustup.rs) 1.90 or newer and [Node.js](https://nodejs.org) 22.12
or newer. The desktop app also needs the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```sh
git clone https://github.com/muttlabs/openmule.git
cd openmule
(cd ui && npm ci && npm run build)       # the web UI

cargo run -p openmule-daemon --release   # headless daemon, web UI on http://127.0.0.1:4680
cargo run -p openmule-desktop --release  # or the desktop app
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for running the tests and the UI dev server.

## Documentation

- [Guide](docs/README.md): installing, using and connecting openmule. Also in
  [Español](docs/i18n/es/README.md), [Français](docs/i18n/fr/README.md),
  [Deutsch](docs/i18n/de/README.md), [Italiano](docs/i18n/it/README.md),
  [Português](docs/i18n/pt/README.md) and [简体中文](docs/i18n/zh/README.md)
- [Configuration](docs/guide/configuration.md): every setting is in `openmule.toml` and
  can be set with an `OPENMULE_<KEY>` environment variable
- [Architecture](docs/architecture.md) and [design decisions](docs/adr/README.md)
- Protocol notes: [eD2K](docs/protocol/ed2k.md), [Kad](docs/protocol/kad.md),
  [obfuscation](docs/protocol/obfuscation.md), [file formats](docs/protocol/file-formats.md)
- [Roadmap](docs/roadmap.md)

## Contributing

Bug reports, translations, ideas and code are all welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) to get started, and the
[code of conduct](CODE_OF_CONDUCT.md). Security problems go through
[SECURITY.md](SECURITY.md), not public issues.

### How it is written

openmule is built by a software engineer who uses AI (Claude) to write the code faster. The
maintainer decides what goes in, reviews the code and checks how it behaves, and every change
has to pass the automated tests.

## Credits

openmule stands on the shoulders of the projects that built and still maintain the
eD2K and Kad ecosystem. Its protocol logic is derived from:

- **[eMule](https://github.com/irwir/eMule)**: Merkur, the eMule team and the eMule
  Community developers.
- **[aMule](https://github.com/amule-org/amule)**: the aMule team and contributors.

openmule also speaks protocol extensions that other projects designed and documented, so
it works with them:

- **[eMuleAI](https://github.com/eMuleAI/eMuleAI)**: NAT traversal between LowIDs (NAT-T)
  and its Kad IPv6 tag.
- **[emule-qt](https://github.com/ModderMule/emule-qt)**: IPv6 peers and IPv6 lines in the IP filter.
- **[ed2k-server](https://github.com/andrey23127/ed2k-server)**: the IPv6 server callback,
  the LowID hole punch, the wake keepalive and the cross-server NAT callback.
- **Lugdunum's eserver** (17.15), as the eMule wiki's "NatT protocol" page documents it:
  the NAT callback between LowIDs.
- **aMule's protocol documents** (`docs/IPv6.md`, `docs/NAT_T_Protocol.md`), which
  describe these extensions as aMule implements them.

openmule is an independent project, not affiliated with or endorsed by any of them.

Country flags use [IP Geolocation by DB-IP](https://db-ip.com), licensed
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## License

openmule is free software under the [GNU General Public License v3.0 or later](LICENSE).
eMule and aMule are licensed GPL-2.0-or-later; see
[ADR 0001](docs/adr/0001-license.md) for how the two fit together.
