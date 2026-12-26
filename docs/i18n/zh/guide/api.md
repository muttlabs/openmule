# API 与监控

网页界面使用的 REST API 你也可以使用，地址为 `http://<host>:4680/api/v1`，格式为 JSON。

## 认证

在请求头 `Authorization: Bearer <token>` 中发送[令牌](remote-access.md)。无法设置请求头时，也可以用 `?token=<token>`。同一台设备上的程序不需要令牌，除非你设置了主令牌。

```sh
curl -H "Authorization: Bearer $TOKEN" http://nas.local:4680/api/v1/status

curl -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"link": "ed2k://|file|…|/"}' http://nas.local:4680/api/v1/links
```

## 主要路由

| 路由 | 作用 |
|---|---|
| `GET /status` | 连接、速度、总量和问题 |
| `POST /links` | 添加任何 `ed2k://` 链接：`{"link": "…"}` |
| `POST /searches` | 搜索：`{"text": "…"}`；返回 `id` |
| `GET /searches/{id}` | 搜索结果 |
| `GET /downloads`、`GET /downloads/{hash}` | 下载 |
| `POST /downloads/{hash}/pause`、`…/resume` | 暂停和继续 |
| `DELETE /downloads/{hash}` | 取消，并删除已下载的内容 |
| `PUT /downloads/{hash}/priority` | `{"priority": "low"}`、`normal`、`high` 或 `auto` |
| `PUT /downloads/{hash}/category` | `{"category": "…"}` |
| `GET /library`、`GET /uploads` | 共享的文件；上传和队列 |
| `GET /people` | 好友和对话；需要控制权限 |
| `POST /people/{user}/messages` | 发送消息：`{"text": "…"}` |
| `POST /people/{user}/browse` | 对方的共享文件；返回一次搜索的 `id` |
| `GET /stats` | 总量、速度图表、程序和国家 |
| `GET /diagnosis`、`POST /diagnosis` | 别人能否连接到你以及该怎么做；重新测试 |
| `GET /servers`、`POST /servers/connect` | 服务器 |
| `POST /profiles/{name}/use` | 切换速度配置 |
| `GET /config`、`PUT /config` | 设置；更改需要全部权限 |
| `GET /backup`、`POST /restore` | 保存和恢复备份（ZIP）；需要完全权限 |
| `GET /events` | 实时事件（server-sent events） |

出错时返回 4xx 代码和一条消息。以前完成或取消过的文件会返回 409；发送 `"force": true` 即可继续。完整列表在[源代码](../../../../crates/openmule-api/src/lib.rs)中。

`GET /healthz` 不在 `/api/v1` 之下，无需令牌即返回 `ok`。

## Prometheus 和 Grafana

`GET /metrics` 同样不在 `/api/v1` 之下，提供速度、总量、连接数、各状态的下载数和网络状态。仅能查看的令牌就够了：

```yaml
scrape_configs:
  - job_name: openmule
    authorization:
      credentials: <token>
    static_configs:
      - targets: ["nas.local:4680"]
```

[docker/grafana-dashboard.json](../../../../docker/grafana-dashboard.json) 是可以直接导入 Grafana 的面板。
