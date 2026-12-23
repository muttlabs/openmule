# Server or NAS

`openmuled` is openmule without a window, for servers, NAS boxes and other machines that are
always on. You use it from a browser. If you prefer containers, see [Docker](docker.md).

## Start it

Download the `openmuled` archive for your system (Linux, Windows or macOS) from the
[Releases](https://github.com/muttlabs/openmule/releases) page, unpack it and run:

```sh
./openmuled                                       # the default data folder
./openmuled --data-dir /srv/openmule              # another one
./openmuled --config /etc/openmule/openmule.toml  # another settings file
```

Open <http://127.0.0.1:4680> on the same machine. To open it from other devices, see
[Remote access](remote-access.md).

## Start it with the system

On Linux with systemd, save this as `/etc/systemd/system/openmule.service`, with your own user
and paths. Keep the archive's files together: the `ui` folder is the web UI.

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

Then run `sudo systemctl enable --now openmule`.

## Other commands

```sh
openmuled print-config             # the settings in use, as TOML
openmuled health                   # exit code 0 when the daemon answers
openmuled mcp --url URL --token T  # for AI assistants
openmuled --version
```

## Logs

Logs go to standard error (`journalctl -u openmule` with systemd). `OPENMULE_LOG=debug` shows
more, and `OPENMULE_LOG_FORMAT=json` writes one JSON object per line.
