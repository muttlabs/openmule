# 手机消息

下载完成、保存的搜索有新发现，或磁盘快满时，openmule 可以给你发消息。在 **设置 → 常规 → 发送到手机的消息** 中设置，保存之前可以用 *发送测试* 试一下。

- **ntfy**：安装 [ntfy](https://ntfy.sh) 应用，选一个别人猜不到的主题名并订阅。在 openmule 中填写它的地址：`https://ntfy.sh/your-topic`。
- **Telegram**：用 `@BotFather` 创建一个机器人，并先给它发一条消息，这样它才能回复你。在 openmule 中填写机器人的令牌和你的聊天 ID，`@userinfobot` 会告诉你该 ID。
- **Webhook**：任何接受 POST 的地址。Discord 和 Slack 的地址可以直接使用。内容为 `{"event", "text", "content"}`。

你的文件名会经过你选择的服务。

在 `openmule.toml` 中：

```toml
[notify]
kind = "ntfy"                      # off、ntfy、telegram 或 webhook
url = "https://ntfy.sh/your-topic" # ntfy 和 webhook
token = ""                         # Telegram 机器人的令牌；ntfy 可不填
chat = ""                          # Telegram 的聊天 ID
```
