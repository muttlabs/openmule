# Dépannage

La page **Réseau** dit ce qui ne va pas et comment le corriger, et montre le journal.

## J’ai un Low ID

Voyez [Obtenir un High ID](high-id.md). Si vous venez d’ouvrir les ports, déconnectez-vous du serveur
puis reconnectez-vous.

## Les téléchargements ne démarrent pas

- *En file d’attente* est normal : chaque source sert quelques personnes à la fois.
- Sans sources, le fichier est peut-être trop rare. Laissez-le là : elles peuvent apparaître dans
  quelques jours.
- Vérifiez que vous êtes connecté à un serveur et à Kad.

## C’est lent

- Obtenez un High ID et partagez davantage.
- Ne limitez pas trop l’envoi : vos crédits en dépendent.
- Plusieurs téléchargements à la fois utilisent mieux votre connexion qu’un seul.

## Il ne se connecte à aucun serveur

Les serveurs vont et viennent. Essayez-en un autre dans **Réseau**, ou retéléchargez la liste en
ajoutant son URL. Kad fonctionne sans serveurs.

## L’interface web ne s’ouvre pas

- Par défaut, le service ne répond que sur sa propre machine. Voyez
  [Accès à distance](remote-access.md).
- Vérifiez que rien d’autre n’utilise le port 4680.

## J’ai perdu le jeton d’accès

C’est `api_token` dans `openmule.toml`, dans le [dossier de données](updates.md). Vous pouvez l’y
changer puis redémarrer.

## Docker ne peut pas écrire les fichiers

L’utilisateur du conteneur doit être propriétaire des dossiers montés. Voyez [Docker](docker.md).

## Une vidéo ne se lit pas dans le navigateur

Installez `ffmpeg` sur la machine qui exécute openmule. Voyez
[Lire et prévisualiser](playing.md).

## Il dit qu’une autre instance tourne

Deux openmule sur le même ordinateur ne peuvent pas utiliser les mêmes ports ni le même dossier de
données. Si l’application de bureau en trouve un déjà lancé, elle s’y connecte.

## Signaler un problème

Regardez les [tickets ouverts](https://github.com/muttlabs/openmule/issues), et ouvrez-en un si le
vôtre n’y est pas. Indiquez votre système, la version (**Réglages → Général**) et ce que dit
le journal. Retirez du journal ce que vous ne voulez pas publier, comme les adresses IP. Les
problèmes de sécurité passent par la [politique de sécurité](../../../../SECURITY.md).
