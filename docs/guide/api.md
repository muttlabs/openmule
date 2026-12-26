# API and monitoring

The web UI uses a REST API that you can use too, under `http://<host>:4680/api/v1`. It speaks JSON.

## Authentication

Send a [token](remote-access.md) in the header `Authorization: Bearer <token>`. Where you can't set
headers, `?token=<token>` works too. Programs on the same machine need none, unless you set a main
token.

```sh
curl -H "Authorization: Bearer $TOKEN" http://nas.local:4680/api/v1/status

curl -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"link": "ed2k://|file|…|/"}' http://nas.local:4680/api/v1/links
```

## Main routes

| Route | What |
|---|---|
| `GET /status` | connection, speeds, totals and problems |
| `POST /links` | add any `ed2k://` link: `{"link": "…"}` |
| `POST /searches` | search: `{"text": "…"}`; returns an `id` |
| `GET /searches/{id}` | its results |
| `GET /downloads`, `GET /downloads/{hash}` | downloads |
| `POST /downloads/{hash}/pause`, `…/resume` | pause and resume |
| `DELETE /downloads/{hash}` | cancel, deleting what was downloaded |
| `PUT /downloads/{hash}/priority` | `{"priority": "low"}`, `normal`, `high` or `auto` |
| `PUT /downloads/{hash}/category` | `{"category": "…"}` |
| `GET /library`, `GET /uploads` | shared files; uploads and queue |
| `GET /people` | friends and conversations; needs control rights |
| `POST /people/{user}/messages` | send a message: `{"text": "…"}` |
| `POST /people/{user}/browse` | their shared files; returns the `id` of a search |
| `GET /stats` | totals, speed graphs, programs and countries |
| `GET /diagnosis`, `POST /diagnosis` | whether others can reach you and what to do; test again |
| `GET /servers`, `POST /servers/connect` | servers |
| `POST /profiles/{name}/use` | change the speed profile |
| `GET /config`, `PUT /config` | settings; changing them needs full rights |
| `GET /backup`, `POST /restore` | save and restore a backup (a ZIP); needs full rights |
| `GET /events` | live events (server-sent events) |

Errors come with a 4xx code and a message. A file that you finished or cancelled before gets a
409; send `"force": true` to go on. The complete list is in
[the source code](../../crates/openmule-api/src/lib.rs).

`GET /healthz`, outside `/api/v1`, answers `ok` without a token.

## Prometheus and Grafana

`GET /metrics`, also outside `/api/v1`, gives speeds, totals, connections, downloads by state and
the state of the networks. A token that can only look is enough:

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[docker/grafana-dashboard.json](../../docker/grafana-dashboard.json) is a dashboard ready to import in
Grafana.
