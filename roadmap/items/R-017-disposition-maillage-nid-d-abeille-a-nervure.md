---
id: R-017
titre: "Disposition Maillage (nid d'abeille à nervure réglée)"
resume: "Réseau de cellules hexagonales, carrées, triangulaires ou en losange où l'on règle la nervure, pas la taille du trou."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Faire un nid d'abeille, ou tout réseau à nervures régulières, en réglant directement la largeur de nervure au lieu de caler à la main la taille d'un hexagone sur le pas de la grille. C'est le motif d'aération le plus demandé. Inspiré de « Shared Grid » (HoleSnap Flow Scene).

## Inclus

- Nouvelle disposition **Maillage** : la perforation est la cellule du réseau, réduite d'une demi-nervure de chaque côté et arrondie d'un congé. Comme pour Voronoï, la disposition donne la forme des trous.
- Cellules : hexagone (nid d'abeille), carré, triangle (triangles alternés), losange (angle aigu réglable, 30° à 90°).
- Réglages : pas (taille de cellule, mm), nervure (mm, base du canal Taille), congé (mm), angle, décalage X / Y.
- Canal Taille : nervure variable d'une cellule à l'autre. Canal Forme : congé, du congé de base jusqu'au cercle inscrit. Le canal Espacement et le canal Angle sont sans effet, et le panneau le montre.
- Cellules coupées par le contour : elles suivent le mode de bord choisi (par le centre, entières, découper).
- Contours exacts (segments et arcs) dans le SVG, le DXF et le STEP.
- Le solveur de taux d'ouverture peut viser la nervure ou le pas.
- Projet : nouvelle disposition ; les projets existants se lisent tels quels.
- Documentation : ligne LAY dans FEATURES, ADR-0009 complété, textes FR / EN.

## Hors périmètre

- Pas variable (cellules plus grandes par endroits) : c'est le rôle de Voronoï.
- Pavages apériodiques (Penrose et autres).
- Nervure de largeur variable le long d'une même arête.

## Dépendances

Aucune.

## Critères d'acceptation

- Nid d'abeille, pas 10 mm, nervure 1,5 mm, congé 0 : la nervure minimale mesurée vaut 1,5 mm (± 0,001) et le taux d'ouverture vaut ((10 − 1,5) / 10)² à 0,1 % près, hors effets de bord (test sur une zone sans contour).
- Carré, triangle et losange : nervure mesurée = nervure demandée (test).
- Canal Taille de 1 à 3 mm : nervure mesurée entre 1 et 3 mm, sans chevauchement (test).
- Congé supérieur au rayon inscrit de la cellule → avertissement à code stable, pas de forme invalide.
- Exports SVG, DXF et STEP valides ; le STEP se relit dans FreeCAD (test de lecture existant).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Faire un nid d'abeille sur un gabarit de ventilateur de 120 mm et juger le rendu.
- Découper ou imprimer une petite plaque en maillage et vérifier la nervure à l'atelier.
