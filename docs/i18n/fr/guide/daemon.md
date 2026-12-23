# Serveur ou NAS

`openmuled` est openmule sans fenêtre, pour les serveurs, les NAS et les autres machines toujours
allumées. Il s’utilise depuis un navigateur. Si vous préférez les conteneurs, voyez
[Docker](docker.md).

## Le lancer

Téléchargez l’archive `openmuled` de votre système (Linux, Windows ou macOS) depuis la page des
[versions](https://github.com/muttlabs/openmule/releases), décompressez-la et lancez :

```sh
./openmuled                                       # le dossier de données par défaut
./openmuled --data-dir /srv/openmule              # un autre
./openmuled --config /etc/openmule/openmule.toml  # un autre fichier de réglages
```

Ouvrez <http://127.0.0.1:4680> sur la même machine. Pour l’ouvrir depuis d’autres appareils, voyez
[Accès à distance](remote-access.md).

## Le lancer avec le système

Sous Linux avec systemd, enregistrez ceci dans `/etc/systemd/system/openmule.service`, avec votre
utilisateur et vos chemins. Gardez ensemble les fichiers de l’archive : le dossier `ui` est
l’interface web.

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

Puis exécutez `sudo systemctl enable --now openmule`.

## Autres commandes

```sh
openmuled print-config             # les réglages utilisés, en TOML
openmuled health                   # code de sortie 0 si le service répond
openmuled mcp --url URL --token T  # pour les assistants IA
openmuled --version
```

## Journal

Le journal est écrit sur la sortie d’erreur (`journalctl -u openmule` avec systemd).
`OPENMULE_LOG=debug` en montre plus, et `OPENMULE_LOG_FORMAT=json` écrit un objet JSON par ligne.
