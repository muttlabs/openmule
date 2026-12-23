# Messages to your phone

openmule can write to you when a download finishes, when a saved search finds something, or when
the disk is almost full. Set it up under **Settings → General → Messages to your phone**, and use *Send a test* before you save.

- **ntfy**: install the [ntfy](https://ntfy.sh) app, choose a topic name that nobody would guess
  and subscribe to it. In openmule, write its address: `https://ntfy.sh/your-topic`.
- **Telegram**: create a bot with `@BotFather` and write to it once, so that it may answer you. In
  openmule, enter the bot's token and your chat ID, which `@userinfobot` tells you.
- **Webhook**: any address that accepts a POST. Those of Discord and Slack work as they are. The
  body is `{"event", "text", "content"}`.

The names of your files go through the service you choose.

In `openmule.toml`:

```toml
[notify]
kind = "ntfy"                      # off, ntfy, telegram or webhook
url = "https://ntfy.sh/your-topic" # ntfy and webhook
token = ""                         # the Telegram bot's token; optional for ntfy
chat = ""                          # the Telegram chat ID
```
