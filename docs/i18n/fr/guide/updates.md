# Mises à jour et vos données

## Mettre à jour

openmule cherche une nouvelle version une fois par jour et vous prévient dans la barre du bas. Rien
n’est installé sans vous.

- **Application de bureau** : cliquez sur l’avis. openmule télécharge la nouvelle version, vérifie
  sa signature, l’installe et redémarre. Vos téléchargements continuent.
- **Service** : remplacez les fichiers par ceux de la nouvelle archive et redémarrez-le.
- **Docker** : récupérez la nouvelle image et recréez le conteneur. Voyez [Docker](docker.md).

**Réglages → Général** indique la version que vous avez. Les versions de test (`-rc`) ne sont
proposées que si vous en utilisez déjà une. Pour arrêter cette vérification, désactivez *Me prévenir quand une nouvelle version sort*.

## Où sont vos données

| Système | Dossier |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `~/.config/openmule`, ou `$XDG_CONFIG_HOME/openmule` |
| Docker | `/config` |

Il contient vos réglages (`openmule.toml`), votre identité, les crédits, la liste des serveurs et
celle des fichiers partagés. Les dossiers `Temp` et `Incoming`, avec vos téléchargements, y sont
aussi si vous ne les avez pas déplacés.

## Sauvegardes

Quittez openmule et copiez tout le dossier. Ce qui ne peut pas être recréé : `userhash.dat` et
`cryptkey.dat` (votre identité), et `clients.met` (les crédits que d’autres ont gagnés chez vous).
Gardez-les pour vous : qui a votre identité peut utiliser vos crédits.

## Désinstaller

La désinstallation laisse le dossier de données en place. Supprimez-le à la main pour tout effacer,
après en avoir sorti les téléchargements que vous voulez garder.
