# ADR-0005 : Trous décrits par une âme et un arrondi

Status: Accepted
Date: 2026-10-23

## Context

Les trous doivent être dessinés vite, mesurés juste (aire, nervure entre voisins) et exportés sans facettisation (cercles et congés exacts en DXF, SVG et plus tard STEP). La recherche proposait des polygones de 64 sommets puis une simplification, et une distance entre polygones coûteuse.

## Decision

Chaque trou est une **âme** (point, segment ou polygone convexe — l'étoile, non convexe, n'a pas d'arrondi) plus un **arrondi** `r` : son contour est la somme de Minkowski de l'âme et d'un disque de rayon `r`.

| Forme | Âme | Arrondi |
| --- | --- | --- |
| Cercle | centre | rayon |
| Fente | segment | demi-largeur |
| Rectangle à coins arrondis | rectangle réduit de `r` | rayon de coin |
| Polygone, étoile | polygone | 0 |

- Contour exact (`contour::Contour`) : cercle, ou sommets avec arcs en *bulge* — repris tel quel par le DXF (code 42) et le SVG (commande `A`).
- Aire exacte par formule.
- Nervure entre deux trous = distance entre âmes − arrondis : exacte, en O(nombre d'arêtes des âmes) (16 paires de segments pour deux rectangles).
- Test « trou entier dans la zone » : sommets de l'âme à `marge + r` du bord, exact pour une zone convexe (rectangle arrondi, disque).

## Alternatives considered

- Polygones facettisés partout : mesures approchées, exports lourds, congés perdus.
- Formes analytiques au cas par cas : une distance par paire de types, difficile à étendre.

## Consequences

Les formes libres (éditeur de formes, import SVG, v0.6) et les contours non convexes (v0.3) demanderont des polygones généraux et des booléens 2D (`i_overlay`) ; l'âme arrondie reste le chemin rapide des formes de base.

## Validation

Tests : aires exactes de toutes les formes, nervure exacte entre fentes, rectangle à coins pleins réduit à une fente ; audit des exports.

## Complément v1.1 (R-020) : âmes en arcs, coins rentrants, pièces multiples

Six formes de plus (anneau à ponts, losange, croix, chevron, ellipse, feuille) gardent des contours exacts en étendant le modèle :

| Forme | Âme | Arrondi |
| --- | --- | --- |
| Losange | losange réduit de `r` | congé `r` |
| Croix, chevron | polygone (non convexe) réduit de `r`, sommets en onglet | congé `r` des coins saillants |
| Fente courbe (arc de l'anneau à ponts, tuiles de Truchet R-023) | arc de cercle (aller-retour) | demi-largeur |
| Feuille | lentille (deux arcs) réduite du rayon des pointes | rayon des pointes |
| Ellipse | ellipse en arcs tangents (biarcs) | 0 |

- **Âme en chemin d'arcs** (`HoleGeometry::curved`, sommets à *bulge*) : chaque côté décalé de `r` vers l'extérieur garde son centre et son angle (rayon `R ± r`), deux côtés se raccordent par un arc de rayon `r` (`Contour::rounded_path`). Un arc parcouru en aller-retour donne une fente courbe à bouts ronds — deux arcs concentriques et deux demi-cercles, sans facette ; `HoleGeometry::arc(centre, rayon, départ, balayage, demi-largeur)` la construit et servira aux tuiles de Truchet. La feuille est une lentille réduite des pointes (demi-longueur et demi-largeur moins `r`, bulge = demi-largeur / demi-longueur) arrondie de `r` : deux arcs de côté et deux pointes au rayon demandé, la longueur et la largeur restent celles saisies ; quand `r` atteint la demi-largeur, la lentille devient un segment et la feuille une fente.
- **Coins rentrants** : la somme de Minkowski d'un polygone non convexe et d'un disque garde ses coins rentrants vifs (les côtés décalés se coupent en onglet). Un polygone réduit de `r` (onglets), puis arrondi de `r`, redonne donc le polygone avec ses seuls coins saillants arrondis : croix et chevron. Le congé est borné au plus grand qui ne réduit aucun côté à rien (`r · tan(virage / 2)` mangé à chaque coin saillant, rendu à chaque coin rentrant), avec l'avertissement `shape.corner_limited`.
- **Ellipse** : le DXF R12 n'a pas d'entité ellipse. L'ellipse est approchée par `8 n` arcs tangents (biarcs à tangentes égales entre `4 n` nœuds réguliers en paramètre, sommets compris : la boîte est exacte) ; `n` est le plus petit qui reste à 0,002 mm de l'ellipse vraie à la taille du trou (l'écart est proportionnel à la taille, mesuré une fois à la taille 1). Les exports gardent ces arcs : écart ≤ 0,01 mm vérifié sur le DXF.
- **Mesures** : la nervure reste la distance entre âmes moins les arrondis, calculée exactement sur les arcs (distances segment–arc et arc–arc : extrémités, et paire de points sur la perpendiculaire par le centre ou sur la droite des centres). Pour les tests de bord et de zone, une âme courbe est aussi échantillonnée à 0,001 mm de flèche (`core`).
- **Pièces multiples** : plutôt qu'un trou à plusieurs contours, l'anneau à ponts donne **une perforation par arc** (`PreparedShape::pieces`), au même centre, de même taille et de même angle. Les mesures, la découpe et les exports traitent chaque arc comme un trou ordinaire ; la nervure entre deux arcs voisins est la largeur du pont. En mode « entiers » ou près d'un élément de plaque, l'anneau est gardé ou retiré entier ; le nombre de perforations compte les arcs. Le canal Forme (rééchantillonnage d'un seul contour) refuse l'anneau comme source ou cible (`shape.morph_multipart`) ; un pont plus étroit que la nervure mini donne `shape.bridge_thin`, des ponts qui mangent l'anneau `shape.bridges_too_wide` (et, sous le canal Taille, l'anneau trop petit est retiré comme trop petit). La largeur des ponts est en mm et ne suit pas la taille.

Tests : contours sains et aires exactes des six formes, écart entre arcs voisins égal au pont (± 0,001 mm), DXF de l'anneau fait d'arcs seulement, feuille en deux arcs de côté et deux pointes au rayon demandé, ellipse à moins de 0,01 mm dans le DXF, hauteur = 2 × largeur au rapport 2, distances exactes segment–arc et arc–arc contre un échantillonnage, morphing de et vers le cercle sans forme croisée ; STEP de l'anneau et de la feuille relus par FreeCAD (solide valide, volume = épaisseur × surface pleine).
