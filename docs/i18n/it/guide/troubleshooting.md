# Risoluzione dei problemi

La pagina **Rete** dice cosa non va e come sistemarlo, e mostra il registro.

## Ho un Low ID

Vedi [Ottenere un High ID](high-id.md). Se hai appena aperto le porte, disconnettiti dal server e
riconnettiti.

## I download non partono

- *In coda* è normale: ogni fonte serve poche persone alla volta.
- Se non ci sono fonti, forse il file è troppo raro. Lascialo lì: possono comparire tra qualche giorno.
- Controlla di essere connesso a un server e a Kad.

## È lento

- Ottieni un High ID e condividi di più.
- Non limitare troppo l’invio: da quello dipendono i tuoi crediti.
- Diversi download insieme sfruttano la connessione meglio di uno solo.

## Non si connette a nessun server

I server vanno e vengono. Provane un altro in **Rete**, o scarica di nuovo l’elenco aggiungendo
il suo URL. Kad funziona senza server.

## L’interfaccia web non si apre

- Di norma il servizio risponde solo sulla propria macchina. Vedi
  [Accesso remoto](remote-access.md).
- Controlla che nient’altro usi la porta 4680.

## Ho perso il token di accesso

È `api_token` in `openmule.toml`, nella [cartella dei dati](updates.md). Puoi cambiarlo lì e riavviare.

## Docker non riesce a scrivere i file

Le cartelle montate devono appartenere all’utente del container. Vedi [Docker](docker.md).

## Un video non si riproduce nel browser

Installa `ffmpeg` sulla macchina dove gira openmule. Vedi
[Riproduzione e anteprima](playing.md).

## Dice che un’altra istanza è in esecuzione

Due openmule sullo stesso computer non possono usare le stesse porte né la stessa cartella dei dati. Se
l’app desktop ne trova uno già attivo, si collega a quello.

## Segnalare un problema

Guarda le [segnalazioni aperte](https://github.com/muttlabs/openmule/issues) e aprine una se la tua non
c’è. Indica il sistema, la versione (**Impostazioni → Generale**) e cosa dice il registro. Togli dal
registro quello che non vuoi pubblicare, come gli indirizzi IP. I problemi di sicurezza passano dalla
[politica di sicurezza](../../../../SECURITY.md).
