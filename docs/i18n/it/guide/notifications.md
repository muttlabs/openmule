# Messaggi sul telefono

openmule può scriverti quando un download finisce, quando una ricerca salvata trova qualcosa o quando
il disco è quasi pieno. Si imposta in **Impostazioni → Generale → Messaggi sul telefono**; usa
*Invia una prova* prima di salvare.

- **ntfy**: installa l’app [ntfy](https://ntfy.sh), scegli un nome di argomento che nessuno
  indovinerebbe e iscriviti. In openmule scrivi il suo indirizzo: `https://ntfy.sh/your-topic`.
- **Telegram**: crea un bot con `@BotFather` e scrivigli una volta, così può risponderti. In openmule
  inserisci il token del bot e il tuo ID chat, che ti dice `@userinfobot`.
- **Webhook**: qualsiasi indirizzo che accetti un POST. Quelli di Discord e Slack funzionano così come
  sono. Il contenuto è `{"event", "text", "content"}`.

I nomi dei tuoi file passano dal servizio che scegli.

In `openmule.toml`:

```toml
[notify]
kind = "ntfy"                      # off, ntfy, telegram o webhook
url = "https://ntfy.sh/your-topic" # ntfy e webhook
token = ""                         # il token del bot Telegram; facoltativo per ntfy
chat = ""                          # l’ID chat di Telegram
```
