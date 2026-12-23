# 更新与你的数据

## 更新

openmule 每天检查一次新版本，并在底部的状态栏提示。没有你的同意，不会安装任何东西。

- **桌面应用**：点击提示。openmule 会下载新版本、检查签名、安装并重启。你的下载会继续。
- **服务**：用新压缩包中的文件替换旧文件，然后重启。
- **Docker**：拉取新镜像并重新创建容器。请看 [Docker](docker.md)。

**设置 → 常规** 显示你的版本。只有已经在用测试版（`-rc`）时，才会提示新的测试版。要停止检查，请关闭 *有新版本时通知我*。

## 数据在哪里

| 系统 | 文件夹 |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `~/.config/openmule`，或 `$XDG_CONFIG_HOME/openmule` |
| Docker | `/config` |

里面有你的设置（`openmule.toml`）、身份、积分、服务器列表和共享文件列表。如果没有移动过，存放下载的 `Temp` 和 `Incoming` 文件夹也在那里。

## 备份

退出 openmule，然后复制整个文件夹。无法重新生成的是 `userhash.dat` 和 `cryptkey.dat`（你的身份），以及 `clients.met`（别人在你这里赢得的积分）。请妥善保管：谁有你的身份，谁就能使用你的积分。

## 卸载

卸载后数据文件夹会保留。要全部删除，请先取出想保留的下载，再手动删除该文件夹。
