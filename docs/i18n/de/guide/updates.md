# Updates und deine Daten

## Aktualisieren

openmule sucht einmal am Tag nach einer neuen Version und meldet sie in der Leiste unten. Ohne dich
wird nichts installiert.

- **Desktop-App**: Klicke auf den Hinweis. openmule lädt die neue Version, prüft ihre Signatur,
  installiert sie und startet neu. Deine Downloads laufen weiter.
- **Dienst**: Ersetze die Dateien durch die des neuen Archivs und starte ihn neu.
- **Docker**: Hol das neue Image und erstelle den Container neu. Siehe [Docker](docker.md).

**Einstellungen → Allgemein** zeigt deine Version. Testversionen (`-rc`) werden nur angeboten, wenn du
schon eine nutzt. Um die Prüfung abzuschalten, schalte *Bei neuer Version benachrichtigen* aus.

## Wo deine Daten liegen

| System | Ordner |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `~/.config/openmule`, oder `$XDG_CONFIG_HOME/openmule` |
| Docker | `/config` |

Darin liegen deine Einstellungen (`openmule.toml`), Identität, Credits, Serverliste und die Liste der
freigegebenen Dateien. Auch die Ordner `Temp` und `Incoming` mit deinen Downloads sind dort, wenn du
sie nicht verschoben hast.

## Sicherungen

**Einstellungen → Allgemein → Sicherung speichern** gibt dir eine ZIP-Datei mit Identität, Credits,
Servern, der Liste der freigegebenen Dateien, Statistiken und Einstellungen. **Sicherung
wiederherstellen**, auf diesem oder einem neuen Computer, setzt sie beim nächsten Start von openmule ein;
was sie ersetzt, bleibt in einem Ordner `replaced-…` bei deinen Daten.

Die Downloads sind nicht dabei: Um auch sie zu behalten, beende openmule und kopiere den ganzen
Datenordner.

Halte Sicherungen geheim: Wer deine Identität hat, kann deine Credits nutzen, und die Einstellungen
enthalten deine Zugriffstokens. Verwende dieselbe Identität nicht auf zwei Computern gleichzeitig.

## Deinstallieren

Beim Deinstallieren bleibt der Datenordner erhalten. Lösche ihn von Hand, um alles zu entfernen,
nachdem du die Downloads herausgeholt hast, die du behalten willst.
