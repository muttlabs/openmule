# Messages sur votre téléphone

openmule peut vous écrire quand un téléchargement se termine, quand une recherche enregistrée trouve
quelque chose, ou quand le disque est presque plein. Réglez cela dans **Réglages → Général →
Messages sur votre téléphone**, et utilisez *Envoyer un test* avant d’enregistrer.

- **ntfy** : installez l’application [ntfy](https://ntfy.sh), choisissez un nom de sujet que
  personne ne devinerait et abonnez-vous. Dans openmule, écrivez son adresse :
  `https://ntfy.sh/your-topic`.
- **Telegram** : créez un bot avec `@BotFather` et écrivez-lui une fois, pour qu’il puisse vous
  répondre. Dans openmule, saisissez le jeton du bot et votre identifiant de discussion, que
  `@userinfobot` vous donne.
- **Webhook** : toute adresse qui accepte un POST. Celles de Discord et Slack marchent telles
  quelles. Le contenu est `{"event", "text", "content"}`.

Les noms de vos fichiers passent par le service que vous choisissez.

Dans `openmule.toml` :

```toml
[notify]
kind = "ntfy"                      # off, ntfy, telegram ou webhook
url = "https://ntfy.sh/your-topic" # ntfy et webhook
token = ""                         # le jeton du bot Telegram ; facultatif pour ntfy
chat = ""                          # l’identifiant de discussion Telegram
```
