# Mensagens no celular

O openmule pode escrever para você quando um download termina, quando uma busca salva encontra algo ou
quando o disco está quase cheio. Configure em **Configurações → Geral → Mensagens para o telemóvel** e
use *Enviar um teste* antes de salvar.

- **ntfy**: instale o aplicativo [ntfy](https://ntfy.sh), escolha um nome de tópico que ninguém
  adivinharia e assine-o. No openmule, escreva o endereço dele: `https://ntfy.sh/your-topic`.
- **Telegram**: crie um bot com o `@BotFather` e escreva a ele uma vez, para que possa responder. No
  openmule, coloque o token do bot e o seu ID de chat, que o `@userinfobot` informa.
- **Webhook**: qualquer endereço que aceite um POST. Os do Discord e do Slack funcionam como estão. O
  conteúdo é `{"event", "text", "content"}`.

Os nomes dos seus arquivos passam pelo serviço que você escolher.

No `openmule.toml`:

```toml
[notify]
kind = "ntfy"                      # off, ntfy, telegram ou webhook
url = "https://ntfy.sh/your-topic" # ntfy e webhook
token = ""                         # o token do bot do Telegram; opcional no ntfy
chat = ""                          # o ID de chat do Telegram
```
