# API e monitoramento

A interface web usa uma API REST que você também pode usar, em `http://<host>:4680/api/v1`. Ela fala JSON.

## Autenticação

Envie um [token](remote-access.md) no cabeçalho `Authorization: Bearer <token>`. Onde não der para definir
cabeçalhos, `?token=<token>` também funciona. Programas na mesma máquina não precisam de token, a menos que
você defina um principal.

```sh
curl -H "Authorization: Bearer $TOKEN" http://nas.local:4680/api/v1/status

curl -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"link": "ed2k://|file|…|/"}' http://nas.local:4680/api/v1/links
```

## Rotas principais

| Rota | O que faz |
|---|---|
| `GET /status` | conexão, velocidades, totais e problemas |
| `POST /links` | adicionar qualquer link `ed2k://`: `{"link": "…"}` |
| `POST /searches` | buscar: `{"text": "…"}`; devolve um `id` |
| `GET /searches/{id}` | os resultados dela |
| `GET /downloads`, `GET /downloads/{hash}` | downloads |
| `POST /downloads/{hash}/pause`, `…/resume` | pausar e retomar |
| `DELETE /downloads/{hash}` | cancelar, apagando o que foi baixado |
| `PUT /downloads/{hash}/priority` | `{"priority": "low"}`, `normal`, `high` ou `auto` |
| `PUT /downloads/{hash}/category` | `{"category": "…"}` |
| `GET /library`, `GET /uploads` | arquivos compartilhados; envios e fila |
| `GET /people` | amigos e conversas; exige permissão de controle |
| `POST /people/{user}/messages` | enviar uma mensagem: `{"text": "…"}` |
| `POST /people/{user}/browse` | os arquivos compartilhados; retorna o `id` de uma busca |
| `GET /stats` | totais, gráficos de velocidade, programas e países |
| `GET /diagnosis`, `POST /diagnosis` | se os outros conseguem chegar a você e o que fazer; testar de novo |
| `GET /servers`, `POST /servers/connect` | servidores |
| `POST /profiles/{name}/use` | trocar o perfil de velocidade |
| `GET /config`, `PUT /config` | configurações; mudá-las exige todas as permissões |
| `GET /backup`, `POST /restore` | salvar e restaurar um backup (um ZIP); exige todos os direitos |
| `GET /events` | eventos ao vivo (server-sent events) |

Os erros vêm com um código 4xx e uma mensagem. Um arquivo que você já concluiu ou cancelou recebe um 409;
envie `"force": true` para continuar. A lista completa está no
[código-fonte](../../../../crates/openmule-api/src/lib.rs).

`GET /healthz`, fora de `/api/v1`, responde `ok` sem token.

## Prometheus e Grafana

`GET /metrics`, também fora de `/api/v1`, dá velocidades, totais, conexões, downloads por estado e a
situação das redes. Basta um token que só possa ver:

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[docker/grafana-dashboard.json](../../../../docker/grafana-dashboard.json) é um painel pronto para importar no
Grafana.
