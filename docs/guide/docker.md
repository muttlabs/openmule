# Docker

The image is `muttlabs/openmule` on Docker Hub and `ghcr.io/muttlabs/openmule` on GitHub, for
amd64, arm64 and armv7. Tags: `latest`, `X.Y` and `X.Y.Z` for releases, `X.Y.Z-rc.N` for test
versions.

## Start it

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule   # shows the access token made on the first start
```

Open `http://<host>:4680` and enter the token.

[docker/compose.yaml](../../docker/compose.yaml) is a complete example for Docker Compose.

## Folders

| In the container | What |
|---|---|
| `/config` | settings, identity, credits, server list |
| `/data/temp` | unfinished downloads |
| `/data/incoming` | finished downloads, which are shared |

- To share more folders, mount them and list them in `OPENMULE_SHARED_DIRS`, separated by
  commas.
- `--user` decides who owns the files. Use the user and group that own the folders on the host,
  or openmule can't write in them.
- Any setting can be given as a variable: see [Configuration](configuration.md).
- The speed schedule goes by the container's clock. Set your time zone with `-e TZ=Europe/Madrid`.

## High ID

`-p` opens the ports on the machine that runs Docker, not on your router. Forward **TCP 4662**
and **UDP 4672** on the router to that machine.

openmule can't open them by itself from Docker's default network. On Linux it can if the
container uses the machine's own network: `--network host` in place of the `-p` options, or
`network_mode: host` in Compose without `ports:`. Ports 4662, 4672 and 4680 must then be free on
the machine.

## Through a VPN container

Give openmule the network of the VPN container with `network_mode: "service:vpn"`, and move its
`ports:` to the VPN service. For a High ID, the VPN has to forward the ports.

## Update

```sh
docker pull muttlabs/openmule:latest
docker rm -f openmule   # then the same docker run as before
```

With Compose: `docker compose pull && docker compose up -d`. Your data stays in the mounted
folders.
