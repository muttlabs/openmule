# 服务器或 NAS

`openmuled` 是没有窗口的 openmule，适合服务器、NAS 和其他一直开机的设备，通过浏览器使用。如果你更喜欢容器，请看 [Docker](docker.md)。

## 启动

从[发布页面](https://github.com/muttlabs/openmule/releases)下载适合你系统（Linux、Windows 或 macOS）的 `openmuled` 压缩包，解压后运行：

```sh
./openmuled                                       # 默认数据文件夹
./openmuled --data-dir /srv/openmule              # 另一个文件夹
./openmuled --config /etc/openmule/openmule.toml  # 另一个设置文件
```

在同一台设备上打开 <http://127.0.0.1:4680>。要从其他设备打开，请看[远程访问](remote-access.md)。

## 随系统启动

在使用 systemd 的 Linux 上，把下面的内容保存为 `/etc/systemd/system/openmule.service`，并改成你自己的用户和路径。压缩包里的文件要放在一起：`ui` 文件夹就是网页界面。

```ini
[Unit]
Description=openmule
After=network-online.target
Wants=network-online.target

[Service]
User=openmule
WorkingDirectory=/opt/openmule
ExecStart=/opt/openmule/openmuled --data-dir /srv/openmule
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

然后运行 `sudo systemctl enable --now openmule`。

## 其他命令

```sh
openmuled print-config             # 当前使用的设置，TOML 格式
openmuled health                   # 服务有响应时退出码为 0
openmuled mcp --url URL --token T  # 供 AI 助手使用
openmuled --version
```

## 日志

日志写到标准错误输出（使用 systemd 时用 `journalctl -u openmule` 查看）。`OPENMULE_LOG=debug` 显示更多内容，`OPENMULE_LOG_FORMAT=json` 每行写一个 JSON 对象。
