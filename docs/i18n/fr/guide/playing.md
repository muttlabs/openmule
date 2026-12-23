# Lire et prévisualiser

Quand vous utilisez openmule depuis un navigateur, vous pouvez regarder et écouter sans télécharger
le fichier sur votre appareil. Sur l’ordinateur où se trouvent les fichiers, l’application de bureau
les ouvre avec vos programmes habituels.

## Vidéos et musique

Choisissez **Lire** sur un fichier de **Bibliothèque** ou de **Transferts**. Cela marche pendant
le téléchargement : activez *Dans l’ordre, pour l’aperçu* pour que le début arrive en premier.

- Ce que votre navigateur sait lire est envoyé tel quel. Le reste (AVI, WMV, MKV avec son AC-3 ou
  DTS…) est converti à la volée avec `ffmpeg`. L’image Docker l’inclut ; avec le service,
  installez-le de façon à ce qu’il soit dans le `PATH`.
- Convertir seulement le son coûte peu. Convertir l’image demande un processeur assez rapide.
- Les fichiers de plus de dix minutes reprennent où vous les aviez laissés dans ce navigateur, et
  l’épisode ou la chanson qui suit dans le dossier s’enchaîne tout seul.
- S’il y a plusieurs pistes audio, vous pouvez choisir laquelle.

## Sous-titres

Le lecteur propose les sous-titres texte contenus dans la vidéo, et les fichiers `.srt` et `.vtt`
placés à côté avec le même nom (`Film.srt`, `Film.es.srt`). Les sous-titres en image, comme ceux des
DVD et Blu-ray, ne sont pas affichés.

## Autres fichiers

**Aperçu** montre les images, les PDF, le texte et les noms contenus dans les ZIP et RAR. Les
détails d’une vidéo montrent quelques images, sa résolution, et les langues du son et des
sous-titres.

Pour regarder sur une télé ou dans VLC, utilisez un lien temporaire : voyez
[Bibliothèque et partage](library.md).

Un jeton d’accès en lecture seule ne peut pas ouvrir de fichiers.
