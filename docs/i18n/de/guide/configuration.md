# Konfiguration

Fast alles lässt sich unter **Einstellungen** ändern; dort gibt es auch ein Suchfeld. Diese Seite listet
die Schlüssel der `openmule.toml` auf, für Server und Container.

- Die Datei liegt im [Datenordner](updates.md). Bearbeite sie, wenn openmule nicht läuft.
- Jeder Schlüssel mit einem einzelnen Wert geht auch als Umgebungsvariable: `OPENMULE_` und der
  Schlüssel in Großbuchstaben, etwa `OPENMULE_TCP_PORT=5000`. Ordnerlisten trennst du mit Kommas.
  Variablen haben Vorrang vor der Datei.
- `openmuled print-config` zeigt alle verwendeten Einstellungen.

## Allgemein

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `nick` | `openmule user` | dein Name im Netzwerk |
| `auto_connect` | `true` | beim Start verbinden |
| `check_updates` | `true` | einmal am Tag nach einer neuen Version suchen |
| `keep_awake` | `false` | den Computer wach halten, solange Dateien übertragen werden (Desktop-App) |
| `countries` | `true` | das Land jedes Nutzers zeigen; lädt einmal im Monat die freie Liste von [DB-IP](https://db-ip.com) (CC BY 4.0) |

## Ordner und Teilen

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `data_dir` | [je nach System](updates.md) | Einstellungen, Identität und Listen |
| `incoming_dir`, `temp_dir` | `Incoming` und `Temp` im Datenordner | fertige und unfertige Downloads |
| `shared_dirs` | | weitere Ordner, die du freigibst |
| `powershare_auto` | `true` | seltene Dateien zuerst bedienen |
| `chunk_selection` | `rarest` | welche Teile zuerst: `rarest`, `spread` oder `sequential` |

## Tempo

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `max_download_kbps`, `max_upload_kbps` | `0` | Limits in KB/s; `0` ist keins |
| `speed_sense` | `false` | langsamer hochladen, wenn die Verbindung langsam wird, wie Upload SpeedSense in eMule; sendet Pings an STUN-Server von Cloudflare und Google |
| `upload_slots` | `4` | an wie viele du gleichzeitig sendest |
| `max_connections` | `200` | offene Verbindungen |

## Netzwerk

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `tcp_port`, `udp_port` | `4662`, `4672` | Ports |
| `random_ports` | `false` | bei jedem Start neue Ports |
| `upnp` | `true` | die Ports am Router öffnen |
| `stun` | `true` | hinter einer geteilten Adresse des Anbieters (CGNAT) einen öffentlichen Port bekommen, mit einem STUN-Server |
| `kad` | `true` | Kad nutzen |
| `obfuscation` | `true` | den Verkehr vor einfachen Filtern verbergen |
| `require_obfuscation` | `false` | Clients ablehnen, die das nicht tun |
| `nat_traversal` | `true` | Nutzer mit Low ID miteinander verbinden |
| `ipv6` | `true` | IPv6 nutzen |
| `ipv6_advertise` | `verified` | anderen deine IPv6 geben: `verified`, `always` oder `never` |
| `lan_discovery` | `false` | openmule im lokalen Netzwerk finden |
| `bind_address` | | IPv4-Adresse für den gesamten Verkehr, etwa die eines VPN |
| `proxy` | | `socks5://[user:password@]host:port` oder `http://…` |
| `server_met_url`, `nodes_dat_url` | | woher Serverliste und Kad-Kontakte kommen |

## Schutz

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `protection` | `true` | Schutz vor Leechern |
| `message_filter` | `true` | Spamfilter für Nachrichten |
| `friends_only_messages` | `false` | nur Nachrichten von Freunden annehmen |
| `show_shares` | `nobody` | wer die Liste deiner freigegebenen Dateien sehen darf: `nobody` (niemand), `friends` (Freunde) oder `everybody` (alle) |
| `download_validator` | `true` | fragen, bevor eine Datei erneut geladen wird |

## Fernzugriff

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `api_bind` | `127.0.0.1:4680` | wo Weboberfläche und API lauschen |
| `api_token` | | Haupttoken; es wird eins erzeugt, wenn andere Geräte sich verbinden können |
| `web_dir` | `ui/dist` | Ordner der Weboberfläche |

## Listen

Sie stehen am Ende der Datei, und jede darf mehrfach vorkommen:

```toml
[[categories]]
name = "Filme"
incoming_dir = "/data/films"

[[profiles]]
name = "Nacht"
max_upload_kbps = 0
max_download_kbps = 0
upload_slots = 8
max_connections = 400

[[schedule]]
profile = "Night"
from = "23:00"
to = "08:00"
days = [1, 2, 3, 4, 5]  # 1 = Montag … 7 = Sonntag; ohne diese Zeile jeden Tag

[[leecher_rules]]
field = "software"    # oder "nick"
pattern = "badmod"
action = "no_upload"  # ban, no_upload oder low_score

[[api_tokens]]
name = "Grafana"
token = "ein langer zufälliger Text"
scope = "read"        # read, control oder admin
```

[Gespeicherte Suchen](searching.md) und [Nachrichten](notifications.md) haben eigene Abschnitte.
