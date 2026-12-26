# Configuration

Presque tout se change dans **Réglages**, qui a un champ de recherche. Cette page liste les clés
d’`openmule.toml`, pour les serveurs et les conteneurs.

- Le fichier est dans le [dossier de données](updates.md). Modifiez-le quand openmule est arrêté.
- Toute clé à valeur unique peut aussi être une variable d’environnement : `OPENMULE_` et la clé en
  majuscules, comme `OPENMULE_TCP_PORT=5000`. Les listes de dossiers se séparent par des virgules.
  Les variables l’emportent sur le fichier.
- `openmuled print-config` montre tous les réglages utilisés.

## Général

| Clé | Par défaut | Rôle |
|---|---|---|
| `nick` | `openmule user` | votre nom sur le réseau |
| `auto_connect` | `true` | se connecter au démarrage |
| `check_updates` | `true` | chercher une nouvelle version une fois par jour |
| `keep_awake` | `false` | garder l’ordinateur éveillé pendant les transferts (application de bureau) |
| `countries` | `true` | montrer le pays de chaque utilisateur ; télécharge la liste gratuite de [DB-IP](https://db-ip.com) (CC BY 4.0) une fois par mois |

## Dossiers et partage

| Clé | Par défaut | Rôle |
|---|---|---|
| `data_dir` | [dépend du système](updates.md) | réglages, identité et listes |
| `incoming_dir`, `temp_dir` | `Incoming` et `Temp` dans le dossier de données | téléchargements terminés et inachevés |
| `shared_dirs` | | autres dossiers à partager |
| `powershare_auto` | `true` | servir d’abord les fichiers rares |
| `chunk_selection` | `rarest` | parties à télécharger d’abord : `rarest`, `spread` ou `sequential` |

## Vitesse

| Clé | Par défaut | Rôle |
|---|---|---|
| `max_download_kbps`, `max_upload_kbps` | `0` | limites en Ko/s ; `0` = aucune |
| `speed_sense` | `false` | envoyer plus lentement quand la connexion devient lente, comme l’Upload SpeedSense d’eMule ; envoie des pings à des serveurs STUN de Cloudflare et Google |
| `upload_slots` | `4` | à combien de personnes vous envoyez à la fois |
| `max_connections` | `200` | connexions ouvertes |

## Réseau

| Clé | Par défaut | Rôle |
|---|---|---|
| `tcp_port`, `udp_port` | `4662`, `4672` | ports |
| `random_ports` | `false` | nouveaux ports à chaque démarrage |
| `upnp` | `true` | ouvrir les ports sur le routeur |
| `stun` | `true` | obtenir un port public derrière une adresse partagée du fournisseur (CGNAT), avec un serveur STUN |
| `kad` | `true` | utiliser Kad |
| `obfuscation` | `true` | cacher le trafic aux filtres simples |
| `require_obfuscation` | `false` | refuser les clients qui ne le font pas |
| `nat_traversal` | `true` | relier entre eux les utilisateurs en Low ID |
| `ipv6` | `true` | utiliser IPv6 |
| `ipv6_advertise` | `verified` | donner votre IPv6 aux autres : `verified`, `always` ou `never` |
| `lan_discovery` | `false` | trouver openmule sur le réseau local |
| `bind_address` | | adresse IPv4 utilisée par tout le trafic, comme celle d’un VPN |
| `proxy` | | `socks5://[user:password@]host:port` ou `http://…` |
| `server_met_url`, `nodes_dat_url` | | d’où viennent la liste des serveurs et les contacts Kad |

## Protection

| Clé | Par défaut | Rôle |
|---|---|---|
| `protection` | `true` | protection contre les leechers |
| `message_filter` | `true` | filtre anti-spam des messages |
| `friends_only_messages` | `false` | n’accepter que les messages des amis |
| `show_shares` | `nobody` | qui peut voir la liste de vos fichiers partagés : `nobody` (personne), `friends` (amis) ou `everybody` (tout le monde) |
| `download_validator` | `true` | demander avant de retélécharger un fichier |

## Accès à distance

| Clé | Par défaut | Rôle |
|---|---|---|
| `api_bind` | `127.0.0.1:4680` | où écoutent l’interface web et l’API |
| `api_token` | | jeton principal ; il en est créé un si d’autres appareils peuvent se connecter |
| `web_dir` | `ui/dist` | dossier de l’interface web |

## Listes

Elles vont à la fin du fichier, et chacune peut être répétée :

```toml
[[categories]]
name = "Films"
incoming_dir = "/data/films"

[[profiles]]
name = "Nuit"
max_upload_kbps = 0
max_download_kbps = 0
upload_slots = 8
max_connections = 400

[[schedule]]
profile = "Night"
from = "23:00"
to = "08:00"
days = [1, 2, 3, 4, 5]  # 1 = lundi … 7 = dimanche ; sans cette ligne, tous les jours

[[leecher_rules]]
field = "software"    # ou "nick"
pattern = "badmod"
action = "no_upload"  # ban, no_upload ou low_score

[[api_tokens]]
name = "Grafana"
token = "un long texte au hasard"
scope = "read"        # read, control ou admin
```

Les [recherches enregistrées](searching.md) et les [messages](notifications.md) ont leurs propres
sections.
