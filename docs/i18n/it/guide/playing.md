# Riproduzione e anteprima

Quando usi openmule dal browser, puoi guardare e ascoltare senza scaricare il file sul tuo
dispositivo. Sul computer dove si trovano i file, l’app desktop li apre con i tuoi programmi
abituali.

## Video e musica

Scegli **Riproduci** su un file in **Libreria** o in **Trasferimenti**. Funziona anche mentre si
scarica: attiva *In ordine, per l’anteprima* perché l’inizio arrivi prima.

- Quello che il browser sa riprodurre viene inviato così com’è. Il resto (AVI, WMV, MKV con audio AC-3
  o DTS…) viene convertito al volo con `ffmpeg`. L’immagine Docker lo include; con il servizio,
  installalo in modo che sia nel `PATH`.
- Convertire solo l’audio costa poco. Convertire l’immagine richiede un processore abbastanza veloce.
- I file di più di dieci minuti riprendono da dove li avevi lasciati in quel browser, e l’episodio o
  la canzone successiva della cartella parte da sola.
- Se ci sono più tracce audio, puoi scegliere quale.

## Sottotitoli

Il lettore offre i sottotitoli di testo contenuti nel video, e i file `.srt` e `.vtt` accanto ad esso
con lo stesso nome (`Film.srt`, `Film.es.srt`). I sottotitoli come immagini, come quelli di DVD e
Blu-ray, non vengono mostrati.

## Altri file

**Anteprima** mostra immagini, PDF, testo e i nomi contenuti nei file ZIP e RAR. I dettagli di un
video mostrano alcuni fotogrammi, la risoluzione e le lingue di audio e sottotitoli.

Per guardarlo sulla TV o in VLC, usa un link temporaneo: vedi
[Libreria e condivisione](library.md).

Un token di accesso di sola consultazione non può aprire file.
