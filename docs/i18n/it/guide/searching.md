# Cercare

Scrivi qualche parola nel campo in alto di qualsiasi pagina, o in **Cerca**, e premi Invio.
openmule interroga insieme i server eD2K e Kad, e i risultati compaiono man mano che rispondono.

- Più fonti significa un download più veloce.
- *Altri risultati* cerca più a fondo.
- Pochi risultati o nessuno? Usa meno parole, o altre: si cerca nei nomi dei file.

## Filtri

Puoi scegliere il tipo di file, la dimensione minima e massima, l’estensione, il numero minimo di
fonti e la rete. *Solo con fonti complete* e *Nascondi i file che ho* riducono l’elenco che hai
già.

## Schede

Ogni ricerca si apre nella sua scheda. Se ripeti la stessa, si aggiorna la sua. Chiudine una con la
**×**, un clic centrale o il tasto Canc. Oltre dodici, le più vecchie si chiudono da sole. Tutte le
finestre collegate allo stesso openmule mostrano le stesse schede.

## Probabili falsi

openmule segnala i risultati sospetti e nasconde quelli che sembrano falsi:

- programmi che si spacciano per un video, una canzone o un documento
- file troppo piccoli per quello che dicono di essere
- lo stesso file condiviso con nomi che non c’entrano tra loro
- file che altri utenti hanno valutato come falsi

Togli la spunta a *Nascondi i probabili falsi* per vederli. Niente riconosce tutti i falsi: leggi i
commenti nei dettagli del download e fai attenzione ai programmi.

## Ricerche salvate

*Salva ricerca* conserva una ricerca e la ripete ogni 6 ore. openmule ti avvisa quando compaiono
file che non ti aveva ancora mostrato, anche sul [telefono](notifications.md) se vuoi.

In `openmule.toml` puoi scegliere ogni quanto, da 1 a 168 ore:

```toml
[[saved_searches]]
text = "debian netinst"
type = "Iso"          # facoltativo: Audio, Video, Image, Doc, Pro, Arc, Iso
min_size = 100000000  # facoltativo, in byte
every_hours = 12
```
