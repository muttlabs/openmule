# Download

## Aggiungere

Incolla link `ed2k://` in qualsiasi punto della finestra, scarica da una [ricerca](searching.md) o
apri una collezione di eMule con **Libreria → Importa collezione**. Se avevi già completato o
annullato lo stesso file, openmule prima chiede.

## Perché non scarica?

Seleziona un download per vedere le sue parti e le sue fonti. Gli stati più comuni:

| Stato | Significato |
|---|---|
| Ricerca fonti | non si è ancora trovato nessuno che abbia il file |
| In coda | sei in fila presso una fonte; è normale |
| Ti sta inviando | la fonte ti sta inviando dati |
| Niente di nuovo | la fonte non ha nessuna parte che ti manchi |
| Irraggiungibile | la fonte non risponde; openmule riprova più tardi |

Cosa aiuta: un [High ID](high-id.md), condividere di più e file con più fonti.

## Ordine e priorità

- **Priorità**: i download con *Alta* vengono prima degli altri. *Auto* favorisce i file
  che hanno in pochi.
- **In ordine, per l’anteprima**: prende prima l’inizio e la fine, poi il resto in ordine, così puoi
  [riprodurlo](playing.md) prima che finisca.
- **Quali parti scaricare prima**, in Impostazioni → Condivisione e cartelle, vale per tutti i
  download. Di norma finisce le parti iniziate e poi prende le più rare.

## Categorie

Creale in **Impostazioni → Condivisione e cartelle → Categorie**. Ognuna può mandare i suoi file
completati in una cartella propria, anch’essa condivisa. Compaiono nel menu a sinistra; metti un
download in una di esse dai suoi dettagli.

## Diversi insieme

Spunta le caselle a sinistra, oppure usa Ctrl+clic (Cmd+clic su Mac) per uno in più e Maiusc+clic per
un intervallo. I pulsanti in alto, o il clic destro, agiscono allora su tutti.

| Tasto | Cosa fa |
|---|---|
| Ctrl+K, ⌘K | va al campo in alto |
| ↑ ↓ | sposta la selezione; con Maiusc la estende |
| Ctrl+A, ⌘A | seleziona tutto |
| P | mette in pausa o riprende |
| Canc | annulla |
| Esc | toglie la selezione |

## Errori nei dati

Ogni parte viene controllata quando arriva. Se una è danneggiata, openmule trova il blocco sbagliato e
riscarica solo quello. I client che continuano a inviare dati errati vengono bloccati.
