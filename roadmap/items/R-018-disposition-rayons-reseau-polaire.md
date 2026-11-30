---
id: R-018
titre: "Disposition Rayons (réseau polaire)"
resume: "Anneaux dont les perforations sont alignées sur des rayons, nombre fixe ou doublé, avec torsion : grilles de haut-parleur et rosaces."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Faire des grilles de haut-parleur et des rosaces où les perforations sont alignées sur des rayons. La disposition Anneaux répartit les trous régulièrement sur chaque anneau, sans alignement d'un anneau à l'autre. Inspiré de « Polar Array » (HoleSnap Mesh).

## Inclus

- Nouvelle disposition **Rayons** : anneaux concentriques dont les perforations tombent sur des rayons communs.
- Réglages : nombre de rayons N (2 à 360), pas entre anneaux (mm, base du canal Espacement), rayon de départ (0 place une perforation au centre), décalage X / Y du centre, orientation des formes (aucune, radiale, tangentielle).
- Mode **Fixe** : N perforations par anneau.
- Mode **Doublement** : N au premier anneau, puis le nombre double dès que l'écart le long de l'anneau dépasse le double de l'écart au premier anneau. Les nouvelles perforations tombent au milieu des rayons existants.
- **Torsion** (degrés par anneau) : décale chaque anneau pour obtenir des rayons courbes.
- Canaux Taille, Angle et Forme comme pour les autres dispositions.
- Projet : nouvelle disposition ; les projets existants se lisent tels quels.
- Documentation : ligne LAY dans FEATURES, textes FR / EN.

## Hors périmètre

- Nombre de rayons variable autrement que par doublement (triplement, progression libre).
- Gabarit de grille d'enceinte prêt à l'emploi : il entrera dans la galerie (R-028).

## Dépendances

Aucune.

## Critères d'acceptation

- Fixe, N = 12, torsion 0 : l'angle polaire de chaque perforation est un multiple de 30° (test, au millième de degré).
- Doublement : sur chaque anneau, l'écart le long de l'anneau reste entre l'écart du premier anneau et son double, et toute perforation d'un anneau a une perforation au même angle sur chaque anneau extérieur (test).
- Torsion 5° : l'anneau k est décalé de 5k degrés (test).
- Rayon de départ 0 : une seule perforation au centre (test).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Dessiner une grille de haut-parleur de 100 mm en mode Doublement et juger le rendu.
