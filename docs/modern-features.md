# Ideas for modern features

Everything here is a **proposal**: none is committed until it lands on the
[roadmap](roadmap.md). Comments and new ideas are welcome in an issue. Effort:
S ≤ 1 week, M ≤ 1 month, L > 1 month (one developer).

## Experience
| # | Feature | Value | Effort |
|---|---|---|---|
| X1 | Clean, card/table hybrid UI with light/dark/system themes and accent colors | First impression; eMule's look is the #1 complaint | (part of M4) |
| X2 | Command palette (⌘K / Ctrl+K): paste link, search, jump to view, toggle limits | Fast keyboard workflow | S |
| X3 | Smart "Add" box: accepts ed2k links, magnet links with ed2k/aich hashes, `.emulecollection`, `.torrent` detection with a helpful message | One entry point | S |
| X4 | Download detail drawer with part map, sources map (GeoIP), timeline and ETA confidence | Understand why a download is slow | M |
| X5 | Native notifications + "done" actions (open, reveal, move to library) | Modern desktop behavior | S |
| X6 | First-run wizard that tests ports, sets up UPnP/PCP, imports eMule/aMule data | Removes the LowID pain | M |
| X7 | Accessibility: full keyboard nav, screen-reader labels, high-contrast theme | Inclusive | M |

## Search
| # | Feature | Value | Effort |
|---|---|---|---|
| S1 | Unified search across servers + Kad + local library with live-merged, de-duplicated results | No more choosing networks | M |
| S2 | Result quality scoring: fake/spam detection (name variance per hash, size outliers, source counts, AICH presence, Kad notes) | Fewer fakes — **done** (name, size, extension and note checks) | M |
| S3 | Saved searches / watch lists with notifications ("auto-search every N hours") | Set and forget — **done** | S |
| S4 | Media-aware filters (resolution, codec, duration, bitrate) using metadata tags | Better finding | S |

## Transfers & bandwidth
| # | Feature | Value | Effort |
|---|---|---|---|
| T1 | Smart bandwidth: auto-detect line capacity, keep latency low (LEDBAT-like back-off when other apps need bandwidth) | "Just works" without tuning — latency part **done**, off by default (Upload SpeedSense) | M |
| T2 | Schedules with profiles (night/day/work) and a "pause when on metered / battery" rule | Laptop friendly — schedules **done** | S |
| T3 | Sequential/streaming mode with built-in preview server (HTTP range) for any player | Watch while downloading — in the web UI's own player **done** | M |
| T4 | Endgame + smart source selection (prefer fast, complete, obfuscation-capable, same-country peers) | Faster completion | M |
| T5 | Automatic post-processing: verify, move by category rules, rename templates | Library hygiene | S |

