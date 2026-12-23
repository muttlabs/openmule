# Suchen

Tippe ein paar Wörter in das Feld oben auf jeder Seite oder unter **Suchen** und drücke Enter.
openmule fragt eD2K-Server und Kad gleichzeitig, und die Ergebnisse erscheinen, sobald sie
antworten.

- Mehr Quellen bedeuten einen schnelleren Download.
- *Mehr Ergebnisse* sucht weiter.
- Wenige oder keine Ergebnisse? Nimm weniger Wörter oder andere: Gesucht wird in den Dateinamen.

## Filter

Du kannst Dateityp, kleinste und größte Größe, Endung, Mindestzahl an Quellen und Netzwerk wählen.
*Nur mit vollständigen Quellen* und *Dateien ausblenden, die ich habe* verkürzen die Liste, die du schon hast.

## Tabs

Jede Suche öffnet sich in ihrem eigenen Tab. Suchst du dasselbe noch einmal, wird ihr Tab
aktualisiert. Schließe einen mit dem **×**, der mittleren Maustaste oder der Taste Entf. Ab dem
dreizehnten schließen sich die ältesten von selbst. Alle Fenster, die mit demselben openmule
verbunden sind, zeigen dieselben Tabs.

## Wahrscheinliche Fälschungen

openmule markiert verdächtige Ergebnisse und blendet die aus, die nach Fälschung aussehen:

- Programme, die sich als Video, Lied oder Dokument ausgeben
- Dateien, die für das, was sie sein wollen, viel zu klein sind
- dieselbe Datei unter Namen, die nichts miteinander zu tun haben
- Dateien, die andere als Fälschung bewertet haben

Entferne den Haken bei *Wahrscheinliche Fälschungen ausblenden*, um sie zu sehen. Nichts erkennt jede Fälschung: Lies
die Kommentare in den Details des Downloads und sei bei Programmen vorsichtig.

## Gespeicherte Suchen

*Suche speichern* merkt sich eine Suche und wiederholt sie alle 6 Stunden. openmule sagt dir
Bescheid, wenn Dateien auftauchen, die es dir noch nicht gezeigt hat, auf Wunsch auch auf dem
[Handy](notifications.md).

In `openmule.toml` kannst du den Abstand wählen, von 1 bis 168 Stunden:

```toml
[[saved_searches]]
text = "debian netinst"
type = "Iso"          # optional: Audio, Video, Image, Doc, Pro, Arc, Iso
min_size = 100000000  # optional, in Byte
every_hours = 12
```
