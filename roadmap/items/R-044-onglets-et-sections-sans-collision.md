---
id: R-044
titre: "Onglets et sections sans collision"
resume: "Onglets du canevas renommés (Fixations, Morphing), stables d'une disposition à l'autre, et liés aux sections du panneau (Gravure)."
statut: en-cours
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Supprimer la confusion entre les sections du panneau Motif (① à ⑥) et les onglets du canevas (touches 1 à 7), qui portent les mêmes noms pour des choses différentes (« Plaque », « Forme », « Gravure »), et relier les deux pour que la gravure ne soit plus éclatée en trois endroits.

## Inclus

- Onglets du canevas renommés pour ne plus collisionner : « Plaque » → « Fixations » (trous de fixation et zones réservées), « Forme » → « Morphing » ; « Gravure » garde son nom mais pilote la section ⑥ (voir ci-dessous). Raccourcis 1 à 7 inchangés.
- Liaison onglet ↔ section : choisir l'onglet Gravure (ou Fixations) ouvre la section correspondante du panneau et la fait défiler à l'écran ; ouvrir la section Gravure propose l'onglet Gravure du canevas (bouton « Voir sur le canevas »).
- Ordre et présence des onglets stables : les onglets sans objet pour la disposition restent visibles mais atténués, avec une infobulle qui dit pourquoi, au lieu d'apparaître / disparaître.
- Compteur d'onglet en pastille discrète distincte d'un numéro de raccourci (ou retiré au profit de l'infobulle « 2 contrôleurs ») ; raccourci affiché dans l'infobulle.
- Aide et textes mis à jour (clés FR/EN, aide, README).

## Hors périmètre

- Fusion du panneau Motif et de l'inspecteur.

## Dépendances

- R-043 (divulgation) développé avant, pour ne pas reprendre deux fois les sections.

## Critères d'acceptation

- Aucun onglet du canevas ne porte le nom d'une section du panneau, sauf Gravure, qui ouvre et fait défiler la section ⑥ (test DOM : section ouverte et visible dans le panneau après le choix de l'onglet).
- Les onglets gardent la même position quelle que soit la disposition (captures Grille / Turing / Chemin).
- Les raccourcis 1 à 7 ouvrent les mêmes onglets qu'avant.
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Ajouter un trou de fixation et un calque de gravure en partant de zéro, et dire si le chemin est évident.

## Notes de développement

- L'onglet Fixations n'ouvre pas la section ① Plaque (les fixations se règlent dans l'inspecteur) : le lien va dans l'autre sens, par une ligne « Fixations » dans la section Plaque qui mène à l'onglet.
- Les 7 onglets toujours visibles prennent la place des outils Image, Bruit et Règle, qui passent dans le menu « … » de la barre à 1440 px.
- Noms anglais : « Mounting » et « Morphing ».