## Remote & integration
| # | Feature | Value | Effort |
|---|---|---|---|
| R1 | Web/mobile remote (PWA) from the same UI — ADR 0004 | NAS/server users | (part of M4) |
| R2 | Pairing via QR code + optional relay-free secure tunnel (e.g. WireGuard-style keys, or Tailscale guidance) | Remote access without port-forwarding headaches | M |
| R3 | Documented REST API + SSE, webhooks (**done**, also ntfy and Telegram), and a small CLI | Home-automation, scripts | S |
| R4 | Compose/Helm examples (VPN sidecar, reverse proxy), Prometheus metrics, Grafana dashboard. The Docker image itself is core scope (ADR 0008) | Self-hosters — metrics and dashboard **done** | S |
| R6 | AI assistant recipes on top of the MCP server (e.g. "find and queue the 1080p version", "why is this download stuck?") | Natural-language control | S |
| R5 | aMule EC protocol compatibility shim (use amulegui / existing mobile apps) | Ecosystem reuse | M |
| R7 | Work with Sonarr and Radarr, as an indexer and a download client ([how](#r7-sonarr-and-radarr)) | Automatic libraries on a NAS — **done** | M |

## Privacy & safety
| # | Feature | Value | Effort |
|---|---|---|---|
| P1 | Obfuscation on by default, "require obfuscation" option, encrypted remote API (TLS) | Privacy baseline | S |
| P2 | Bind-to-VPN-interface with kill switch (stop traffic if the VPN goes down) | Very popular request — **done** | S |
| P3 | Auto-updating IP filter lists from user-chosen URLs with signature/HTTPS-only fetching | Safety | S |
| P4 | Sandboxed preview / no automatic execution of downloaded files; executable-type warnings | Malware protection | S |
| P5 | Content-hash blocklists (known fakes/malware by ed2k hash), shareable | Fewer fakes | S |

## Network evolution (coordinate with aMule)
| # | Feature | Value | Effort |
|---|---|---|---|
| N1 | IPv6 sources and Kad (aMule 3.2 wire format) | Future-proof, fewer LowIDs — **done**: TCP and UDP peers, advertising, server and Kad sources, the IPv6 server callback, IPv6 IP filter lines and IGD2 pinholes; PCP pinholes not yet | L |
| N2 | NAT traversal: server-coordinated + Kad-buddy hole punching | LowID↔LowID transfers — **done**: the server-coordinated punch and the Kad buddy rendezvous, over QUIC or uTP, with the port sweep (see E10) | L |
| N3 | QUIC transport between capable peers | Congestion control, multiplexing | L |
| N4 | High ID behind a provider's shared address (CGNAT), by holding a public TCP port found with STUN | Fewer LowIDs where no router setting helps — **done** | S |

## Bridges & experiments
| # | Feature | Value | Effort |
|---|---|---|---|
| B1 | Magnet link support (`xt=urn:ed2k:`, `urn:aich:`) and generation | Interop with modern link sites | S |
| B2 | BitTorrent bridge: download torrents/magnets through an embedded engine (e.g. librqbit) in the same queue and UI | One app for both networks — **dropped**: openmule stays an eD2K/Kad client | L |
| B3 | Cross-network source matching: when a file's SHA-1/BTIH/ed2k hashes are known (e.g. from magnet links with multiple `xt`), fetch from both networks and verify per network | Faster, more resilient downloads | L |
| B4 | IPFS export/import of completed files (publish CID, fetch by CID) | Experimental bridging to content-addressed web | M |
| B5 | Local network peer discovery (mDNS) for LAN transfers at full speed | Home/office use — **done** | M |

## Sharing and network
| # | Feature | Value | Effort |
|---|---|---|---|
| E1 | Save and reload each download's best sources | Resume at speed — **done** | S |
| E2 | Upload queue that survives a restart with earned wait times | Fair to waiting peers — **done** | S |
| E3 | PowerShare: rare-file requesters first, half the slots kept for others | Spreads rare files — **done** | S |
| E4 | Country flags (DB-IP Lite) | Context on peers — **done** | S |
| E5 | Hardened Kad: one node per IP, ten per /24, public IP from two agreeing peers | Resists routing attacks — **done** | M |
| E6 | Anti-leecher protection: hash changers, aggressive askers, user rules | Fair sharing — **done** | M |
| E7 | Download validator for files finished or cancelled before | Fewer duplicates — **done** | S |
| E8 | Part selection modes: rarest, spread, sequential | Swarm health or streaming — **done** | S |
| E9 | Random ports at each start; chat spam filter | Harder to block; less spam — **done** (captchas of others are shown and answered; ours are not asked for) | S |
| E10 | NAT traversal between LowIDs (NAT-T over QUIC and uTP, as aMule speaks it) | LowID↔LowID transfers — **done**: the ed2k-server hole punch and wake keepalive, NAT callbacks through our server and the source's own (eserver, ed2k-server 0.9.86), the Kad buddy rendezvous with endpoint hints and refreshes, the direct type 6 request, the port sweep, failure frames and QUIC over IPv6 | L |

## R7: Sonarr and Radarr

Done; [the guide](guide/sonarr-radarr.md) says how to set it up. Neither program knows
eD2K, so openmule offers two interfaces they already use: a **Torznab** indexer to search
(`/torznab/api`), and the **aria2** remote control (XML-RPC, `/rpc/<program>`) to download. Only
the interfaces: no BitTorrent inside. The eD2K hash travels in a magnet link, padded to the
length of a BitTorrent hash.

Why aria2, of the download clients both programs support:

| | aria2 | qBittorrent | SABnzbd |
| --- | --- | --- | --- |
| A download that fails is replaced by another release | Yes | No, only a warning | Yes |
| The file stays shared after the import | Yes, hard link or copy | Yes, hard link or copy | No, it is moved |
| Releases compared by number of sources | Yes | Yes | No, by age |

Tried on macOS with Sonarr 4.0.20 and Radarr 7.1.2, from the search to the import. Of the names
real eD2K searches gave for one episode and three films, the programs recognised about three
quarters for the episode and half for the films; most of the others lack the year.

Not done: music and books (Lidarr, Readarr), a setting for how long a download may go without
receiving anything, and offering films whose name has no year (they could be a remake).
