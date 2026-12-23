# Downloads

## Hinzufügen

Füge `ed2k://`-Links irgendwo im Fenster ein, lade aus einer [Suche](searching.md) oder öffne eine
eMule-Sammlung mit **Bibliothek → Sammlung importieren**. Hast du dieselbe Datei schon einmal
fertiggestellt oder abgebrochen, fragt openmule vorher.

## Warum lädt es nicht?

Wähle einen Download aus, um seine Teile und Quellen zu sehen. Die üblichen Zustände:

| Zustand | Bedeutung |
|---|---|
| Suche Quellen | es wurde noch niemand gefunden, der die Datei hat |
| In Warteschlange | du stehst bei einer Quelle in der Schlange; das ist normal |
| Sendet an dich | die Quelle schickt dir Daten |
| Hat nichts Neues | die Quelle hat keinen Teil, der dir fehlt |
| Nicht erreichbar | die Quelle antwortet nicht; openmule versucht es später wieder |

Was hilft: eine [High ID](high-id.md), mehr teilen und Dateien mit mehr Quellen.

## Reihenfolge und Priorität

- **Priorität**: Downloads mit *Hoch* kommen vor den anderen. *Auto* bevorzugt Dateien, die
  wenige haben.
- **Der Reihe nach, für Vorschau**: holt zuerst Anfang und Ende, dann den Rest der Reihe nach, damit du
  die Datei [abspielen](playing.md) kannst, bevor sie fertig ist.
- **Welche Teile zuerst laden** unter Einstellungen → Teilen und Ordner gilt für alle
  Downloads. Normalerweise werden angefangene Teile beendet und dann die seltensten geholt.

## Kategorien

Lege sie unter **Einstellungen → Teilen und Ordner → Kategorien** an. Jede kann ihre fertigen
Dateien in einen eigenen Ordner schicken, der ebenfalls freigegeben wird. Sie erscheinen links im
Menü; einem Download weist du eine in seinen Details zu.

## Mehrere auf einmal

Setze links die Haken, oder nimm Strg+Klick (Cmd+Klick am Mac) für einen weiteren und
Umschalt+Klick für einen Bereich. Die Knöpfe oben oder ein Rechtsklick wirken dann auf alle.

| Taste | Wirkung |
|---|---|
| Strg+K, ⌘K | zum Feld oben springen |
| ↑ ↓ | Auswahl bewegen; mit Umschalt erweitern |
| Strg+A, ⌘A | alles auswählen |
| P | anhalten oder fortsetzen |
| Entf | abbrechen |
| Esc | Auswahl aufheben |

## Fehler in den Daten

Jeder Teil wird bei der Ankunft geprüft. Ist einer beschädigt, findet openmule den fehlerhaften Block
und lädt nur diesen neu. Clients, die weiter schlechte Daten schicken, werden gesperrt.
