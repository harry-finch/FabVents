# ADR-0017 : Tuiles de Truchet

Status: Accepted
Date: 2026-12-01

## Context

R-023 ajoute un labyrinthe de fentes courbes fait de tuiles de Truchet : des quarts de cercle orientés au hasard ou par une image. Les arcs de tuiles voisines se rejoignent au milieu des bords ; reliés, ils fermeraient des boucles, donc des îlots de matière qui tombent à la découpe. Exigences : aucun îlot quelle que soit la graine ; écart entre fentes de tuiles voisines au moins égal au pont demandé ; orientation par la graine et une proportion, ou par le canal Forme (une image en deux tons dessine dans le labyrinthe) ; contours exacts (arcs) dans le SVG, le DXF et le STEP ; moteur pur et déterministe.

## Decision

- **Réseau** : tuiles carrées de côté `side`, une tuile centrée sur le centre de la plaque plus le décalage, tourné de `angle` ; on garde les tuiles qui peuvent toucher l'emprise de la plaque (comme le maillage). Un germe par tuile, avec ses **indices entiers** (`Seeds::tiles`).
- **Fentes** : variante `arcs` (deux quarts de cercle de rayon `side / 2` centrés sur deux coins opposés, chacun une âme en arc de l'ADR-0005, `HoleGeometry::arc`, demi-largeur = largeur / 2) ou `diagonals` (une fente droite, âme segment). Orientation A : coins bas gauche et haut droit, diagonale de haut gauche à bas droit ; B : la tuile tournée d'un quart de tour.
- **Pont** : chaque arc commence et finit à l'angle `θ0 = asin((pont + largeur) / côté)` du bord de sa tuile, mesuré depuis le coin : le point d'axe est à `(pont + largeur) / 2` du bord, le bout rond s'arrête à `pont / 2`. La diagonale s'arrête à `(pont + largeur) / 2` de ses deux bords. Toute fente reste donc dans sa tuile réduite de `pont / 2` : deux fentes de tuiles voisines sont à au moins `pont` (exactement `pont` entre deux bouts face à face), aucune boucle ne passe d'une tuile à l'autre. Dans une tuile, les deux arcs sont à `côté · (√2 − 1) − largeur` l'un de l'autre ; s'ils se touchent, leur union reste simplement connexe (la lentille commune est convexe). D'où **aucun îlot**, sans booléen ni contrôle a posteriori.
- **Orientation** : canal Forme piloté par au moins un contrôleur → orientation B quand sa valeur au centre de la tuile dépasse 0,5 ; sinon tirage SplitMix64 de la graine et des indices de la tuile (pas de sa position calculée, qui passe par des sinus : même tirage en natif et en WebAssembly), B avec la probabilité `proportion` (jamais à 0, toujours à 1).
- **Canaux** : Taille = largeur locale des fentes (au centre de la tuile) ; Forme = orientation ; Espacement et Angle sans effet. Une fente plus étroite que la taille mini est retirée (comptée) ; une tuile dont la largeur locale ne laisse plus d'arc perd ses fentes, comptées dans `Stats::too_wide` (avertissement `layout.slots_too_wide`, valeur : la largeur maximale).
- **Bords** : chaque fente est jugée seule : son milieu en mode « centre », la fente entière en mode « entiers », coupée au contour en mode « découpe ». Les perforations d'une tuile gardent le centre de la tuile comme centre (rayon englobant recalculé depuis ce centre).
- **Contrôles** : côté, largeur, pont > 0, proportion dans [0, 1] ; côté ≤ (largeur + pont)·√2 (arcs) ou largeur + pont (diagonales) → erreur `layout.tile_too_small` (valeur : le côté minimal) ; pont plus étroit que la nervure minimale → avertissement `layout.bridge_thin`. Le solveur règle la largeur (taille) ou le côté (espacement) ; le nombre de tuiles varie par paliers avec le côté, le taux visé est alors approché au mieux.

## Alternatives considered

- Arcs complets reliés puis coupés par des ponts après coup (booléens) : contours polygonaux, ponts mal maîtrisés, îlots à rechercher.
- Forme posée par une disposition Grille (formes « quart de cercle ») : pas d'orientation par tuile, pas de garantie d'écart au bord de la tuile.
- Tirage attaché à la position (`hash_unit`) : la position arrondie au micromètre pourrait différer entre natif et WebAssembly après rotation.

## Consequences

Le labyrinthe garde des contours exacts (deux arcs concentriques et deux demi-cercles par fente, ou deux segments et deux demi-cercles) : le DXF n'a que des arcs pour la variante arcs, le STEP des cylindres et des plans. Les tuiles hexagonales ou triangulaires et les tuiles à plus de deux états restent hors périmètre.

## Validation

Tests (`truchet`) : aucun îlot ni chevauchement sur 20 graines × 2 variantes × modes centre et découpe ; écart minimal entre tuiles égal au pont (± 0,001 mm) pour trois ponts, réseau droit et tourné ; proportion 0 → toutes A, 1 → toutes B ; image 8 × 8 en deux tons, une tuile par pixel : l'orientation suit l'image tuile par tuile ; DXF : une polyligne de quatre sommets à bulge par fente, aucun cercle ; SVG : quatre arcs, aucun segment ; contrôles et lecture du projet ; solveur. STEP relu par FreeCAD : un solide valide, faces cylindriques et planes, volume = épaisseur × surface pleine.
