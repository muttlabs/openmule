# Abspielen und Vorschau

Wenn du openmule im Browser nutzt, kannst du ansehen und anhören, ohne die Datei auf dein Gerät zu
laden. Auf dem Computer, auf dem die Dateien liegen, öffnet die Desktop-App sie mit deinen gewohnten
Programmen.

## Videos und Musik

Wähle **Abspielen** bei einer Datei unter **Bibliothek** oder **Übertragungen**. Das geht schon während
des Downloads: Schalte *Der Reihe nach, für Vorschau* ein, damit der Anfang zuerst kommt.

- Was dein Browser abspielen kann, wird unverändert geschickt. Der Rest (AVI, WMV, MKV mit AC-3- oder
  DTS-Ton…) wird mit `ffmpeg` laufend umgewandelt. Das Docker-Image enthält es; beim Dienst
  installiere es so, dass es im `PATH` liegt.
- Nur den Ton umzuwandeln kostet wenig. Für das Bild braucht es einen einigermaßen schnellen
  Prozessor.
- Dateien über zehn Minuten gehen in diesem Browser dort weiter, wo du aufgehört hast, und die
  nächste Folge oder das nächste Lied im Ordner startet von selbst.
- Gibt es mehrere Tonspuren, kannst du wählen.

## Untertitel

Der Player bietet die Textuntertitel im Video an, und die `.srt`- und `.vtt`-Dateien daneben mit
demselben Namen (`Film.srt`, `Film.es.srt`). Untertitel
als Bild, wie bei DVD und Blu-ray, werden nicht gezeigt.

## Andere Dateien

**Vorschau** zeigt Bilder, PDFs, Text und die Namen in ZIP- und RAR-Dateien. Die Details eines
Videos zeigen ein paar Bilder daraus, die Auflösung und die Sprachen von Ton und Untertiteln.

Für den Fernseher oder VLC nimm einen zeitlich begrenzten Link: siehe
[Bibliothek und Teilen](library.md).

Ein Zugriffstoken, das nur ansehen darf, kann keine Dateien öffnen.
