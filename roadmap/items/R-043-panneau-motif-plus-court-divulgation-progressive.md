---
id: R-043
titre: "Panneau Motif plus court (divulgation progressive)"
resume: "Variations, forme cible, mode de pas et export STEP repliés avec un résumé quand ils sont actifs : le panneau tient en moins de 1 100 px."
statut: en-cours
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Raccourcir le panneau Motif, qui fait aujourd'hui 1 557 px de contenu pour 834 px visibles sur une simple grille : les sections Bords, Fabrication et Gravure ne se voient jamais sans défiler, et des réglages rarement utilisés restent affichés en permanence.

## Inclus

- Grille : Alternance et Ondulation regroupées sous « ▸ Variations », replié par défaut, avec un résumé de l'état quand une variation est active (« Variations : damier, ondulation »).
- Forme : la grille « Forme cible » n'apparaît que si le canal Forme est piloté par un contrôleur, ou si une forme cible est déjà choisie ; sinon une ligne « Morphing : posez un contrôleur dans l'onglet Forme » avec un bouton qui ouvre l'onglet.
- Mode de pas (Libre / Proportionnel / Écart) sous la même règle de résumé : visible replié si Libre, ouvert sinon.
- Fabrication : contraintes (taille mini, nervure mini) visibles ; « Export STEP » (dépouille, dalles) sous « ▸ Export STEP » replié.
- Règle générale documentée dans la skill fab-design-system (mise-en-page.md) : un réglage avancé replié montre un résumé de sa valeur quand elle n'est pas neutre.
- Le contenu par défaut du panneau Motif, sur la grille d'exemple, tient en moins de 1 100 px.

## Hors périmètre

- Supprimer des réglages ou en changer le sens.
- Un panneau à onglets à la place des sections.

## Dépendances

- R-044 (navigation) touche aussi aux sections : développer R-043 d'abord.

## Critères d'acceptation

- Hauteur du contenu du panneau Motif sur le projet d'exemple ≤ 1 100 px (mesure dans la page).
- Un réglage replié non neutre affiche son résumé (test DOM sur Variations et Export STEP).
- Ouvrir / fermer un repli est mémorisé par poste, comme les sections.
- Aucun réglage n'a disparu : chaque champ existant reste atteignable (liste vérifiée par script).
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Refaire quelques motifs habituels et dire si un réglage manque à portée de main.

## Notes de développement

- Pour passer sous 1 100 px (1 076 px mesurés, contre 1 599 avant), quatre ajouts à la spécification : « ▸ Zone perforée » replié avec résumé, section Gravure repliée tant qu'elle n'a pas de calque, case « Perforer » dans l'en-tête de la section Disposition (R-038 la plaçait en tête de section), « Importer un contour… » affiché seulement avec le contour Libre.
- L'onglet Forme du canevas est désormais proposé pour toutes les dispositions qui posent des formes, pour que le bouton « Onglet Forme » puisse l'ouvrir.
