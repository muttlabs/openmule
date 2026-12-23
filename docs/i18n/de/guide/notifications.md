# Nachrichten auf dein Handy

openmule kann dir schreiben, wenn ein Download fertig ist, eine gespeicherte Suche etwas findet oder
die Festplatte fast voll ist. Richte es unter **Einstellungen → Allgemein → Nachrichten an dein Handy** ein und nutze *Test senden*, bevor du speicherst.

- **ntfy**: Installiere die App [ntfy](https://ntfy.sh), wähle einen Themennamen, den niemand errät,
  und abonniere ihn. In openmule trägst du seine Adresse ein: `https://ntfy.sh/your-topic`.
- **Telegram**: Erstelle mit `@BotFather` einen Bot und schreib ihm einmal, damit er dir antworten
  darf. In openmule gibst du das Token des Bots und deine Chat-ID ein, die dir `@userinfobot` nennt.
- **Webhook**: jede Adresse, die ein POST annimmt. Die von Discord und Slack funktionieren direkt. Der
  Inhalt ist `{"event", "text", "content"}`.

Die Namen deiner Dateien laufen über den Dienst, den du wählst.

In `openmule.toml`:

```toml
[notify]
kind = "ntfy"                      # off, ntfy, telegram oder webhook
url = "https://ntfy.sh/your-topic" # ntfy und webhook
token = ""                         # das Token des Telegram-Bots; bei ntfy optional
chat = ""                          # die Chat-ID bei Telegram
```
