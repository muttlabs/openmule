# Aggiornamenti e i tuoi dati

## Aggiornare

openmule cerca una nuova versione una volta al giorno e ti avvisa nella barra in basso. Non si
installa niente senza di te.

- **App desktop**: fai clic sull’avviso. openmule scarica la nuova versione, ne controlla la firma,
  la installa e si riavvia. I tuoi download continuano.
- **Servizio**: sostituisci i file con quelli del nuovo archivio e riavvialo.
- **Docker**: scarica la nuova immagine e ricrea il container. Vedi [Docker](docker.md).

**Impostazioni → Generale** mostra la versione che hai. Le versioni di prova (`-rc`) vengono
proposte solo se ne usi già una. Per non controllare più, disattiva *Avvisami quando esce una nuova versione*.

## Dove sono i tuoi dati

| Sistema | Cartella |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `~/.config/openmule`, oppure `$XDG_CONFIG_HOME/openmule` |
| Docker | `/config` |

Contiene le tue impostazioni (`openmule.toml`), l’identità, i crediti, l’elenco dei server e quello
dei file condivisi. Anche le cartelle `Temp` e `Incoming`, con i tuoi download, sono lì se non le hai
spostate.

## Copie di sicurezza

Chiudi openmule e copia tutta la cartella. Quello che non si può ricreare è `userhash.dat` e
`cryptkey.dat` (la tua identità) e `clients.met` (i crediti che altri hanno guadagnato con te).
Tienili per te: chi ha la tua identità può usare i tuoi crediti.

## Disinstallare

La disinstallazione lascia la cartella dei dati al suo posto. Eliminala a mano per togliere tutto,
dopo aver messo da parte i download che vuoi tenere.
