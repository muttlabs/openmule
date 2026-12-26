# 配置

几乎所有内容都可以在 **设置** 中更改，那里还有搜索框。本页列出 `openmule.toml` 的键，供服务器和容器使用。

- 文件在[数据文件夹](updates.md)中。请在 openmule 停止时编辑。
- 每个只有单个值的键也可以用环境变量设置：`OPENMULE_` 加上大写的键名，例如 `OPENMULE_TCP_PORT=5000`。文件夹列表用逗号分隔。变量优先于文件。
- `openmuled print-config` 显示正在使用的所有设置。

## 常规

| 键 | 默认值 | 说明 |
|---|---|---|
| `nick` | `openmule user` | 你在网络上的名称 |
| `auto_connect` | `true` | 启动时连接 |
| `check_updates` | `true` | 每天检查一次新版本 |
| `keep_awake` | `false` | 传输文件时让电脑保持唤醒（桌面应用） |
| `countries` | `true` | 显示每个用户的国家/地区；每月下载一次 [DB-IP](https://db-ip.com) 的免费列表（CC BY 4.0） |

## 文件夹与共享

| 键 | 默认值 | 说明 |
|---|---|---|
| `data_dir` | [取决于系统](updates.md) | 设置、身份和列表 |
| `incoming_dir`、`temp_dir` | 数据文件夹中的 `Incoming` 和 `Temp` | 完成和未完成的下载 |
| `shared_dirs` | | 要共享的其他文件夹 |
| `powershare_auto` | `true` | 优先上传稀有文件 |
| `chunk_selection` | `rarest` | 先下载哪些分块：`rarest`、`spread` 或 `sequential` |

## 速度

| 键 | 默认值 | 说明 |
|---|---|---|
| `max_download_kbps`、`max_upload_kbps` | `0` | 限速，单位 KB/s；`0` 为不限 |
| `speed_sense` | `false` | 连接变慢时降低上传速度，类似 eMule 的 Upload SpeedSense；会 ping Cloudflare 和 Google 的 STUN 服务器 |
| `upload_slots` | `4` | 同时向多少人上传 |
| `max_connections` | `200` | 打开的连接数 |

## 网络

| 键 | 默认值 | 说明 |
|---|---|---|
| `tcp_port`、`udp_port` | `4662`、`4672` | 端口 |
| `random_ports` | `false` | 每次启动使用新端口 |
| `upnp` | `true` | 在路由器上打开端口 |
| `stun` | `true` | 在运营商的共用地址（CGNAT）后面，通过 STUN 服务器获得公网端口 |
| `kad` | `true` | 使用 Kad |
| `obfuscation` | `true` | 让流量避开简单的过滤器 |
| `require_obfuscation` | `false` | 拒绝不这样做的客户端 |
| `nat_traversal` | `true` | 让低 ID 用户互相连接 |
| `ipv6` | `true` | 使用 IPv6 |
| `ipv6_advertise` | `verified` | 把你的 IPv6 告诉别人：`verified`、`always` 或 `never` |
| `lan_discovery` | `false` | 在本地网络中查找 openmule |
| `bind_address` | | 所有流量使用的 IPv4 地址，例如 VPN 的地址 |
| `proxy` | | `socks5://[user:password@]host:port` 或 `http://…` |
| `server_met_url`、`nodes_dat_url` | | 服务器列表和 Kad 联系人的来源 |

## 防护

| 键 | 默认值 | 说明 |
|---|---|---|
| `protection` | `true` | 防范吸血客户端 |
| `message_filter` | `true` | 过滤垃圾消息 |
| `friends_only_messages` | `false` | 仅接收好友的消息 |
| `show_shares` | `nobody` | 谁可以查看你的共享文件列表：`nobody`（无人）、`friends`（好友）或 `everybody`（所有人） |
| `download_validator` | `true` | 再次下载文件前先询问 |

## 远程访问

| 键 | 默认值 | 说明 |
|---|---|---|
| `api_bind` | `127.0.0.1:4680` | 网页界面和 API 监听的地址 |
| `api_token` | | 主令牌；如果其他设备可以连接，会自动生成一个 |
| `web_dir` | `ui/dist` | 网页界面的文件夹 |

## 列表

它们放在文件末尾，每一项都可以重复：

```toml
[[categories]]
name = "电影"
incoming_dir = "/data/films"

[[profiles]]
name = "夜间"
max_upload_kbps = 0
max_download_kbps = 0
upload_slots = 8
max_connections = 400

[[schedule]]
profile = "Night"
from = "23:00"
to = "08:00"
days = [1, 2, 3, 4, 5]  # 1 = 星期一 … 7 = 星期日；不写则为每天

[[leecher_rules]]
field = "software"    # 或 "nick"
pattern = "badmod"
action = "no_upload"  # ban、no_upload 或 low_score

[[api_tokens]]
name = "Grafana"
token = "一段很长的随机文字"
scope = "read"        # read、control 或 admin
```

[保存的搜索](searching.md)和[消息](notifications.md)有各自的部分。
