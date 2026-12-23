# Accesso remoto

Il servizio e l’immagine Docker offrono un’interfaccia web sulla porta 4680 che funziona su computer,
tablet e telefoni. Con Docker è già pronta. Il servizio risponde solo sulla propria macchina finché
non decidi altrimenti.

## Aprirlo ad altri dispositivi

1. Imposta l’indirizzo `0.0.0.0:4680`: in **Impostazioni → Accesso remoto**, con
   `api_bind = "0.0.0.0:4680"` in `openmule.toml` o con `OPENMULE_API_BIND`.
2. Riavvia openmule. Crea un token di accesso e lo scrive nel registro e in `openmule.toml`
   (`api_token`). Puoi anche impostarne uno tuo.
3. Apri `http://<host>:4680` sull’altro dispositivo e inserisci il token.

## Dall’app desktop

L’app desktop può controllare un altro openmule: **Impostazioni → Connessioni → Un altro openmule…**. Ricordalo con un nome, per esempio *NAS*, per passare dall’uno all’altro.

## Token di accesso

Il token principale può fare tutto. In **Impostazioni → Accesso remoto → Token di accesso** puoi
crearne altri per ogni persona, app o pannello, e revocarli uno per uno:

| Permessi | Può |
|---|---|
| Solo consultazione | vedere elenchi e stato, ma non aprire file |
| Uso (scaricare, cercare…) | anche cercare, scaricare, mettere in pausa, connettere e riprodurre file |
| Tutto | anche cambiare impostazioni e token, e rinominare, spostare o eliminare file |

Un token viene mostrato una volta sola, quando lo crei.

## Fuori casa

L’interfaccia web usa HTTP non cifrato, quindi non aprire la porta 4680 a internet. Usa una VPN verso
la tua rete (WireGuard, Tailscale…) o un reverse proxy con HTTPS. Con
[Caddy](https://caddyserver.com) bastano tre righe:

```
openmule.example.com {
    reverse_proxy 127.0.0.1:4680
}
```

Con un proxy imposta sempre un token di accesso: le sue richieste arrivano dalla stessa macchina.
