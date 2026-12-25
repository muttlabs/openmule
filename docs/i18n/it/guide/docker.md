# Docker

L’immagine è `muttlabs/openmule` su Docker Hub e `ghcr.io/muttlabs/openmule` su GitHub, per amd64,
arm64 e armv7. Tag: `latest`, `X.Y` e `X.Y.Z` per le versioni normali, `X.Y.Z-rc.N` per quelle di
prova.

## Avviarlo

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule   # mostra il token di accesso creato al primo avvio
```

Apri `http://<host>:4680` e inserisci il token.

[docker/compose.yaml](../../../../docker/compose.yaml) è un esempio completo per Docker Compose.

## Cartelle

| Nel container | Contenuto |
|---|---|
| `/config` | impostazioni, identità, crediti, elenco dei server |
| `/data/temp` | download incompleti |
| `/data/incoming` | download completati, che vengono condivisi |

- Per condividere altre cartelle, montale ed elencale in `OPENMULE_SHARED_DIRS`, separate da virgole.
- `--user` decide di chi sono i file. Usa l’utente e il gruppo proprietari delle cartelle sulla
  macchina, altrimenti openmule non può scriverci.
- Qualsiasi impostazione si può dare come variabile: vedi [Configurazione](configuration.md).
- L’orario della velocità segue l’orologio del container. Imposta il tuo fuso con `-e TZ=Europe/Rome`.

## High ID

`-p` apre le porte sulla macchina dove gira Docker, non sul router. Inoltra **TCP 4662** e
**UDP 4672** sul router verso quella macchina.

openmule non può aprirle da solo dalla rete predefinita di Docker. Su Linux può farlo se il container
usa la rete della macchina: `--network host` al posto delle opzioni `-p`, oppure
`network_mode: host` in Compose senza `ports:`. Le porte 4662, 4672 e 4680 devono allora essere
libere sulla macchina.

## Attraverso un container VPN

Dai a openmule la rete del container VPN con `network_mode: "service:vpn"`, e sposta le sue `ports:`
nel servizio VPN. Per un High ID, la VPN deve inoltrare le porte.

## Aggiornare

```sh
docker pull muttlabs/openmule:latest
docker rm -f openmule   # poi lo stesso docker run di prima
```

Con Compose: `docker compose pull && docker compose up -d`. I tuoi dati restano nelle cartelle
montate.
