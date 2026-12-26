# Configuration

Almost everything can be changed in **Settings**, which has a search box. This page lists the
keys of `openmule.toml`, for servers and containers.

- The file is in the [data folder](updates.md). Edit it with openmule stopped.
- Every key with a single value can also be an environment variable: `OPENMULE_` and the key in
  capitals, such as `OPENMULE_TCP_PORT=5000`. Lists of folders are separated by commas. Variables
  win over the file.
- `openmuled print-config` shows all the settings in use.

## General

| Key | Default | What |
|---|---|---|
| `nick` | `openmule user` | your name on the network |
| `auto_connect` | `true` | connect when it starts |
| `check_updates` | `true` | look for a new version once a day |
| `keep_awake` | `false` | keep the computer awake while files are moving (desktop app) |
| `countries` | `true` | show the country of each user; downloads [DB-IP](https://db-ip.com)'s free list (CC BY 4.0) once a month |

## Folders and sharing

| Key | Default | What |
|---|---|---|
| `data_dir` | [depends on the system](updates.md) | settings, identity and lists |
| `incoming_dir`, `temp_dir` | `Incoming` and `Temp` in the data folder | finished and unfinished downloads |
| `shared_dirs` | | other folders to share |
| `powershare_auto` | `true` | serve rare files first |
| `chunk_selection` | `rarest` | which parts to download first: `rarest`, `spread` or `sequential` |

## Speed

| Key | Default | What |
|---|---|---|
| `max_download_kbps`, `max_upload_kbps` | `0` | limits in KB/s; `0` is none |
| `speed_sense` | `false` | upload slower when the connection gets slow, like eMule's Upload SpeedSense; pings STUN servers of Cloudflare and Google |
| `upload_slots` | `4` | how many people you upload to at once |
| `max_connections` | `200` | open connections |

## Network

| Key | Default | What |
|---|---|---|
| `tcp_port`, `udp_port` | `4662`, `4672` | ports |
| `random_ports` | `false` | new ports at every start |
| `upnp` | `true` | open the ports on the router |
| `stun` | `true` | get a public port behind a provider's shared address (CGNAT), with a STUN server |
| `kad` | `true` | use Kad |
| `obfuscation` | `true` | hide the traffic from simple filters |
| `require_obfuscation` | `false` | refuse clients that don't |
| `nat_traversal` | `true` | connect Low IDs to each other |
| `ipv6` | `true` | use IPv6 |
| `ipv6_advertise` | `verified` | give others your IPv6: `verified`, `always` or `never` |
| `lan_discovery` | `false` | find openmule on the local network |
| `bind_address` | | IPv4 address that all traffic uses, such as a VPN's |
| `proxy` | | `socks5://[user:password@]host:port` or `http://…` |
| `server_met_url`, `nodes_dat_url` | | where the server list and the Kad contacts come from |

## Protection

| Key | Default | What |
|---|---|---|
| `protection` | `true` | protection from leechers |
| `message_filter` | `true` | spam filter for messages |
| `friends_only_messages` | `false` | take messages from friends only |
| `show_shares` | `nobody` | who can see the list of your shared files: `nobody`, `friends` or `everybody` |
| `download_validator` | `true` | ask before downloading a file again |

## Remote access

| Key | Default | What |
|---|---|---|
| `api_bind` | `127.0.0.1:4680` | where the web UI and the API listen |
| `api_token` | | main token; one is made if other devices can connect |
| `web_dir` | `ui/dist` | folder of the web UI |

## Lists

These go at the end of the file, and each can be repeated:

```toml
[[categories]]
name = "Films"
incoming_dir = "/data/films"

[[profiles]]
name = "Night"
max_upload_kbps = 0
max_download_kbps = 0
upload_slots = 8
max_connections = 400

[[schedule]]
profile = "Night"
from = "23:00"
to = "08:00"
days = [1, 2, 3, 4, 5]  # 1 = Monday … 7 = Sunday; leave it out for every day

[[leecher_rules]]
field = "software"    # or "nick"
pattern = "badmod"
action = "no_upload"  # ban, no_upload or low_score

[[api_tokens]]
name = "Grafana"
token = "a long random text"
scope = "read"        # read, control or admin
```

[Saved searches](searching.md) and [messages](notifications.md) have their own sections.
