# eMule / aMule feature inventory

Classification used for openmule scope:

- **Fundamental** – without it, it is not an eD2K/Kad client or it harms the network.
- **Important** – expected by most users; needed for a 1.0.
- **Popular** – widely used conveniences; after 1.0 or as time allows.
- **Legacy (drop)** – obsolete, unsafe or superseded; not implemented.

"E"/"A" = present in eMule 0.72a-community / aMule 3.2.

## Networking & protocol

| Feature | E | A | Class | Notes |
|---|:-:|:-:|---|---|
| eD2K server connection (TCP login, ID, offer files) | ✔ | ✔ | Fundamental | |
| Server UDP (global search, global sources, ping/stats) | ✔ | ✔ | Fundamental | |
| Server list management, `server.met` import, auto-update from URL | ✔ | ✔ | Fundamental | |
| Client-to-client transfer protocol incl. eMule extensions | ✔ | ✔ | Fundamental | |
| Large files (> 4 GiB, `_I64` opcodes) | ✔ | ✔ | Fundamental | |
| Kad2: bootstrap, routing, keyword/source/notes search & publish | ✔ | ✔ | Fundamental | |
| Kad firewall checks, buddy system, callbacks | ✔ | ✔ | Fundamental | LowID users depend on it |
| LowID handling via server callback | ✔ | ✔ | Fundamental | |
| Source exchange (SX2) | ✔ | ✔ | Fundamental | |
| Protocol obfuscation (TCP/UDP, client/server/Kad) | ✔ | ✔ | Important | |
| Secure User Identification (RSA) | ✔ | ✔ | Important | protects credits |
| UPnP IGD port mapping | ✔ | ✔ | Important | |
| NAT-PMP / PCP | – | ✔ | Popular | |
| Direct UDP callback | ✔ | ✔ | Important | Kad UDP firewall check, source type 6, OP_DIRECTCALLBACKREQ both ways |
| Proxy support (SOCKS4/4a/5, HTTP) | ✔ | ✔ | Popular | SOCKS5 and HTTP CONNECT (with login) for all outgoing TCP; UDP stays direct |
| Bind to interface / address (VPN users) | ✔ | ✔ | Important | |
| IPv6, NAT traversal between Low IDs (uTP, QUIC) | – | ✔ | Popular | server hole punch and Kad buddy rendezvous, as aMule speaks them |
| PeerCache | old | – | Legacy | service dead |
| Kad1, old edonkey part formats, MLDonkey quirks | old | – | Legacy | |
| IRC client | ✔ | – | Legacy | out of scope |

## Files & transfers

| Feature | E | A | Class |
|---|:-:|:-:|---|
| MD4 hashing, part verification, hash sets | ✔ | ✔ | Fundamental |
| AICH hashing & corruption recovery (incl. over Kad) | ✔ | ✔ | Fundamental |
| Corruption black box (ban senders of bad data) | ✔ | ✔ | Important |
| Download queue with priorities, auto-priority, pause/stop/resume | ✔ | ✔ | Fundamental |
| Upload queue with credit system & slot management | ✔ | ✔ | Fundamental |
| Release/power-share-style file upload priorities | ✔ | ✔ | Important |
| Categories (with own incoming dir, colors, filters) | ✔ | ✔ | Important |
| Shared folders, recursive share, exclusion patterns, auto-rescan | ✔ | ✔ | Important (auto-rescan: A only) |
| Preview while downloading (in-order chunk preference, open with player) | ✔ | ✔ | Important |
| Import of eMule/aMule temp & config (part files, credits, known) | partial | partial | Important (migration path) |
| Disk-space protection, sparse files, write buffering | ✔ | ✔ | Important |
| Endgame mode (request last blocks from several sources) | – | ✔ | Important |
| Collections (`.emulecollection`) | ✔ | ✔ | Popular |
| Comments & ratings per file (local, server, Kad notes) | ✔ | ✔ | Popular | Own note sent to peers (OP_FILEDESC) and published as Kad notes; others shown per file |
| Archive recovery / preview of zip/rar | ✔ | – | Legacy (drop) |
| Part file import from other clients (`PartFileConvert`) | ✔ | – | Popular (only eMule/aMule) |
| Media metadata extraction (ffprobe / own parsers) | ✔ | ✔ | Popular |

## Search

| Feature | E | A | Class |
|---|:-:|:-:|---|
| Server, global (UDP) and Kad search | ✔ | ✔ | Fundamental |
| Boolean expressions, type/size/extension/availability filters | ✔ | ✔ | Fundamental |
| Search result grouping by hash, known/downloading markers, fake/spam scoring | ✔ | ✔ | Important |
| "All networks" combined search | – | ✔ | Important |
| Persistent search history and results | – | ✔ | Popular |
| Related search, web search URL templates | ✔ | – | Legacy |

## Security & privacy

| Feature | E | A | Class |
|---|:-:|:-:|---|
| IP filter (`ipfilter.dat`, auto-update from URL) | ✔ | ✔ | Important |
| Filter LAN/private IPs, server trust policy | ✔ | ✔ | Important |
| Anti-leecher / bad-client banning, packet flood protection | ✔ | ✔ | Important |
| Chat spam filter & captcha | ✔ | ✔ | Popular |
| Message filtering, friend-only messages | ✔ | ✔ | Popular |

## UI & control

| Feature | E | A | Class |
|---|:-:|:-:|---|
| Transfers / Search / Shared / Servers / Kad / Statistics / Preferences views | ✔ | ✔ | Fundamental |
| `ed2k://` link handler, clipboard monitoring | ✔ | ✔ | Important |
| Statistics tree & graphs, Kad contact histogram | ✔ | ✔ | Important |
| Tray icon, notifications | ✔ | ✔ | Important |
| Scheduler (bandwidth & connection limits by time) | ✔ | – | Popular |
| Friends list, chat, view shared files of a peer | ✔ | ✔ | Popular |
| Web interface (remote control) | ✔ (legacy HTML) | ✔ (amuleweb, new REST Web UI) | Important |
| Daemon + remote GUI (amuled/amulegui, EC protocol) | – | ✔ | Important |
| CLI remote (amulecmd) | – | ✔ | Popular |
| Online signature, mini-mule, skins, sound/speech notifications | ✔ | partial | Legacy |
| MobileMule, SMTP notifier | ✔ | – | Legacy |
| Dark mode | ✔ (0.70+) | ✔ (3.2) | Important |
| Wizard on first start | ✔ | ✔ | Important |
| GeoIP country flags | – | ✔ | Popular |
| Localization | ✔ | ✔ | Important |
