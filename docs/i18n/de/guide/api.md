# API und Überwachung

Die Weboberfläche nutzt eine REST-API, die auch dir offensteht, unter `http://<host>:4680/api/v1`. Sie
spricht JSON.

## Anmeldung

Schicke ein [Token](remote-access.md) im Header `Authorization: Bearer <token>`. Wo du keine Header
setzen kannst, geht auch `?token=<token>`. Programme auf demselben Gerät brauchen keins, außer du
setzt ein Haupttoken.

```sh
curl -H "Authorization: Bearer $TOKEN" http://nas.local:4680/api/v1/status

curl -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"link": "ed2k://|file|…|/"}' http://nas.local:4680/api/v1/links
```

## Wichtigste Routen

| Route | Wirkung |
|---|---|
| `GET /status` | Verbindung, Tempo, Summen und Probleme |
| `POST /links` | jeden `ed2k://`-Link hinzufügen: `{"link": "…"}` |
| `POST /searches` | suchen: `{"text": "…"}`; liefert eine `id` |
| `GET /searches/{id}` | ihre Ergebnisse |
| `GET /downloads`, `GET /downloads/{hash}` | Downloads |
| `POST /downloads/{hash}/pause`, `…/resume` | anhalten und fortsetzen |
| `DELETE /downloads/{hash}` | abbrechen und das Geladene löschen |
| `PUT /downloads/{hash}/priority` | `{"priority": "low"}`, `normal`, `high` oder `auto` |
| `PUT /downloads/{hash}/category` | `{"category": "…"}` |
| `GET /library`, `GET /uploads` | freigegebene Dateien; Uploads und Warteschlange |
| `GET /people` | Freunde und Unterhaltungen; braucht Steuerungsrechte |
| `POST /people/{user}/messages` | eine Nachricht senden: `{"text": "…"}` |
| `POST /people/{user}/browse` | die freigegebenen Dateien; gibt die `id` einer Suche zurück |
| `GET /stats` | Summen, Tempokurven, Programme und Länder |
| `GET /diagnosis`, `POST /diagnosis` | ob andere dich erreichen und was zu tun ist; erneut prüfen |
| `GET /servers`, `POST /servers/connect` | Server |
| `POST /profiles/{name}/use` | Tempoprofil wechseln |
| `GET /config`, `PUT /config` | Einstellungen; ändern braucht alle Rechte |
| `GET /backup`, `POST /restore` | Sicherung (ZIP) speichern und wiederherstellen; braucht volle Rechte |
| `GET /events` | Ereignisse live (Server-Sent Events) |

Fehler kommen mit einem 4xx-Code und einer Meldung. Eine Datei, die du schon fertiggestellt oder
abgebrochen hast, bekommt einen 409; schicke `"force": true`, um fortzufahren. Die vollständige Liste
steht im [Quellcode](../../../../crates/openmule-api/src/lib.rs).

`GET /healthz`, außerhalb von `/api/v1`, antwortet ohne Token mit `ok`.

## Prometheus und Grafana

`GET /metrics`, ebenfalls außerhalb von `/api/v1`, liefert Tempo, Summen, Verbindungen, Downloads nach
Zustand und den Stand der Netze. Ein Token, das nur ansehen darf, genügt:

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[docker/grafana-dashboard.json](../../../../docker/grafana-dashboard.json) ist ein fertiges Dashboard zum
Importieren in Grafana.
