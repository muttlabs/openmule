# Desktop-App

Die Desktop-App enthält alles: installieren, fertig. Du findest sie auf der Seite mit den
[Versionen](https://github.com/muttlabs/openmule/releases). Versionen wie `0.2.0-rc.1` sind
Testversionen; nimm die neueste normale, außer du willst beim Testen helfen.

Die Installer sind nicht mit den kostenpflichtigen Zertifikaten von Apple oder Microsoft signiert,
die Hunderte Dollar im Jahr kosten. Dein System bittet dich deshalb, den ersten Start zu bestätigen.

## Windows

Windows 10 und 11.

1. Lade `openmule_<version>_x64-setup.exe` herunter, oder `_arm64-setup.exe` für Arm-Geräte. Für x64
   gibt es auch eine `.msi`, für verwaltete Installationen.
2. Starte die Datei. Wenn SmartScreen *Der Computer wurde durch Windows geschützt* meldet, klicke auf
   **Weitere Informationen** und dann auf **Trotzdem ausführen**.
3. Erlaube openmule in der Windows-Firewall, wenn sie fragt, für private und öffentliche Netzwerke,
   damit andere dich erreichen.

Der Installer ergänzt Microsoft Edge WebView2, falls es fehlt.

## macOS

1. Lade `openmule_<version>_aarch64.dmg` für Apple silicon (M1 und neuer) oder `_x64.dmg` für Intel
   herunter.
2. Öffne die Datei und ziehe **openmule** nach **Programme**.
3. Öffne openmule. macOS meldet, dass es den Entwickler nicht prüfen kann: Klicke auf **Fertig**,
   öffne **Systemeinstellungen → Datenschutz & Sicherheit**, scrolle nach unten und klicke auf
   **Dennoch öffnen**.

Das machst du nur einmal. Wenn macOS meldet, die App *ist beschädigt und kann nicht geöffnet
werden*, führe dies im Terminal aus und öffne sie erneut:

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

## Linux

| Format | Für | Installation |
|---|---|---|
| `.AppImage` | jede Distribution | `chmod +x openmule_*.AppImage`, dann starten |
| `.deb` | Debian, Ubuntu, Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora, openSUSE… | `sudo dnf install ./openmule-*.rpm` |

Die App braucht WebKitGTK 4.1; die Pakete `.deb` und `.rpm` installieren es mit.

## Schließen und beenden

Wenn du das Fenster schließt, läuft openmule im Infobereich weiter (auf macOS in der Menüleiste) und
die Downloads gehen weiter. Zum Beenden wähle **Quit** im Menü des Symbols.

Nach dem ersten Start öffnen sich `ed2k://`-Links, die du im Browser anklickst, in openmule.

Unter **Einstellungen → Allgemein** kannst du openmule beim Anmelden von selbst im Infobereich öffnen
lassen und den Computer wach halten, solange Dateien übertragen werden.

Weiter geht es mit [Erste Schritte](first-steps.md).
