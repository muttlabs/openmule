# Docker

镜像在 Docker Hub 上是 `muttlabs/openmule`，在 GitHub 上是 `ghcr.io/muttlabs/openmule`，支持 amd64、arm64 和 armv7。标签：正式版为 `latest`、`X.Y` 和 `X.Y.Z`，测试版为 `X.Y.Z-rc.N`。

## 启动

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule   # 显示第一次启动时生成的访问令牌
```

打开 `http://<host>:4680` 并输入令牌。

[docker/compose.yaml](../../../../docker/compose.yaml) 是 Docker Compose 的完整示例。

## 文件夹

| 容器内 | 内容 |
|---|---|
| `/config` | 设置、身份、积分、服务器列表 |
| `/data/temp` | 未完成的下载 |
| `/data/incoming` | 完成的下载，会被共享 |

- 要共享更多文件夹，请挂载它们，并写入 `OPENMULE_SHARED_DIRS`，用逗号分隔。
- `--user` 决定文件归谁所有。请使用主机上这些文件夹的所有者和用户组，否则 openmule 无法写入。
- 任何设置都可以用变量给出：请看[配置](configuration.md)。
- 速度计划按容器的时钟运行。用 `-e TZ=Asia/Shanghai` 设置你的时区。

## 高 ID

`-p` 打开的是运行 Docker 的设备上的端口，而不是路由器上的。请在路由器上把 **TCP 4662** 和 **UDP 4672** 转发到那台设备。

在 Docker 的默认网络中，openmule 无法自己打开端口。在 Linux 上，如果容器使用设备自己的网络就可以：用 `--network host` 代替 `-p` 选项，或在 Compose 中使用 `network_mode: host` 并去掉 `ports:`。这时设备上的 4662、4672 和 4680 端口必须空闲。

## 通过 VPN 容器

用 `network_mode: "service:vpn"` 让 openmule 使用 VPN 容器的网络，并把它的 `ports:` 移到 VPN 服务中。要获得高 ID，VPN 必须支持端口转发。

## 更新

```sh
docker pull muttlabs/openmule:latest
docker rm -f openmule   # 然后运行和之前一样的 docker run
```

使用 Compose 时：`docker compose pull && docker compose up -d`。你的数据保留在挂载的文件夹中。
