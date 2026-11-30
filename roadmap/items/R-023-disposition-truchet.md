---
id: R-023
titre: "Disposition Truchet"
resume: "Labyrinthe de fentes en quarts de cercle orientés au hasard ou par une image, interrompus par des ponts pour éviter les îlots."
statut: specifiee
jalon: v1.2
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Obtenir des labyrinthes de fentes courbes à partir de tuiles de Truchet : des quarts de cercle orientés au hasard, ou selon une image. Chaque arc s'arrête avant le bord de sa tuile, ce qui laisse un pont et évite toute boucle fermée, donc tout îlot. Motif classique, absent de HoleSnap.

## Inclus

- Nouvelle disposition **Truchet** sur un réseau de tuiles carrées. Chaque tuile porte deux arcs (quarts de cercle centrés sur deux coins opposés) dans l'une de ses deux orientations, et chaque arc est une fente à bouts ronds.
- Variante de tuile : **arcs** (classique) ou **diagonales** (une fente en diagonale).
- Réglages : côté de tuile (mm), largeur de fente (mm, base du canal Taille), pont (mm, écart laissé au bord de la tuile), angle et décalage du réseau.
- Orientation de chaque tuile : tirée au hasard (graine, proportion de l'orientation B), ou imposée par le **canal Forme** quand il est piloté (au-dessus de 0,5 : orientation B). Une image peut ainsi dessiner dans le labyrinthe.
- Contours exacts (arcs) dans le SVG, le DXF et le STEP, avec l'âme en arc introduite par R-020.
- Pont plus étroit que la nervure minimale → avertissement à code stable.
- Projet : nouvelle disposition ; les projets existants se lisent tels quels.
- Documentation : ligne LAY dans FEATURES, textes FR / EN.

## Hors périmètre

- Tuiles hexagonales ou triangulaires, tuiles de Smith à plus de deux états.
- Arcs reliés d'une tuile à l'autre (boucles fermées, donc îlots).

## Dépendances

- R-020 (âme en arc de cercle pour les fentes courbes exactes).

## Critères d'acceptation

- Aucun îlot, quelles que soient la graine et la proportion (test sur 20 graines).
- Écart entre deux fentes de tuiles voisines ≥ pont demandé (test).
- Proportion 0 → toutes les tuiles dans l'orientation A ; proportion 1 → toutes dans l'orientation B (test).
- Canal Forme piloté par une image en deux tons : l'orientation suit l'image, tuile par tuile (test).
- DXF composé d'arcs seulement (test sur les entités).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer un Truchet aléatoire et un Truchet piloté par une image, et juger le rendu.
