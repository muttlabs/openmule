# API y monitorización

La interfaz web usa una API REST que tú también puedes usar, en `http://<host>:4680/api/v1`. Habla
JSON.

## Autenticación

Envía un [token](remote-access.md) en la cabecera `Authorization: Bearer <token>`. Donde no puedas
poner cabeceras, también vale `?token=<token>`. Los programas del mismo equipo no lo necesitan,
salvo que pongas un token principal.

```sh
curl -H "Authorization: Bearer $TOKEN" http://nas.local:4680/api/v1/status

curl -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"link": "ed2k://|file|…|/"}' http://nas.local:4680/api/v1/links
```

## Rutas principales

| Ruta | Qué hace |
|---|---|
| `GET /status` | conexión, velocidades, totales y problemas |
| `POST /links` | añadir cualquier enlace `ed2k://`: `{"link": "…"}` |
| `POST /searches` | buscar: `{"text": "…"}`; devuelve un `id` |
| `GET /searches/{id}` | sus resultados |
| `GET /downloads`, `GET /downloads/{hash}` | descargas |
| `POST /downloads/{hash}/pause`, `…/resume` | pausar y reanudar |
| `DELETE /downloads/{hash}` | cancelar, borrando lo descargado |
| `PUT /downloads/{hash}/priority` | `{"priority": "low"}`, `normal`, `high` o `auto` |
| `PUT /downloads/{hash}/category` | `{"category": "…"}` |
| `GET /library`, `GET /uploads` | archivos compartidos; subidas y cola |
| `GET /people` | amigos y conversaciones; requiere permisos de control |
| `POST /people/{user}/messages` | enviar un mensaje: `{"text": "…"}` |
| `POST /people/{user}/browse` | sus archivos compartidos; devuelve el `id` de una búsqueda |
| `GET /stats` | totales, gráficas de velocidad, programas y países |
| `GET /diagnosis`, `POST /diagnosis` | si los demás pueden llegar a ti y qué hacer; probar otra vez |
| `GET /servers`, `POST /servers/connect` | servidores |
| `POST /profiles/{name}/use` | cambiar el perfil de velocidad |
| `GET /config`, `PUT /config` | ajustes; cambiarlos necesita todos los permisos |
| `GET /backup`, `POST /restore` | guardar y restaurar una copia (un ZIP); requiere todos los permisos |
| `GET /events` | eventos en directo (server-sent events) |

Los errores llegan con un código 4xx y un mensaje. Un archivo que ya terminaste o cancelaste recibe
un 409; envía `"force": true` para seguir. La lista completa está en
[el código fuente](../../../../crates/openmule-api/src/lib.rs).

`GET /healthz`, fuera de `/api/v1`, responde `ok` sin token.

## Prometheus y Grafana

`GET /metrics`, también fuera de `/api/v1`, da velocidades, totales, conexiones, descargas por
estado y el estado de las redes. Basta un token que solo pueda mirar:

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[docker/grafana-dashboard.json](../../../../docker/grafana-dashboard.json) es un panel listo para importar en
Grafana.
