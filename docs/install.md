# Installing and using openmule

- [Desktop app](#desktop-app): [Windows](#windows) · [macOS](#macos) · [Linux](#linux)
- [Headless daemon](#headless-daemon) · [Docker](#docker)
- [First steps](#first-steps) · [Getting a High ID](#getting-a-high-id)
- [Remote access](#remote-access) · [Configuration](#configuration) ·
  [Updates](#updates) · [Where your data lives](#where-your-data-lives)

Download everything from the [Releases](https://github.com/muttlabs/openmule/releases)
page. Pre-releases (versions like `0.2.0-rc.1`) are marked as such; pick the latest
non-pre-release unless you want to help test.

## Desktop app

The desktop app contains the whole engine: install it and you are done. It keeps running
in the tray (menu bar on macOS) when you close the window; choose **Quit** from the tray
menu to stop it.

openmule's installers are not signed with paid Apple or Microsoft developer certificates.
The project is free and run by volunteers, and those certificates cost hundreds of dollars a
year. Your system therefore asks you to confirm the first launch, as described below. If you
want to check a download, compare it with the release on GitHub, or build it yourself from
source.

### Windows

1. Download `openmule_<version>_x64-setup.exe` (or `_arm64-setup.exe` on Arm devices).
   An `.msi` is available for x64 too, for managed installs.
2. Run it. If Windows SmartScreen says *"Windows protected your PC"*, click
   **More info**, then **Run anyway**.
3. Allow openmule through Windows Firewall when asked (both private and public networks if
   you want other users to reach you).

Windows 10 and 11 are supported. The installer adds the Microsoft Edge WebView2 runtime if
it is missing.

### macOS

1. Download `openmule_<version>_aarch64.dmg` for Apple silicon (M1 and later) or
   `_x64.dmg` for Intel Macs.
2. Open it and drag **openmule** to **Applications**.
3. Open openmule. macOS says it cannot verify the developer: click **Done** (or
   **OK**), then open **System Settings → Privacy & Security**, scroll down and click
   **Open Anyway** next to the message about openmule. Confirm once more.

You only do this once; later versions installed by the built-in updater open normally.
If macOS instead says the app *"is damaged and can't be opened"*, remove the download
quarantine flag in Terminal and open it again:

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

### Linux

| Format | For | Install |
|---|---|---|
| `.AppImage` | any distribution | `chmod +x openmule_*.AppImage`, then run it |
| `.deb` | Debian, Ubuntu, Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora, openSUSE… | `sudo dnf install ./openmule-*.rpm` |

The app needs WebKitGTK 4.1, which the `.deb` and `.rpm` packages pull in. `ed2k://` links
open in openmule after the first start.

## Headless daemon

`openmuled` runs the engine without a window, for servers, NAS boxes and always-on
machines. Download the archive for your system, unpack it and start it:

```sh
./openmuled                       # uses the default data folder
./openmuled --data-dir /srv/openmule
./openmuled --config /etc/openmule/openmule.toml
```

The web UI is then on <http://127.0.0.1:4680>. To reach it from other devices, see
[Remote access](#remote-access). Other commands:

```sh
openmuled print-config            # the effective settings, as TOML
openmuled health                  # exit code 0 when the daemon answers
openmuled mcp --url URL --token T # MCP over stdio, for AI assistants
openmuled --version
```

Logs go to standard output. `OPENMULE_LOG=debug` shows more, `OPENMULE_LOG_FORMAT=json`
writes one JSON object per line.

## Docker

Images for amd64, arm64 and armv7 are published on Docker Hub as `muttlabs/openmule`, and the same
images as `ghcr.io/muttlabs/openmule` on GitHub. Tags:
`latest`, `X.Y` and `X.Y.Z` for releases, `X.Y.Z-rc.N` for pre-releases.

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule              # shows the access token generated on first start
```

| Path in the container | What |
|---|---|
| `/config` | settings, server list, credits, known files |
| `/data/temp` | unfinished downloads |
| `/data/incoming` | finished downloads (shared) |

Mount extra folders to share and list them in `OPENMULE_SHARED_DIRS` (comma-separated).
[docker/compose.yaml](../docker/compose.yaml) is a complete Compose example, including how
to route all traffic through a VPN container.

**High ID in Docker.** Forward TCP 4662 and UDP 4672 on your router to the machine running
Docker. `-p` opens the ports on that machine only, and openmule can't open them on the router
by itself (UPnP, PCP, NAT-PMP): in Docker's default network the container can't reach the
router that way. On Linux you can give the container the machine's own network instead, with
`--network host` in place of the `-p` options (`network_mode: host` in Compose, without
`ports:`); ports 4662, 4672 and 4680 must be free on the machine.

## First steps

1. **First-run assistant.** It asks for your name on the network, where finished downloads
   go, which folders to share, and whether to import an eMule or aMule profile (credits,
   servers, hashed files, shared folders and unfinished downloads). Close the other client
   before importing.
2. **Add downloads.** Paste an `ed2k://` link anywhere in the window (or click one in your
   browser), or type words in the box at the top to search eD2K and Kad.
3. **Watch them.** Select a download to see its parts, sources and why it may be slow.
   Finished files go to your *Incoming* folder and are shared automatically.

Sharing matters on these networks: the more you share, the more credits you earn, and the
sooner other users let you download from them.

## Getting a High ID

Other users can only connect to you directly when your ports are reachable. eD2K calls this
a **High ID**; on Kad the network status reads **open**. With a Low ID or a firewalled Kad you
still download, but from fewer sources and more slowly.

- openmule asks your router to open its ports with UPnP, PCP or NAT-PMP. This works on most
  home routers; enable UPnP in the router's settings if it is off.
- Otherwise forward the ports by hand in your router: **TCP 4662** and **UDP 4672** to the
  computer running openmule (the **Network** page shows the ports in use).
- Allow openmule through any firewall on the computer itself.

When you are stuck with a Low ID, openmule can still download from other Low ID users. A
server that coordinates hole punches or NAT callbacks (ed2k-server 0.9.84 and later,
Lugdunum's eserver 17.15 and later, even when the other user is on another ed2k-server),
or the other user's Kad buddy, tells both sides where the other is; both open their NAT toward each other over
UDP, and the transfer runs over QUIC or uTP through the UDP port, compatible with aMule,
eMuleAI and emule-qt (over IPv6 too, when both sides have it). It needs Kad on (Kad's UDP
socket carries it) and works through most home routers, including those that move the
port a little, but not through NATs that pick a random port for every destination.

## Remote access

The daemon and the Docker image serve the web UI and the API on port 4680. By default the
daemon only listens on `127.0.0.1` and needs no token there: programs on the same computer
and openmule's own UI may use it, but web pages from other sites open in your browser may
not. To control it from your phone or another computer:

1. Set `api_bind = "0.0.0.0:4680"` (or `OPENMULE_API_BIND`).
2. Restart. A random access token is generated and printed in the log, unless you set
   `api_token` yourself.
3. Open `http://<host>:4680` and enter the token. In the desktop app, use
   **Connections → Another openmule…**.

Give dashboards and scripts their own tokens with limited rights under **Settings →
Remote access**. The API is plain HTTP: outside your home network, put it behind a reverse
proxy with HTTPS or a VPN.

**Playing videos and music in the browser.** Choose **Play** on a file in the Library or in
Transfers, even while it downloads (tick *In order, for preview* so the beginning comes
first). What the browser plays goes to it untouched. The rest (AVI, WMV, MKV with AC-3 or DTS
sound…) is converted on the fly by `ffmpeg`: the Docker image includes it; with the plain
daemon, install `ffmpeg` so that it is in the `PATH`. When only the sound or the container has
to change this is light work; converting the picture needs a reasonably fast processor. A
read-only token can't open files.

- **Subtitles**: text subtitles inside the video, and `.srt` or `.vtt` files next to it with the
  same name (`Film.srt`, `Film.es.srt`), are in the player's subtitle menu.
  Picture subtitles (DVD, Blu-ray) are not shown.
- **Going on**: files longer than ten minutes start where you left them in that browser, and
  the next episode or song of the folder follows by itself.
- **Preview** shows pictures, PDFs, text, and the names inside ZIP and RAR files. The details
  of a video show a few frames, its resolution, and its sound and subtitle languages.

**Managing files from the browser.** A right click in the Library (or the buttons that appear
when you pick several files) renames, moves and deletes them, or saves them to the device you
are using; several files arrive as one ZIP. Files only move between your shared folders.
Deleting is for good: there is no recycle bin. Renaming, moving and deleting need a token with
full rights.

**Temporary links.** *Temporary link* in the same menu makes an address for one file that works
without a token for an hour, a day or a week: to open it in VLC or on a TV, or to give it to
someone. Whoever has the address can get that file, and nothing else, until it expires; it
can't be withdrawn earlier except by removing the file.

## Sonarr and Radarr

[Sonarr](https://sonarr.tv) and [Radarr](https://radarr.video) can search eD2K and Kad through
openmule and import what it downloads. openmule poses as two things they know: a Torznab
indexer and the aria2 download client.

First create a token under **Settings → Remote access**, with the rights *Use (download, search…)*.
Then, in each program:

1. **Settings → Download Clients → + → Aria2**

   | Field | Value |
   |---|---|
   | Host, Port | where openmule is, `4680` |
   | XML RPC Path | `/rpc/sonarr` in Sonarr, `/rpc/radarr` in Radarr |
   | Secret Token | the token |

2. **Settings → Indexers → + → Torznab**

   | Field | Value |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | the token |
   | Download Client (advanced settings) | the one from step 1 |

If you also use a torrent client, choose it as the *Download Client* of your other indexers:
openmule refuses real torrents.

**Folders.** The programs look for finished files at the path openmule gives, so with Docker
mount openmule's *Incoming* folder in all of them at the same path (or add a *Remote Path
Mapping*). If it is on the same disk as the library, and the program sees both inside one mounted
folder, the import is a hard link that takes no extra space. Otherwise it is a second copy.

What to expect:

- A search takes up to 40 seconds for each title the series or film has. Results are kept for ten
  minutes.
- Names such as `Temporada 1 Capitulo 2` become `Title S01E02 …` when they clearly are the episode
  asked for. Films without a year in their name are listed, but the programs do not take them.
- Downloads go to a category named after the program, which you can give its own folder. They stay
  shared after the import.
- A download that receives nothing for three days, while openmule is connected, is given up: the
  program looks for another. openmule cancels it if it had nothing, and pauses it otherwise.
- eD2K has no list of new files. The results of your saved searches take its place, so new
  episodes come from the programs' own searches unless you save one.
- eD2K queues are slow: it works best next to other sources, and for old or rare titles.

## Configuration

Settings are stored in `openmule.toml` in the data folder and can be changed in
**Settings**. Every key can also be set with an environment variable named
`OPENMULE_<KEY>`, which wins over the file. The most useful ones:

| Key | Default | What |
|---|---|---|
| `nick` | | your name on the network |
| `tcp_port`, `udp_port` | `4662`, `4672` | ports other users connect to |
| `incoming_dir`, `temp_dir` | `Incoming`, `Temp` in the data folder | finished and unfinished downloads |
| `shared_dirs` | | extra folders to share (comma-separated in the environment) |
| `max_download_kbps`, `max_upload_kbps` | `0` | limits in KiB/s; `0` means none |
| `kad`, `upnp`, `obfuscation`, `auto_connect` | `true` | turn features off with `false` |
| `api_bind` | `127.0.0.1:4680` | where the web UI and API listen |
| `api_token` | | access token; required when `api_bind` is not loopback |
| `proxy` | | `socks5://[user:pass@]host:port` or `http://…`, for TCP traffic |
| `ipv6` | `true` | talk to peers over IPv6 too; off while `proxy` or `bind_address` is set |
| `ipv6_advertise` | `verified` | when peers learn our IPv6: `verified` (once a server tested it), `always` or `never` |
| `lan_discovery` | `false` | find other openmule instances on the local network and download from them at full speed |
| `require_obfuscation` | `false` | only talk to clients that obfuscate their traffic; fewer sources |
| `bind_address` | | a local IPv4 address (a VPN's, say) that all eD2K and Kad traffic uses; if it disappears, all traffic stops until it is back |
| `check_updates` | `true` | look for a new release once a day |
| `random_ports` | `false` | pick new random TCP and UDP ports at every start; Settings and the **Network** page show the ports in use |
| `countries` | `true` | show each peer's country; downloads [DB-IP](https://db-ip.com)'s free country list (CC BY 4.0, about 4.5 MB) once a month from download.db-ip.com |
| `nat_traversal` | `true` | while you have a Low ID, reach other Low IDs over QUIC or uTP when a server or a Kad buddy helps (see [Getting a High ID](#getting-a-high-id)) |
| `powershare_auto` | `true` | serve requesters of rare files first (see below) |
| `chunk_selection` | `rarest` | which parts downloads fetch first: `rarest`, `spread` or `sequential` |
| `protection`, `message_filter`, `download_validator` | `true` | anti-leecher rules, chat spam filter, asking before a file is downloaded again |

`openmuled print-config` prints the complete list with the current values.

### Picking several files

In **Transfers** and in search results, the boxes on the left pick rows; so do Ctrl+click
(Cmd+click on a Mac) for one more and Shift+click for a range. In Transfers, Ctrl/Cmd+A picks
all and Shift+↑/↓ extends the pick. The buttons at the top, or a right click, then act on all
of them: pause, resume, cancel, copy links, or download the picked search results. Files that
look suspicious, or that you downloaded before, are asked about once for the whole lot.

### Search tabs

Each search opens in its own tab in the Search view, so a new search keeps the earlier
ones. Running the same search again refreshes its tab. Close a tab with its **×**, a
middle click, or the Delete key; the oldest close by themselves past twelve. Every window
connected to the same openmule shows the same tabs.

### Saved searches

**Save search** in the Search view stores the search in `openmule.toml`. openmule repeats
it every few hours and tells you when files turn up that it has not shown you before. You
can also write them by hand:

```toml
[[saved_searches]]
text = "debian netinst"
type = "Iso"          # optional: Audio, Video, Image, Doc, Pro, Arc, Iso
min_size = 100000000  # optional, in bytes
every_hours = 12      # default 6
```

### Messages to your phone

Under **Settings → General**, openmule can write to you when a download finishes, a saved
search finds something or the disk is almost full, through [ntfy](https://ntfy.sh), a Telegram
bot or a webhook. *Send a test* checks it before you save. In `openmule.toml`:

```toml
[notify]
kind = "ntfy"                      # off, ntfy, telegram or webhook
url = "https://ntfy.sh/your-topic" # ntfy and webhook
token = ""                         # Telegram's bot token; optional for ntfy
chat = ""                          # Telegram's chat ID
```

A webhook gets a POST with `{"event", "text", "content"}`; Discord and Slack take it as it is.
The names of your files go through the service you choose.

### IPv6

openmule takes peers over IPv6 as well as IPv4, the way aMule 3, eMuleAI and emule-qt do. It
helps most with a Low ID: two users who cannot reach each other over IPv4 often can over IPv6.

- A second listener takes IPv6 connections on the same TCP port, and a second UDP socket on
  the UDP port takes queue reasks. Many routers block incoming IPv6 by default: with UPnP on,
  openmule asks an IGD2 router to open both ports for your IPv6 address; otherwise open them
  in the router's IPv6 firewall yourself.
- Peers who know your IPv6 connect only there, so openmule tells them only once it is known
  to work: a server that supports it tests the address first, or someone from outside your
  network connected to it. Set `ipv6_advertise = "always"` if you know the port is open, or
  `"never"` to keep it to yourself. **Network** shows the address and its state.
- Sources come from servers that list IPv6 users and from Kad. When both of you have a Low
  ID on the same server and the server offers it, the server can ask the other user to dial
  your IPv6 (the IPv6 server callback).
- The IP filter takes IPv6 lines too: `2001:db8::/32,000,description`, a bare
  `2001:db8::/32`, or `2001:db8:: - 2001:db8::ffff , 000 , description`.
- Kad itself and the server connection stay on IPv4.

### Local network

With **Find openmule on my local network** (`lan_discovery = true`), openmule announces
itself with mDNS and looks for other instances on the same network. Every download asks
them too. Transfers between them skip the speed limits and the upload queue, since they
never touch your internet connection. Others only see that you run openmule (your user hash,
nick and port), never what you share. It is off while `bind_address` is set, and both
computers need it on to find each other; it uses UDP port 5353, so allow it in your firewall.

### Uploads and parts

- **PowerShare.** People asking for a rare file get an upload slot before the queue. A file
  is rare when you set its upload priority to **Release**, or, with `powershare_auto`, when
  the people asking for it say they know two complete sources or fewer. At most half the
  slots go this way, so everyone else still gets some.
- **The upload queue survives a restart**, and every client keeps the time it has waited.
  Each download's best sources are kept too (`sources.json`), so it resumes at speed.
- **Which parts first** (`chunk_selection`): `rarest` finishes started parts and then takes
  the rarest, so you can share them soon; `spread` always takes the rarest, which helps a new
  file spread; `sequential` goes in order, to watch while downloading.

### Protection

With **Protect me from leechers** on, openmule bans for two hours clients that change their
user hash (more than three from one IP within an hour). A client that asks for a slot four
times within ten minutes moves to the back of the queue, since a flaky connection reconnects
and asks again; at eight it is banned. You can add rules that match text in a client's nick or software
(mod name included) and ban it, never upload to it, or upload to it last:

```toml
[[leecher_rules]]
field = "software"   # or "nick"
pattern = "badmod"
action = "no_upload" # ban, no_upload or low_score
```

Computers found on your local network are never punished. **Filter spam messages** drops
chat messages with web links and floods. **Ask before downloading a file again** asks when
you add a file you finished or cancelled before; the API answers such a request with 409 and
takes `"force": true` to go ahead.

### Safety

- Search results that look fake are marked and hidden by default: programs disguised as
  other files, files too small for their kind, files shared under unrelated names and files
  other users rated as fake. **Hide likely fakes** shows them again.
- Opening a downloaded program asks first.
- With `bind_address` set, openmule checks every few seconds that the address still exists.
  When a VPN drops, it stops all eD2K and Kad traffic instead of falling back to your normal
  connection, and resumes by itself when the address returns.

## Monitoring

`GET /metrics` serves transfer rates, totals, connections, download counts and network
state in the Prometheus text format. It needs a token with read rights, like the rest of the
API (none from the same computer). A Prometheus job:

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[`docker/grafana-dashboard.json`](../docker/grafana-dashboard.json) is a ready dashboard:
import it in Grafana under **Dashboards → New → Import** and pick your Prometheus data source.

## Updates

- **Desktop app:** when a new version is out, the status bar offers to update. openmule
  downloads it, checks its signature against openmule's update key, installs it and restarts;
  downloads in progress carry on.
- **Daemon and Docker:** the web UI tells you a new version is out. Replace the binary, or
  `docker pull muttlabs/openmule:latest` and recreate the container.
- **Settings → General** shows the version you have. Test versions (`-rc`) are only offered if
  you already run one.
- Turn the daily check off with `check_updates = false`.

## Where your data lives

| System | Data folder |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `$XDG_CONFIG_HOME/openmule`, usually `~/.config/openmule` |

It holds your settings, identity and credits, the server list and the `Temp` and `Incoming`
folders unless you moved them. Uninstalling openmule leaves it in place; delete it by hand
to remove everything.
