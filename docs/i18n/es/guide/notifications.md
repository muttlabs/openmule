# Mensajes a tu móvil

openmule puede escribirte cuando termina una descarga, cuando una búsqueda guardada encuentra algo
o cuando el disco está casi lleno. Se configura en **Ajustes → General → Mensajes a tu móvil**; usa *Enviar una prueba* antes de guardar.

- **ntfy**: instala la aplicación [ntfy](https://ntfy.sh), elige un nombre de tema que nadie
  adivine y suscríbete. En openmule, escribe su dirección: `https://ntfy.sh/your-topic`.
- **Telegram**: crea un bot con `@BotFather` y escríbele una vez, para que pueda contestarte. En
  openmule, pon el token del bot y tu ID de chat, que te dice `@userinfobot`.
- **Webhook**: cualquier dirección que acepte un POST. Las de Discord y Slack funcionan tal cual.
  El contenido es `{"event", "text", "content"}`.

Los nombres de tus archivos pasan por el servicio que elijas.

En `openmule.toml`:

```toml
[notify]
kind = "ntfy"                      # off, ntfy, telegram o webhook
url = "https://ntfy.sh/your-topic" # ntfy y webhook
token = ""                         # el token del bot de Telegram; opcional en ntfy
chat = ""                          # el ID de chat de Telegram
```
