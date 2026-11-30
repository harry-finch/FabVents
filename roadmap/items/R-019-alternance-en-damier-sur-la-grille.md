---
id: R-019
titre: "Alternance en damier sur la grille"
resume: "Rotation et décalage alternés une case sur deux, par rangée ou par colonne : vannerie de fentes, triangles alternés."
statut: a-tester
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Obtenir des mosaïques qu'une rotation progressive (surface vrillée) ne donne pas : triangles pointe en haut et pointe en bas, fentes croisées façon vannerie, damiers de formes. Une seule option sur la grille suffit. Inspiré de la grille « Tri » de HoleSnap Pattern.

## Inclus

- Option **Alternance** de la disposition Grille, pour les motifs carré, hexagonal et quinconce : aucune, damier (une case sur deux), par rangée, par colonne.
- Les cases concernées reçoivent une **rotation alternée** (degrés ; 90° par défaut pour la vannerie, 180° pour les triangles) et un **décalage alterné** X / Y (mm). Le décalage permet un pavage exact des triangles, dont le centre n'est pas à mi-hauteur.
- La rotation alternée s'ajoute à la rotation de base, aux torsions par rangée et par colonne et au canal Angle.
- Le damier se calcule sur les indices de la grille (rangée + colonne), dans le repère de la grille tournée.
- Projet : champs optionnels de la grille ; les projets existants se lisent tels quels.
- Documentation : ligne LAY dans FEATURES, textes FR / EN.

## Hors périmètre

- Alternance de forme (deux formes différentes) : le canal Forme, piloté par une répétition en créneau (R-016), en tient lieu.
- Alternance sur les autres dispositions.

## Dépendances

Aucune.

## Critères d'acceptation

- Grille carrée, damier, fente, rotation alternée 90° : chaque fente a ses quatre voisines directes tournées de 90° (test).
- Triangles (polygone à 3 côtés) en quinconce, rotation alternée 180° avec le décalage calculé : les triangles pavent sans se chevaucher, avec une nervure mesurée égale partout (test sur la nervure minimale et maximale entre voisins).
- Alternance « aucune » : géométrie identique au micron à celle d'aujourd'hui (non-régression).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer une vannerie de fentes et une mosaïque de triangles alternés, et juger le rendu.

## Notes de développement

- Écart à la spécification : des triangles alternés ne pavent exactement qu'en **grille carrée en damier** (pas X = √3/2 · (taille/2 + nervure), pas Y = pas X · √3, rotation 180°, décalage Y = pas Y / 3), pas en quinconce. Le bouton « Paver des triangles » et le test utilisent donc la grille carrée (raisonnement dans ADR-0012).
