# API e monitoraggio

L’interfaccia web usa un’API REST che puoi usare anche tu, in `http://<host>:4680/api/v1`. Parla JSON.

## Autenticazione

Invia un [token](remote-access.md) nell’intestazione `Authorization: Bearer <token>`. Dove non puoi
impostare intestazioni, va bene anche `?token=<token>`. I programmi sulla stessa macchina non ne hanno
bisogno, a meno che tu non imposti un token principale.

```sh
curl -H "Authorization: Bearer $TOKEN" http://nas.local:4680/api/v1/status

curl -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"link": "ed2k://|file|…|/"}' http://nas.local:4680/api/v1/links
```

## Percorsi principali

| Percorso | Cosa fa |
|---|---|
| `GET /status` | connessione, velocità, totali e problemi |
| `POST /links` | aggiungere qualsiasi link `ed2k://`: `{"link": "…"}` |
| `POST /searches` | cercare: `{"text": "…"}`; restituisce un `id` |
| `GET /searches/{id}` | i suoi risultati |
| `GET /downloads`, `GET /downloads/{hash}` | download |
| `POST /downloads/{hash}/pause`, `…/resume` | mettere in pausa e riprendere |
| `DELETE /downloads/{hash}` | annullare, eliminando quanto scaricato |
| `PUT /downloads/{hash}/priority` | `{"priority": "low"}`, `normal`, `high` o `auto` |
| `PUT /downloads/{hash}/category` | `{"category": "…"}` |
| `GET /library`, `GET /uploads` | file condivisi; invii e coda |
| `GET /people` | amici e conversazioni; richiede i permessi di controllo |
| `POST /people/{user}/messages` | inviare un messaggio: `{"text": "…"}` |
| `POST /people/{user}/browse` | i suoi file condivisi; restituisce l’`id` di una ricerca |
| `GET /stats` | totali, grafici di velocità, programmi e paesi |
| `GET /diagnosis`, `POST /diagnosis` | se gli altri possono raggiungerti e cosa fare; prova di nuovo |
| `GET /servers`, `POST /servers/connect` | server |
| `POST /profiles/{name}/use` | cambiare il profilo di velocità |
| `GET /config`, `PUT /config` | impostazioni; cambiarle richiede tutti i permessi |
| `GET /backup`, `POST /restore` | salvare e ripristinare un backup (uno ZIP); servono tutti i diritti |
| `GET /events` | eventi in diretta (server-sent events) |

Gli errori arrivano con un codice 4xx e un messaggio. Un file che avevi già completato o annullato
riceve un 409; invia `"force": true` per proseguire. L’elenco completo è nel
[codice sorgente](../../../../crates/openmule-api/src/lib.rs).

`GET /healthz`, fuori da `/api/v1`, risponde `ok` senza token.

## Prometheus e Grafana

`GET /metrics`, anch’esso fuori da `/api/v1`, dà velocità, totali, connessioni, download per stato e lo
stato delle reti. Basta un token di sola consultazione:

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[docker/grafana-dashboard.json](../../../../docker/grafana-dashboard.json) è una dashboard pronta da importare in
Grafana.
