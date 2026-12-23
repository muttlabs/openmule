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

Se usi anche un client torrent, sceglilo come *Download Client* degli altri indexer: openmule rifiuta
i torrent.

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
