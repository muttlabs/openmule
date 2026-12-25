# Docker

Das Image heißt `muttlabs/openmule` auf Docker Hub und `ghcr.io/muttlabs/openmule` auf GitHub, für
amd64, arm64 und armv7. Tags: `latest`, `X.Y` und `X.Y.Z` für normale Versionen, `X.Y.Z-rc.N` für
Testversionen.

## Starten

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule   # zeigt das beim ersten Start erzeugte Zugriffstoken
```

Öffne `http://<host>:4680` und gib das Token ein.

[docker/compose.yaml](../../../../docker/compose.yaml) ist ein vollständiges Beispiel für Docker Compose.

## Ordner

| Im Container | Inhalt |
|---|---|
| `/config` | Einstellungen, Identität, Credits, Serverliste |
| `/data/temp` | unfertige Downloads |
| `/data/incoming` | fertige Downloads, die freigegeben werden |

- Um weitere Ordner freizugeben, binde sie ein und trage sie durch Kommas getrennt in
  `OPENMULE_SHARED_DIRS` ein.
- `--user` legt fest, wem die Dateien gehören. Nimm den Benutzer und die Gruppe, denen die Ordner auf
  dem Gerät gehören, sonst kann openmule dort nicht schreiben.
- Jede Einstellung lässt sich als Variable angeben: siehe [Konfiguration](configuration.md).
- Der Zeitplan fürs Tempo richtet sich nach der Uhr des Containers. Deine Zeitzone setzt du mit
  `-e TZ=Europe/Berlin`.

## High ID

`-p` öffnet die Ports auf dem Gerät, auf dem Docker läuft, nicht auf deinem Router. Leite dort
**TCP 4662** und **UDP 4672** an dieses Gerät weiter.

Aus dem Standardnetz von Docker kann openmule sie nicht selbst öffnen. Unter Linux geht es, wenn der
Container das Netz des Geräts nutzt: `--network host` statt der `-p`-Optionen, oder
`network_mode: host` in Compose ohne `ports:`. Die Ports 4662, 4672 und 4680 müssen dann auf dem
Gerät frei sein.

## Über einen VPN-Container

Gib openmule mit `network_mode: "service:vpn"` das Netz des VPN-Containers und verschiebe seine
`ports:` zum VPN-Dienst. Für eine High ID muss das VPN die Ports weiterleiten.

## Aktualisieren

```sh
docker pull muttlabs/openmule:latest
docker rm -f openmule   # dann derselbe docker run wie zuvor
```

Mit Compose: `docker compose pull && docker compose up -d`. Deine Daten bleiben in den eingebundenen
Ordnern.
