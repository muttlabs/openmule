# Server o NAS

`openmuled` è openmule senza finestra, per server, NAS e altre macchine sempre accese. Si usa dal
browser. Se preferisci i container, vedi [Docker](docker.md).

## Avviarlo

Scarica l’archivio `openmuled` per il tuo sistema (Linux, Windows o macOS) dalla pagina delle
[versioni](https://github.com/muttlabs/openmule/releases), scompattalo ed esegui:

```sh
./openmuled                                       # la cartella dati predefinita
./openmuled --data-dir /srv/openmule              # un’altra
./openmuled --config /etc/openmule/openmule.toml  # un altro file di impostazioni
```

Apri <http://127.0.0.1:4680> sulla stessa macchina. Per aprirlo da altri dispositivi, vedi
[Accesso remoto](remote-access.md).

## Avviarlo con il sistema

Su Linux con systemd, salva questo come `/etc/systemd/system/openmule.service`, con il tuo utente e i
tuoi percorsi. Tieni insieme i file dell’archivio: la cartella `ui` è l’interfaccia web.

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

Poi esegui `sudo systemctl enable --now openmule`.

## Altri comandi

```sh
openmuled print-config             # le impostazioni in uso, in TOML
openmuled health                   # codice di uscita 0 se il servizio risponde
openmuled mcp --url URL --token T  # per gli assistenti IA
openmuled --version
```

## Registro

Il registro esce sullo standard error (`journalctl -u openmule` con systemd). `OPENMULE_LOG=debug`
mostra di più, e `OPENMULE_LOG_FORMAT=json` scrive un oggetto JSON per riga.
