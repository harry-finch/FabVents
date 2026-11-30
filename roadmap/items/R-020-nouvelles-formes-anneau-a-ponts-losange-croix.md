---
id: R-020
titre: "Nouvelles formes : anneau à ponts, losange, croix, chevron, ellipse, feuille"
resume: "Six formes simples de plus, à contours exacts ; l'anneau est interrompu par des ponts pour que son centre tienne."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---

## But

Élargir le choix de formes simples sans passer par l'atelier : anneau, losange, croix, chevron, ellipse et feuille reviennent souvent dans les panneaux décoratifs et les claustras. Un anneau plein ferait tomber son centre ; on l'interrompt donc par des ponts. Inspiré des formes de HoleSnap Mesh (« rings, diamonds ») et de MuralDXF (ellipse, feuille).

## Inclus

- **Anneau à ponts** : diamètre extérieur (taille), largeur de l'anneau (rapport au diamètre), nombre de ponts (2 à 12), largeur des ponts (mm). Chaque arc a des bouts ronds.
- **Losange** : rapport hauteur / largeur, congé.
- **Croix** : épaisseur des bras (rapport à la taille), congé des coins extérieurs.
- **Chevron** : ouverture (degrés), épaisseur (rapport à la taille), congé des coins extérieurs.
- **Ellipse** : rapport hauteur / largeur.
- **Feuille** (amande, deux arcs de cercle qui se rejoignent en pointe) : rapport largeur / longueur, arrondi des pointes (mm).
- Toutes suivent les canaux Taille et Angle. Losange, croix, chevron, ellipse et feuille peuvent être source ou cible du canal Forme. L'anneau à ponts ne le peut pas (plusieurs pièces) : refus à code stable.
- Contours exacts dans le SVG, le DXF et le STEP. Pour l'anneau et la feuille, faits d'arcs de cercle, cela étend le modèle « âme + arrondi » (ADR-0005) à une âme en arc de cercle ; la même âme servira aux tuiles de Truchet (R-023).
- Pont plus étroit que la nervure minimale de la fabrication → avertissement à code stable.
- Projet : nouveaux types de forme ; les projets existants se lisent tels quels.
- Documentation : ligne SHP dans FEATURES, ADR-0005 complété, textes FR / EN, pictogrammes des formes dans le sélecteur.

## Hors périmètre

- Congés des coins rentrants (croix, chevron) : l'atelier de formes les fait déjà.
- Anneau sans pont : il ferait tomber son centre.

## Dépendances

Aucune.

## Critères d'acceptation

- Anneau à ponts, 4 ponts de 1,5 mm : quatre arcs, et l'écart mesuré entre deux arcs voisins vaut 1,5 mm (± 0,001) (test).
- Le DXF de l'anneau ne contient que des arcs et aucune polyligne facettisée (test sur les entités) ; le STEP se relit dans FreeCAD.
- Losange et ellipse de rapport 2 : hauteur = 2 × largeur (test).
- Feuille : contour fait de deux arcs exacts dans le DXF, pointes arrondies au rayon demandé (test). Ellipse : écart à l'ellipse vraie ≤ 0,01 mm dans les exports (test).
- Morphing cercle → croix sur une grille : aucune erreur, formes intermédiaires valides (test).
- Canal Forme avec un anneau à ponts → refus à code stable, affiché dans l'interface.
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Essayer les six formes sur une grille et juger leur dessin.
- Découper une plaque d'anneaux à ponts et vérifier que les ponts tiennent.
