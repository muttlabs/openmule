# Obtenir un High ID

Les autres ne peuvent se connecter à vous que si vos ports sont ouverts. Sur eD2K, cela s’appelle un
**High ID** ; sur Kad, être **ouvert** plutôt que derrière un pare-feu. Avec un Low ID, vous
téléchargez aussi, mais depuis moins de sources et plus lentement.

La barre du bas et la page **Réseau** montrent lequel vous avez.

## Que faire

1. **Laissez openmule ouvrir les ports.** *Ouvrir automatiquement les ports du routeur* est activé par
   défaut, dans **Réglages → Réseau et ports**. La plupart des box et routeurs le
   permettent (UPnP, PCP ou NAT-PMP), mais il faut parfois y activer UPnP.
2. **Ou ouvrez-les vous-même.** Dans la redirection de ports de votre routeur, envoyez **TCP 4662**
   et **UDP 4672** vers l’ordinateur qui exécute openmule. **Réseau** montre les ports utilisés,
   au cas où vous les auriez changés.
3. **Autorisez openmule dans le pare-feu** de l’ordinateur.
4. **Reconnectez-vous** au serveur : il décide de votre ID à la connexion.

Avec Docker, voyez les notes de [sa page](docker.md).

La page **Réseau** vérifie votre connexion et dit quoi faire ; **Tester à nouveau** refait les tests.
Aucun service extérieur n’est nécessaire : le serveur et d’autres utilisateurs de Kad essaient de joindre
vos ports.

## Quand ce n’est pas possible

Certains fournisseurs placent beaucoup de clients derrière une seule adresse (CGNAT), et aucun
réglage du routeur n’y change rien.

openmule essaie de passer tout seul, et avec certains fournisseurs il vous obtient un High ID. Quand vous
avez un Low ID depuis un moment, il demande à un serveur STUN public quel port vous donne le fournisseur,
annonce celui-là aux réseaux et garde la connexion ouverte. Le serveur STUN voit votre adresse IP et rien
d’autre. Pour l’éviter, désactivez *Traverser l'adresse partagée de mon fournisseur* dans
**Réglages → Réseau et ports**.

Si cela ne suffit pas, vous pouvez demander à votre fournisseur une adresse IPv4
publique, ou utiliser un VPN qui redirige des ports. En dehors de cela :

- **IPv6** marche souvent quand IPv4 ne marche pas. Il est activé par défaut ; voyez
  [Réseaux, VPN et vitesse](network.md).
- **Relier les Low ID entre eux** permet à deux utilisateurs en Low ID de se joindre avec l’aide
  d’un serveur ou de Kad. Il faut que Kad soit activé ; cela marche avec la plupart des routeurs
  domestiques et avec les versions récentes d’autres clients.
