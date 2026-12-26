# Configuración

Casi todo se puede cambiar en **Ajustes**, que tiene un buscador. Esta página lista las claves
de `openmule.toml`, para servidores y contenedores.

- El archivo está en la [carpeta de datos](updates.md). Edítalo con openmule parado.
- Toda clave con un solo valor puede ser también una variable de entorno: `OPENMULE_` y la clave en
  mayúsculas, como `OPENMULE_TCP_PORT=5000`. Las listas de carpetas se separan con comas. Las
  variables mandan sobre el archivo.
- `openmuled print-config` muestra todos los ajustes en uso.

## General

| Clave | Por defecto | Qué es |
|---|---|---|
| `nick` | `openmule user` | tu nombre en la red |
| `auto_connect` | `true` | conectar al arrancar |
| `check_updates` | `true` | buscar una versión nueva una vez al día |
| `keep_awake` | `false` | mantener el ordenador despierto mientras se transfieren archivos (app de escritorio) |
| `countries` | `true` | mostrar el país de cada usuario; descarga la lista gratuita de [DB-IP](https://db-ip.com) (CC BY 4.0) una vez al mes |

## Carpetas y compartir

| Clave | Por defecto | Qué es |
|---|---|---|
| `data_dir` | [depende del sistema](updates.md) | ajustes, identidad y listas |
| `incoming_dir`, `temp_dir` | `Incoming` y `Temp` en la carpeta de datos | descargas terminadas y a medias |
| `shared_dirs` | | otras carpetas que compartir |
| `powershare_auto` | `true` | servir antes los archivos raros |
| `chunk_selection` | `rarest` | qué partes bajar primero: `rarest`, `spread` o `sequential` |

## Velocidad

| Clave | Por defecto | Qué es |
|---|---|---|
| `max_download_kbps`, `max_upload_kbps` | `0` | límites en KB/s; `0` es sin límite |
| `speed_sense` | `false` | subir más despacio cuando la conexión se vuelve lenta, como el Upload SpeedSense de eMule; envía pings a servidores STUN de Cloudflare y Google |
| `upload_slots` | `4` | a cuánta gente subes a la vez |
| `max_connections` | `200` | conexiones abiertas |

## Red

| Clave | Por defecto | Qué es |
|---|---|---|
| `tcp_port`, `udp_port` | `4662`, `4672` | puertos |
| `random_ports` | `false` | puertos nuevos en cada arranque |
| `upnp` | `true` | abrir los puertos en el router |
| `stun` | `true` | obtener un puerto público tras la dirección compartida del proveedor (CGNAT), con un servidor STUN |
| `kad` | `true` | usar Kad |
| `obfuscation` | `true` | ocultar el tráfico a filtros simples |
| `require_obfuscation` | `false` | rechazar a los clientes que no lo hacen |
| `nat_traversal` | `true` | conectar entre sí a usuarios con ID baja |
| `ipv6` | `true` | usar IPv6 |
| `ipv6_advertise` | `verified` | dar tu IPv6 a los demás: `verified`, `always` o `never` |
| `lan_discovery` | `false` | encontrar openmule en la red local |
| `bind_address` | | dirección IPv4 que usa todo el tráfico, como la de una VPN |
| `proxy` | | `socks5://[user:password@]host:port` o `http://…` |
| `server_met_url`, `nodes_dat_url` | | de dónde salen la lista de servidores y los contactos de Kad |

## Protección

| Clave | Por defecto | Qué es |
|---|---|---|
| `protection` | `true` | protección contra leechers |
| `message_filter` | `true` | filtro de spam de los mensajes |
| `friends_only_messages` | `false` | aceptar solo mensajes de amigos |
| `show_shares` | `nobody` | quién puede ver la lista de tus archivos compartidos: `nobody` (nadie), `friends` (amigos) o `everybody` (todos) |
| `download_validator` | `true` | preguntar antes de volver a descargar un archivo |

## Acceso remoto

| Clave | Por defecto | Qué es |
|---|---|---|
| `api_bind` | `127.0.0.1:4680` | dónde escuchan la interfaz web y la API |
| `api_token` | | token principal; se crea uno si otros dispositivos pueden conectarse |
| `web_dir` | `ui/dist` | carpeta de la interfaz web |

## Listas

Van al final del archivo, y cada una se puede repetir:

```toml
[[categories]]
name = "Películas"
incoming_dir = "/data/films"

[[profiles]]
name = "Noche"
max_upload_kbps = 0
max_download_kbps = 0
upload_slots = 8
max_connections = 400

[[schedule]]
profile = "Night"
from = "23:00"
to = "08:00"
days = [1, 2, 3, 4, 5]  # 1 = lunes … 7 = domingo; sin esta línea, todos los días

[[leecher_rules]]
field = "software"    # o "nick"
pattern = "badmod"
action = "no_upload"  # ban, no_upload o low_score

[[api_tokens]]
name = "Grafana"
token = "un texto largo al azar"
scope = "read"        # read, control o admin
```

Las [búsquedas guardadas](searching.md) y los [mensajes](notifications.md) tienen sus propias
secciones.
