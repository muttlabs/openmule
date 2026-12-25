# Docker

La imagen es `muttlabs/openmule` en Docker Hub y `ghcr.io/muttlabs/openmule` en GitHub, para
amd64, arm64 y armv7. Etiquetas: `latest`, `X.Y` y `X.Y.Z` para las versiones normales,
`X.Y.Z-rc.N` para las de prueba.

## Arrancarlo

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule   # muestra el token de acceso creado en el primer arranque
```

Abre `http://<host>:4680` y escribe el token.

[docker/compose.yaml](../../../../docker/compose.yaml) es un ejemplo completo para Docker Compose.

## Carpetas

| En el contenedor | Qué es |
|---|---|
| `/config` | ajustes, identidad, créditos, lista de servidores |
| `/data/temp` | descargas a medias |
| `/data/incoming` | descargas terminadas, que se comparten |

- Para compartir más carpetas, móntalas y ponlas en `OPENMULE_SHARED_DIRS`, separadas por comas.
- `--user` decide de quién son los archivos. Usa el usuario y el grupo dueños de las carpetas en
  el equipo, o openmule no podrá escribir en ellas.
- Cualquier ajuste se puede dar como variable: mira [Configuración](configuration.md).
- El horario de velocidad va con el reloj del contenedor. Pon tu zona horaria con
  `-e TZ=Europe/Madrid`.

## ID alta

`-p` abre los puertos en el equipo donde corre Docker, no en tu router. Redirige **TCP 4662** y
**UDP 4672** en el router hacia ese equipo.

openmule no puede abrirlos solo desde la red por defecto de Docker. En Linux sí puede si el
contenedor usa la red del propio equipo: `--network host` en lugar de las opciones `-p`, o
`network_mode: host` en Compose sin `ports:`. Los puertos 4662, 4672 y 4680 tienen que estar
libres en el equipo.

## A través de un contenedor VPN

Da a openmule la red del contenedor de la VPN con `network_mode: "service:vpn"` y pasa sus `ports:`
al servicio de la VPN. Para tener ID alta, la VPN tiene que redirigir los puertos.

## Actualizar

```sh
docker pull muttlabs/openmule:latest
docker rm -f openmule   # y luego el mismo docker run de antes
```

Con Compose: `docker compose pull && docker compose up -d`. Tus datos siguen en las carpetas
montadas.
