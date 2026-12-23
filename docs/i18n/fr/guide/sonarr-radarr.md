# Sonarr et Radarr

[Sonarr](https://sonarr.tv) et [Radarr](https://radarr.video) peuvent chercher sur eD2K et Kad à
travers openmule et importer ce qu’il télécharge. Pour eux, openmule ressemble à un indexeur Torznab
et à un client de téléchargement aria2.

## Le configurer

Créez d’abord un jeton dans **Réglages → Accès à distance**, avec les droits *Utilisation (télécharger, rechercher…)*. Ensuite, dans chaque programme :

1. **Settings → Download Clients → + → Aria2**

   | Champ | Valeur |
   |---|---|
   | Host, Port | où se trouve openmule, `4680` |
   | XML RPC Path | `/rpc/sonarr` dans Sonarr, `/rpc/radarr` dans Radarr |
   | Secret Token | le jeton |

2. **Settings → Indexers → + → Torznab**

   | Champ | Valeur |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | le jeton |
   | Download Client (réglages avancés) | celui de l’étape 1 |

Si vous utilisez aussi un client torrent, choisissez-le comme *Download Client* de vos autres
indexeurs : openmule refuse les torrents.

## Dossiers

Les programmes cherchent les fichiers terminés au chemin qu’openmule leur donne. Avec Docker, montez
le dossier des téléchargements terminés d’openmule au même chemin dans tous les conteneurs, ou
ajoutez un *Remote Path Mapping*.

Si ce dossier et la bibliothèque sont sur le même disque, et que le programme voit les deux dans un
seul dossier monté, l’importation ne prend pas plus de place (c’est un lien physique). Sinon, c’est
une deuxième copie.

## À quoi s’attendre

- Les files d’attente d’eD2K sont lentes. Cela marche mieux à côté d’autres sources, et pour des
  titres anciens ou rares.
- Une recherche prend jusqu’à 40 secondes pour chaque titre que porte la série ou le film.
- Des noms comme `Temporada 1 Capitulo 2` deviennent `Title S01E02 …` quand il s’agit clairement de
  l’épisode demandé. Les films sans année dans leur nom sont listés, mais les programmes ne les
  prennent pas.
- Les téléchargements vont dans une catégorie au nom du programme, qui peut avoir son dossier. Ils
  restent partagés après l’importation.
- Un téléchargement qui ne reçoit rien pendant trois jours est abandonné, et le programme en cherche
  un autre. openmule l’annule s’il n’avait rien, et le met en pause sinon.
- eD2K n’a pas de liste des nouveaux fichiers. Les résultats de vos
  [recherches enregistrées](searching.md) la remplacent.
