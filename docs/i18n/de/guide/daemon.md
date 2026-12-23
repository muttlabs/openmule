# Server oder NAS

`openmuled` ist openmule ohne Fenster, für Server, NAS und andere Geräte, die immer laufen. Du
bedienst es im Browser. Wenn du lieber Container nutzt, siehe [Docker](docker.md).

## Starten

Lade das `openmuled`-Archiv für dein System (Linux, Windows oder macOS) von der Seite mit den
[Versionen](https://github.com/muttlabs/openmule/releases) herunter, entpacke es und starte:

```sh
./openmuled                                       # der normale Datenordner
./openmuled --data-dir /srv/openmule              # ein anderer
./openmuled --config /etc/openmule/openmule.toml  # eine andere Einstellungsdatei
```

Öffne <http://127.0.0.1:4680> auf demselben Gerät. Wie du es von anderen Geräten öffnest, steht
unter [Fernzugriff](remote-access.md).

## Mit dem System starten

Unter Linux mit systemd speichere dies als `/etc/systemd/system/openmule.service`, mit deinem
Benutzer und deinen Pfaden. Lass die Dateien des Archivs zusammen: Der Ordner `ui` ist die
Weboberfläche.

```ini
[Unit]
Description=openmule
After=network-online.target
Wants=network-online.target

[Service]
User=openmule
WorkingDirectory=/opt/openmule
ExecStart=/opt/openmule/openmuled --data-dir /srv/openmule
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Führe dann `sudo systemctl enable --now openmule` aus.

## Weitere Befehle

```sh
openmuled print-config             # die verwendeten Einstellungen, als TOML
openmuled health                   # Exit-Code 0, wenn der Dienst antwortet
openmuled mcp --url URL --token T  # für KI-Assistenten
openmuled --version
```

## Protokoll

Das Protokoll geht an die Standardfehlerausgabe (`journalctl -u openmule` mit systemd).
`OPENMULE_LOG=debug` zeigt mehr, und `OPENMULE_LOG_FORMAT=json` schreibt ein JSON-Objekt pro Zeile.
