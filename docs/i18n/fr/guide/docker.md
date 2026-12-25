# Docker

L’image est `muttlabs/openmule` sur Docker Hub et `ghcr.io/muttlabs/openmule` sur GitHub, pour
amd64, arm64 et armv7. Étiquettes : `latest`, `X.Y` et `X.Y.Z` pour les versions normales,
`X.Y.Z-rc.N` pour les versions de test.

## Le lancer

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule   # affiche le jeton d’accès créé au premier lancement
```

Ouvrez `http://<host>:4680` et saisissez le jeton.

[docker/compose.yaml](../../../../docker/compose.yaml) est un exemple complet pour Docker Compose.

## Dossiers

| Dans le conteneur | Contenu |
|---|---|
| `/config` | réglages, identité, crédits, liste de serveurs |
| `/data/temp` | téléchargements inachevés |
| `/data/incoming` | téléchargements terminés, qui sont partagés |

- Pour partager d’autres dossiers, montez-les et indiquez-les dans `OPENMULE_SHARED_DIRS`, séparés
  par des virgules.
- `--user` décide à qui appartiennent les fichiers. Utilisez l’utilisateur et le groupe
  propriétaires des dossiers sur la machine, sinon openmule ne pourra pas y écrire.
- Tout réglage peut être donné comme variable : voyez [Configuration](configuration.md).
- L’horaire de vitesse suit l’horloge du conteneur. Indiquez votre fuseau avec `-e TZ=Europe/Paris`.

## High ID

`-p` ouvre les ports sur la machine qui exécute Docker, pas sur votre routeur. Redirigez **TCP 4662**
et **UDP 4672** sur le routeur vers cette machine.

openmule ne peut pas les ouvrir lui-même depuis le réseau par défaut de Docker. Sous Linux, il le
peut si le conteneur utilise le réseau de la machine : `--network host` à la place des options `-p`,
ou `network_mode: host` dans Compose sans `ports:`. Les ports 4662, 4672 et 4680 doivent alors être
libres sur la machine.

## À travers un conteneur VPN

Donnez à openmule le réseau du conteneur VPN avec `network_mode: "service:vpn"`, et déplacez ses
`ports:` vers le service VPN. Pour un High ID, le VPN doit rediriger les ports.

## Mettre à jour

```sh
docker pull muttlabs/openmule:latest
docker rm -f openmule   # puis le même docker run qu’avant
```

Avec Compose : `docker compose pull && docker compose up -d`. Vos données restent dans les dossiers
montés.
