# Sonarr e Radarr

[Sonarr](https://sonarr.tv) e [Radarr](https://radarr.video) possono cercare su eD2K e Kad attraverso
openmule e importare quello che scarica. Per loro openmule sembra un indexer Torznab e un client di
download aria2.

## Configurarlo

Prima crea un token in **Impostazioni → Accesso remoto**, con i permessi *Uso (scaricare, cercare…)*. Poi, in ogni programma:

1. **Settings → Download Clients → + → Aria2**

   | Campo | Valore |
   |---|---|
   | Host, Port | dove si trova openmule, `4680` |
   | XML RPC Path | `/rpc/sonarr` in Sonarr, `/rpc/radarr` in Radarr |
   | Secret Token | il token |

2. **Settings → Indexers → + → Torznab**

   | Campo | Valore |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | il token |
   | Download Client (impostazioni avanzate) | quello del passo 1 |

**Non lasciare vuoto *Download Client*** se usi anche un client torrent. Per Sonarr e Radarr i risultati
di openmule sono torrent: possono mandarli a quel client, dove non partono mai. Scegli il client torrent
anche negli altri indexer, perché openmule rifiuta i torrent.

## Cartelle

I programmi cercano i file completati nel percorso che dà openmule. Con Docker, monta la cartella dei
download completati di openmule nello stesso percorso in tutti i container, oppure aggiungi un
*Remote Path Mapping*.

Se quella cartella e la libreria sono sullo stesso disco, e il programma le vede entrambe dentro una
sola cartella montata, l’importazione non occupa altro spazio (è un hard link). Altrimenti è una
seconda copia.

## Cosa aspettarsi

- Le code di eD2K sono lente. Funziona meglio accanto ad altre fonti, e per titoli vecchi o rari.
- Una ricerca richiede fino a 40 secondi per ogni titolo che ha la serie o il film.
- Nomi come `Temporada 1 Capitulo 2` diventano `Title S01E02 …` quando sono chiaramente l’episodio
  richiesto. I film senza anno nel nome compaiono nell’elenco, ma i programmi non li prendono.
- I download vanno in una categoria con il nome del programma, che può avere la sua cartella. Restano
  condivisi dopo l’importazione.
- Un download che non riceve nulla per tre giorni viene abbandonato, e il programma ne cerca un altro.
  openmule lo annulla se non aveva nulla, altrimenti lo mette in pausa.
- eD2K non ha un elenco dei nuovi file. Al suo posto ci sono i risultati delle tue
  [ricerche salvate](searching.md).

## Se qualcosa non funziona

- **openmule non compare nella ricerca interattiva.** Il client di download da solo non basta: aggiungi
  anche l’indexer (passo 2), con *Enable Interactive Search* attivo.
- **L’indexer c’è, ma non trova nulla.** Controlla che openmule sia connesso e cerca lo stesso titolo in
  openmule. I programmi usano il titolo che conoscono, spesso quello inglese. I file il cui nome non dice
  chiaramente quale episodio sono vengono scartati, e così i probabili falsi.
- **Il download non è in openmule.** Guarda in **Tutti**: **Attivi** mostra solo ciò che sta ricevendo dati
  in quel momento. Se non c’è, probabilmente è andato al tuo client torrent: scegli il *Download Client*
  nell’indexer, togli il download dall’altro client e richiedilo.
- **Un download avviato in openmule non è in *Activity*.** I programmi vedono solo ciò che hanno chiesto
  loro. Quando finisce, usa il loro *Manual Import*.
- **Finisce ma non viene importato.** Il programma non vede il file in quel percorso: vedi
  [Cartelle](#cartelle).
