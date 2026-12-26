# API et supervision

L’interface web utilise une API REST que vous pouvez utiliser aussi, sous
`http://<host>:4680/api/v1`. Elle parle JSON.

## Authentification

Envoyez un [jeton](remote-access.md) dans l’en-tête `Authorization: Bearer <token>`. Là où vous ne
pouvez pas ajouter d’en-tête, `?token=<token>` marche aussi. Les programmes de la même machine n’en
ont pas besoin, sauf si vous définissez un jeton principal.

```sh
curl -H "Authorization: Bearer $TOKEN" http://nas.local:4680/api/v1/status

curl -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"link": "ed2k://|file|…|/"}' http://nas.local:4680/api/v1/links
```

## Routes principales

| Route | Effet |
|---|---|
| `GET /status` | connexion, vitesses, totaux et problèmes |
| `POST /links` | ajouter n’importe quel lien `ed2k://` : `{"link": "…"}` |
| `POST /searches` | chercher : `{"text": "…"}` ; renvoie un `id` |
| `GET /searches/{id}` | ses résultats |
| `GET /downloads`, `GET /downloads/{hash}` | téléchargements |
| `POST /downloads/{hash}/pause`, `…/resume` | mettre en pause et reprendre |
| `DELETE /downloads/{hash}` | annuler, en effaçant ce qui a été téléchargé |
| `PUT /downloads/{hash}/priority` | `{"priority": "low"}`, `normal`, `high` ou `auto` |
| `PUT /downloads/{hash}/category` | `{"category": "…"}` |
| `GET /library`, `GET /uploads` | fichiers partagés ; envois et file d’attente |
| `GET /people` | amis et conversations ; demande les droits de contrôle |
| `POST /people/{user}/messages` | envoyer un message : `{"text": "…"}` |
| `POST /people/{user}/browse` | ses fichiers partagés ; renvoie l’`id` d’une recherche |
| `GET /stats` | totaux, courbes de vitesse, programmes et pays |
| `GET /diagnosis`, `POST /diagnosis` | si les autres peuvent vous joindre et quoi faire ; tester à nouveau |
| `GET /servers`, `POST /servers/connect` | serveurs |
| `POST /profiles/{name}/use` | changer de profil de vitesse |
| `GET /config`, `PUT /config` | réglages ; les changer demande tous les droits |
| `GET /backup`, `POST /restore` | enregistrer et restaurer une sauvegarde (un ZIP) ; demande tous les droits |
| `GET /events` | événements en direct (server-sent events) |

Les erreurs arrivent avec un code 4xx et un message. Un fichier déjà terminé ou annulé reçoit un 409 ;
envoyez `"force": true` pour continuer. La liste complète est dans
[le code source](../../../../crates/openmule-api/src/lib.rs).

`GET /healthz`, en dehors de `/api/v1`, répond `ok` sans jeton.

## Prometheus et Grafana

`GET /metrics`, lui aussi en dehors de `/api/v1`, donne les vitesses, les totaux, les connexions, les
téléchargements par état et l’état des réseaux. Un jeton en lecture seule suffit :

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[docker/grafana-dashboard.json](../../../../docker/grafana-dashboard.json) est un tableau de bord prêt à
importer dans Grafana.
