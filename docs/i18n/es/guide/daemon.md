# Servidor o NAS

`openmuled` es openmule sin ventana, para servidores, NAS y otros equipos siempre encendidos. Se
usa desde el navegador. Si prefieres contenedores, mira [Docker](docker.md).

## Arrancarlo

Descarga el archivo `openmuled` de tu sistema (Linux, Windows o macOS) de la página de
[versiones](https://github.com/muttlabs/openmule/releases), descomprímelo y ejecuta:

```sh
./openmuled                                       # la carpeta de datos por defecto
./openmuled --data-dir /srv/openmule              # otra
./openmuled --config /etc/openmule/openmule.toml  # otro archivo de ajustes
```

Abre <http://127.0.0.1:4680> en ese mismo equipo. Para abrirlo desde otros dispositivos, mira
[Acceso remoto](remote-access.md).

## Arrancarlo con el sistema

En Linux con systemd, guarda esto como `/etc/systemd/system/openmule.service`, con tu usuario y tus
rutas. No separes los archivos que venían juntos: la carpeta `ui` es la interfaz web.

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

Después ejecuta `sudo systemctl enable --now openmule`.

## Otras órdenes

```sh
openmuled print-config             # los ajustes en uso, en TOML
openmuled health                   # código de salida 0 si el servicio responde
openmuled mcp --url URL --token T  # para asistentes de IA
openmuled --version
```

## Registro

El registro sale por la salida de errores (`journalctl -u openmule` con systemd).
`OPENMULE_LOG=debug` muestra más, y `OPENMULE_LOG_FORMAT=json` escribe un objeto JSON por línea.
