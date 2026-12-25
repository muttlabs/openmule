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

**Réglages → Général → Enregistrer une sauvegarde** vous donne un fichier ZIP avec votre identité, vos
crédits, vos serveurs, la liste des fichiers partagés, vos statistiques et vos réglages. **Restaurer une
sauvegarde**, sur cet ordinateur ou un nouveau, la met en place au prochain démarrage d’openmule ; ce
qu’elle remplace est gardé dans un dossier `replaced-…` avec vos données.

Elle ne contient pas les téléchargements : pour les garder aussi, quittez openmule et copiez tout le
dossier de données.

Gardez vos sauvegardes pour vous : qui a votre identité peut utiliser vos crédits, et les réglages
contiennent vos jetons d’accès. N’utilisez pas la même identité sur deux ordinateurs à la fois.

## Désinstaller

La désinstallation laisse le dossier de données en place. Supprimez-le à la main pour tout effacer,
après en avoir sorti les téléchargements que vous voulez garder.
