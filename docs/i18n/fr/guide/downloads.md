# Téléchargements

## Ajouter

Collez des liens `ed2k://` n’importe où dans la fenêtre, téléchargez depuis une
[recherche](searching.md), ou ouvrez une collection eMule avec **Bibliothèque → Importer une collection**. Si vous aviez déjà terminé ou annulé ce fichier, openmule demande d’abord.

## Pourquoi ça ne télécharge pas ?

Sélectionnez un téléchargement pour voir ses parties et ses sources. Les états habituels :

| État | Signification |
|---|---|
| Recherche de sources | personne ayant le fichier n’a encore été trouvé |
| En file d’attente | vous faites la queue auprès d’une source ; c’est normal |
| Vous envoie | la source vous envoie des données |
| Rien de nouveau | la source n’a aucune partie qui vous manque |
| Injoignable | la source ne répond pas ; openmule réessaie plus tard |

Ce qui aide : un [High ID](high-id.md), partager davantage, et des fichiers avec plus de sources.

## Ordre et priorité

- **Priorité** : les téléchargements en *Haute* passent avant les autres. *Auto* favorise
  les fichiers que peu de gens ont.
- **Dans l’ordre, pour l’aperçu** : prend d’abord le début et la fin, puis le reste dans l’ordre, pour
  pouvoir [le lire](playing.md) avant la fin.
- **Quelles parties télécharger d’abord**, dans Réglages → Partage et dossiers, vaut pour tous
  les téléchargements. Par défaut, openmule termine les parties commencées, puis prend les plus
  rares.

## Catégories

Créez-les dans **Réglages → Partage et dossiers → Catégories**. Chacune peut envoyer ses
fichiers terminés dans son propre dossier, partagé lui aussi. Elles apparaissent dans le menu de
gauche ; mettez un téléchargement dans l’une d’elles depuis ses détails.

## Plusieurs à la fois

Cochez les cases à gauche, ou utilisez Ctrl+clic (Cmd+clic sur un Mac) pour un de plus et Maj+clic
pour une plage. Les boutons du haut, ou un clic droit, agissent alors sur tous.

| Touche | Effet |
|---|---|
| Ctrl+K, ⌘K | aller au champ du haut |
| ↑ ↓ | déplacer la sélection ; avec Maj, l’étendre |
| Ctrl+A, ⌘A | tout sélectionner |
| P | mettre en pause ou reprendre |
| Suppr | annuler |
| Échap | effacer la sélection |

## Erreurs dans les données

Chaque partie est vérifiée à son arrivée. Si l’une est abîmée, openmule trouve le mauvais bloc et ne
reprend que celui-là. Les clients qui continuent d’envoyer de mauvaises données sont bannis.
