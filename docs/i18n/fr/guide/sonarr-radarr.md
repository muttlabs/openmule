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

**Ne laissez pas *Download Client* vide** si vous utilisez aussi un client torrent. Pour Sonarr et
Radarr, les résultats d’openmule sont des torrents : ils peuvent les envoyer à ce client, où ils ne
démarrent jamais. Choisissez aussi le client torrent dans vos autres indexeurs, car openmule refuse
les torrents.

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

## Si quelque chose ne marche pas

- **openmule n’apparaît pas dans la recherche interactive.** Le client de téléchargement ne suffit pas :
  ajoutez aussi l’indexeur (étape 2), avec *Enable Interactive Search* activé.
- **L’indexeur est là, mais ne trouve rien.** Vérifiez qu’openmule est connecté et cherchez le même titre
  dans openmule. Les programmes utilisent le titre qu’ils connaissent, souvent l’anglais. Les fichiers
  dont le nom n’indique pas clairement l’épisode sont écartés, tout comme les faux probables.
- **Le téléchargement n’est pas dans openmule.** Regardez dans **Tous** : **Actifs** ne montre que ce qui
  reçoit des données à cet instant. S’il n’y est pas, il est sans doute parti vers votre client torrent :
  choisissez le *Download Client* dans l’indexeur, retirez le téléchargement de l’autre client et
  redemandez-le.
- **Un téléchargement lancé dans openmule n’est pas dans *Activity*.** Les programmes ne voient que ce
  qu’ils ont demandé. Une fois terminé, utilisez leur *Manual Import*.
- **Il se termine mais n’est pas importé.** Le programme ne voit pas le fichier à ce chemin : voir
  [Dossiers](#dossiers).
