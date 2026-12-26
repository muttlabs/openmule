# Configurazione

Quasi tutto si può cambiare in **Impostazioni**, che ha un campo di ricerca. Questa pagina elenca le
chiavi di `openmule.toml`, per server e container.

- Il file è nella [cartella dei dati](updates.md). Modificalo con openmule fermo.
- Ogni chiave con un solo valore può essere anche una variabile d’ambiente: `OPENMULE_` e la chiave in
  maiuscolo, come `OPENMULE_TCP_PORT=5000`. Gli elenchi di cartelle si separano con virgole. Le
  variabili prevalgono sul file.
- `openmuled print-config` mostra tutte le impostazioni in uso.

## Generali

| Chiave | Predefinito | Cosa fa |
|---|---|---|
| `nick` | `openmule user` | il tuo nome sulla rete |
| `auto_connect` | `true` | connettersi all’avvio |
| `check_updates` | `true` | cercare una nuova versione una volta al giorno |
| `keep_awake` | `false` | tenere sveglio il computer durante i trasferimenti (app desktop) |
| `countries` | `true` | mostrare il paese di ogni utente; scarica l’elenco gratuito di [DB-IP](https://db-ip.com) (CC BY 4.0) una volta al mese |

## Cartelle e condivisione

| Chiave | Predefinito | Cosa fa |
|---|---|---|
| `data_dir` | [dipende dal sistema](updates.md) | impostazioni, identità ed elenchi |
| `incoming_dir`, `temp_dir` | `Incoming` e `Temp` nella cartella dei dati | download completati e incompleti |
| `shared_dirs` | | altre cartelle da condividere |
| `powershare_auto` | `true` | servire prima i file rari |
| `chunk_selection` | `rarest` | quali parti scaricare prima: `rarest`, `spread` o `sequential` |

## Velocità

| Chiave | Predefinito | Cosa fa |
|---|---|---|
| `max_download_kbps`, `max_upload_kbps` | `0` | limiti in KB/s; `0` è nessuno |
| `speed_sense` | `false` | rallentare gli upload quando la connessione diventa lenta, come l’Upload SpeedSense di eMule; invia ping a server STUN di Cloudflare e Google |
| `upload_slots` | `4` | a quante persone invii insieme |
| `max_connections` | `200` | connessioni aperte |

## Rete

| Chiave | Predefinito | Cosa fa |
|---|---|---|
| `tcp_port`, `udp_port` | `4662`, `4672` | porte |
| `random_ports` | `false` | porte nuove a ogni avvio |
| `upnp` | `true` | aprire le porte sul router |
| `stun` | `true` | ottenere una porta pubblica dietro un indirizzo condiviso dell’operatore (CGNAT), con un server STUN |
| `kad` | `true` | usare Kad |
| `obfuscation` | `true` | nascondere il traffico ai filtri semplici |
| `require_obfuscation` | `false` | rifiutare i client che non lo fanno |
| `nat_traversal` | `true` | collegare tra loro gli utenti con Low ID |
| `ipv6` | `true` | usare IPv6 |
| `ipv6_advertise` | `verified` | dare agli altri il tuo IPv6: `verified`, `always` o `never` |
| `lan_discovery` | `false` | trovare openmule sulla rete locale |
| `bind_address` | | indirizzo IPv4 usato da tutto il traffico, come quello di una VPN |
| `proxy` | | `socks5://[user:password@]host:port` o `http://…` |
| `server_met_url`, `nodes_dat_url` | | da dove vengono l’elenco dei server e i contatti Kad |

## Protezione

| Chiave | Predefinito | Cosa fa |
|---|---|---|
| `protection` | `true` | protezione dai leecher |
| `message_filter` | `true` | filtro antispam dei messaggi |
| `friends_only_messages` | `false` | accettare solo messaggi dagli amici |
| `show_shares` | `nobody` | chi può vedere la lista dei tuoi file condivisi: `nobody` (nessuno), `friends` (amici) o `everybody` (tutti) |
| `download_validator` | `true` | chiedere prima di riscaricare un file |

## Accesso remoto

| Chiave | Predefinito | Cosa fa |
|---|---|---|
| `api_bind` | `127.0.0.1:4680` | dove ascoltano l’interfaccia web e l’API |
| `api_token` | | token principale; ne viene creato uno se altri dispositivi possono connettersi |
| `web_dir` | `ui/dist` | cartella dell’interfaccia web |

## Elenchi

Vanno alla fine del file, e ognuno si può ripetere:

```toml
[[categories]]
name = "Film"
incoming_dir = "/data/films"

[[profiles]]
name = "Notte"
max_upload_kbps = 0
max_download_kbps = 0
upload_slots = 8
max_connections = 400

[[schedule]]
profile = "Night"
from = "23:00"
to = "08:00"
days = [1, 2, 3, 4, 5]  # 1 = lunedì … 7 = domenica; senza questa riga, ogni giorno

[[leecher_rules]]
field = "software"    # o "nick"
pattern = "badmod"
action = "no_upload"  # ban, no_upload o low_score

[[api_tokens]]
name = "Grafana"
token = "un testo lungo e casuale"
scope = "read"        # read, control o admin
```

Le [ricerche salvate](searching.md) e i [messaggi](notifications.md) hanno le loro sezioni.
