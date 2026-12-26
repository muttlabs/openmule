# Protection

## Leechers

Les leechers prennent sans rien donner, ou trichent pour passer avant les autres. Avec
*Me protéger des leechers* activé (par défaut), openmule :

- bannit pendant deux heures ceux qui changent sans cesse d’identité
- renvoie en fin de file ceux qui redemandent sans arrêt, et les bannit s’ils continuent

Vous pouvez ajouter vos règles dans **Réglages → Protection**. Chacune cherche un texte dans
le nom ou le logiciel du client, puis le bannit, ne lui envoie jamais rien, ou le sert en dernier.
Les ordinateurs de votre réseau local ne sont jamais punis.

## Messages indésirables

*Filtrer les messages indésirables* écarte les messages d’inconnus qui contiennent des liens web
et ceux qui arrivent en masse. *Messages des amis uniquement* écarte tous les autres.

## Bloquer des adresses

Au démarrage, openmule lit un filtre d’IP dans le fichier `ipfilter.dat` du
[dossier de données](updates.md), au même format qu’eMule. Les lignes IPv6 marchent aussi :

```
001.002.003.000 - 001.002.003.255 , 000 , description
2001:db8::/32 , 000 , description
```

## Fichiers dangereux

- Les [faux probables](searching.md) sont masqués dans les résultats de recherche.
- openmule demande avant d’ouvrir un programme que vous avez téléchargé.
- *Demander avant de retélécharger un fichier* vous avertit pour les fichiers déjà terminés ou annulés.

## Ce que les autres voient

Ces réseaux sont publics. Les autres voient votre adresse IP, votre nom sur le réseau et les fichiers
que vous partagez. L’obfuscation ne cache le trafic qu’aux filtres simples. Si vous utilisez un VPN,
voyez [comment y attacher openmule](network.md).
