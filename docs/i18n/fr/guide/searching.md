# Rechercher

Tapez quelques mots dans le champ en haut de n’importe quelle page, ou dans **Rechercher**, et
appuyez sur Entrée. openmule interroge les serveurs eD2K et Kad en même temps, et les résultats
apparaissent au fil des réponses.

- Plus de sources signifie un téléchargement plus rapide.
- *Plus de résultats* cherche plus loin.
- Peu ou pas de résultats ? Utilisez moins de mots, ou d’autres : la recherche porte sur les noms de
  fichiers.

## Filtres

Vous pouvez choisir le type de fichier, la taille minimale et maximale, l’extension, le nombre
minimal de sources et le réseau. *Seulement avec des sources complètes* et *Masquer les fichiers que j’ai*
réduisent la liste déjà obtenue.

## Onglets

Chaque recherche s’ouvre dans son onglet. Refaire la même actualise le sien. Fermez-en un avec le
**×**, un clic du milieu ou la touche Suppr. Au-delà de douze, les plus anciens se ferment tout
seuls. Toutes les fenêtres connectées au même openmule montrent les mêmes onglets.

## Faux probables

openmule signale les résultats suspects et masque ceux qui ressemblent à des faux :

- des programmes déguisés en vidéo, en chanson ou en document
- des fichiers bien trop petits pour ce qu’ils prétendent être
- le même fichier partagé sous des noms sans rapport
- des fichiers que d’autres utilisateurs ont notés comme faux

Décochez *Masquer les faux probables* pour les voir. Rien ne repère tous les faux : lisez les commentaires
dans les détails du téléchargement et méfiez-vous des programmes.

## Recherches enregistrées

*Enregistrer la recherche* garde une recherche et la répète toutes les 6 heures. openmule vous prévient quand
apparaissent des fichiers qu’il ne vous avait pas encore montrés, aussi sur votre
[téléphone](notifications.md) si vous le voulez.

Dans `openmule.toml`, vous pouvez choisir la fréquence, de 1 à 168 heures :

```toml
[[saved_searches]]
text = "debian netinst"
type = "Iso"          # facultatif : Audio, Video, Image, Doc, Pro, Arc, Iso
min_size = 100000000  # facultatif, en octets
every_hours = 12
```
