# ADR 0008 – Container images for headless deployment

## Decision
We publish an official **`openmuled` OCI image** with every release.

- **Contents**: a static (musl) `openmuled` binary plus the web UI bundle on
  Alpine with CA certificates and `ffmpeg`. The base was `distroless/static`
  until the web UI got a player: on a NAS, converting what browsers can't play
  is worth the extra size. It runs as a non-root user (65532);
  `user: "UID:GID"` matches NAS bind-mount owners.
- **Architectures**: `linux/amd64` and `linux/arm64` (Raspberry Pi and most
  NAS boxes), built natively per architecture with musl in a multi-stage `Dockerfile`
  (the UI stage runs on the build platform). Multi-arch images come from
  `docker buildx` on native runners, not QEMU.
- **Layout**:
  - `/config`: settings, met files, `nodes.dat`, keys.
  - `/data/temp`: part files.
  - `/data/incoming`: completed files.
  - `/data/shared`: optional, read-only shares.
- **Ports**: `4662/tcp` and `4672/udp` (eD2K/Kad; must be published for a
  High ID) and the API/web UI port (default `4680/tcp`, configurable).
- **Health**: a `HEALTHCHECK` that calls `/healthz`. Graceful stop within the
  default 10 s.
- **Networking**: UPnP/PCP rarely works from a bridged container. The docs
  recommend publishing the ports manually or using `network_mode: host`, and
  the web UI shows a clear "LowID: forward ports X/Y" hint. A
  `docker-compose.yml` example covers routing traffic through a VPN container
  (`network_mode: service:vpn`).
- **Tags**: `latest`, `X.Y.Z`, `X.Y`, `edge` (main). Images are signed
  (cosign) and come with an SBOM.

## Consequences
The headless rules in ADR 0005 (environment-variable configuration, stdout
logs, separate volumes, graceful shutdown) are requirements for the engine
from M1 on. Retrofitting them would be costly.

## Alternatives
Distribution packages and systemd units are also provided (`.deb`/`.rpm`,
systemd service with `DynamicUser=`), but the container is the primary
server distribution.
