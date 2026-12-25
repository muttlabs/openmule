# Réseaux, VPN et vitesse

openmule utilise deux réseaux à la fois : **eD2K**, avec des serveurs, et **Kad**, sans serveur.

## Serveurs

openmule télécharge une liste de serveurs au premier lancement et se connecte à l’un d’eux. Dans
**Réseau**, vous pouvez vous connecter à un autre, en ajouter un par son adresse, ou toute une
liste par l’URL de son `server.met`. Coller un lien `ed2k://|server|…` marche aussi.

Méfiez-vous des listes de sites inconnus : certains serveurs espionnent ou annoncent des faux.

## Kad

Il se connecte tout seul et ne vous demande rien. S’il ne trouve pas de contacts, vérifiez
*URL d’amorçage Kad (nodes.dat)* dans **Réglages → Avancé**.

## Ports

TCP 4662 et UDP 4672 par défaut. Vous pouvez les changer dans **Réglages → Réseau et ports**, ou demander *Nouveaux ports aléatoires à chaque démarrage*, ce qui exige un routeur qui ouvre les
ports tout seul. Le symbole ↻ marque les réglages qui demandent un redémarrage.

## Obfuscation

*Cacher mon trafic aux filtres simples* est activé par défaut et fonctionne comme dans eMule et
aMule. Cela évite que certains fournisseurs vous ralentissent ; cela ne vous rend pas anonyme.
*Ne parler qu’aux clients qui masquent leur trafic* refuse tous les autres : vous aurez moins de
sources.

## VPN

Écrivez l’adresse IPv4 du VPN dans *Adresse réseau à utiliser*. Tout le trafic eD2K et Kad passe
alors par lui. Si le VPN tombe, openmule arrête tout au lieu d’utiliser votre connexion normale, et
reprend quand l’adresse revient.

## Proxy

*Proxy* accepte les adresses `socks5://` et `http://`, avec `user:password@` si nécessaire. Il ne
couvre que TCP : Kad et le reste du trafic UDP passent en direct. Pour la confidentialité, utilisez
un VPN.

## IPv6

Activé par défaut, sauf avec un proxy ou une adresse réseau fixe. Il aide surtout avec un Low ID.

- openmule demande aussi au routeur d’ouvrir les ports pour IPv6. Si le routeur ne sait pas le
  faire, autorisez-les dans son pare-feu IPv6.
- Votre adresse IPv6 n’est donnée aux autres qu’une fois qu’on sait qu’elle fonctionne. Cela se
  change dans *Partager mon adresse IPv6*.
- Les serveurs et Kad lui-même utilisent toujours IPv4.

## Autres ordinateurs à la maison

Avec *Trouver openmule sur mon réseau local* activé sur les deux, deux ordinateurs téléchargent l’un
de l’autre à pleine vitesse, sans utiliser votre connexion internet, vos limites ni la file. Les
autres voient que vous utilisez openmule, pas ce que vous partagez. Il utilise le port UDP 5353.

## Vitesse

Dans **Réglages → Bande passante**, vous pouvez choisir un préréglage ou vos propres limites ; `0`
signifie aucune. Si la navigation devient lente quand openmule tourne, limitez l’envoi à environ
80 % de ce que donne votre connexion.

Enregistrez les limites comme profil, par exemple *Nuit*, et changez de profil depuis la barre du
haut.

Plus bas, **Horaire** change de profil tout seul : *Nuit* de 23:00 à 08:00, ou *Travail* en semaine. Le
reste du temps, vos limites habituelles s’appliquent, et un profil choisi dans la barre du haut reste
jusqu’au prochain changement de l’horaire.
