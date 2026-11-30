# ADR-0009 : Voronoï et lignes fluides

Status: Accepted
Date: 2026-11-06

## Context

La v0.5 ajoute deux dispositions où la disposition donne elle-même la forme des perforations : les cellules d'un diagramme de Voronoï (motif organique, alvéoles) et les rubans des lignes fluides. Les autres dispositions posent une forme choisie dans la section Forme. Le reste du moteur (mesures exactes des nervures, découpe au bord, contours exacts, STEP) repose sur des trous décrits par une âme et un arrondi.

## Decision

- **Voronoï maison**, sans crate : cellule = boîte coupée par les demi-plans médiateurs des voisins, cherchés par anneaux de grille jusqu'à ce qu'aucun voisin plus lointain ne puisse encore couper. Germes Poisson-disc (canal Espacement), **relaxation de Lloyd pondérée** par `1 / espacement²` pour garder la densité voulue.
- **Perforation d'une cellule = âme + arrondi** : cellule réduite de la demi-nervure et du congé (convexe, réduction exacte par demi-plans), arrondie du congé. La nervure entre deux cellules vaut donc exactement la nervure demandée ; mesures, STEP (cylindres aux sommets) et arcs exacts suivent sans code spécifique.
- **Canaux** : Taille → nervure (Voronoï) ou largeur des rubans ; Espacement → taille des cellules ou écart des lignes ; Angle → direction des lignes (les contrôleurs les courbent). La courbure n'est pas un canal à part : elle vient du champ d'angle.
- **Lignes fluides** : lignes de courant (Runge-Kutta 2) semées le long de la transverse au centre de la plaque, au pas du canal Espacement ; une ligne s'arrête au bord (marge et demi-largeur), devant un trou de fixation ou une zone réservée, ou trop près d'une autre ligne (écart minimal : la moitié de l'écart, et au moins 1,25 largeur). Ruban : décalage de part et d'autre selon la largeur locale, bouts ronds ou plats, boucles fondues par `i_overlay`, sommets alignés retirés à 0,005 mm. Le ruban est un polygone (âme sans arrondi).
- **Distance entre longues âmes** (rubans) par grille de segments limitée au rayon de recherche des nervures (1,1 s → 50 ms sur 47 rubans).

## Alternatives considered

- `voronoice` / `spade` : triangulation de Delaunay complète pour quelques centaines de cellules, dépendance de plus, et les cellules devraient de toute façon être coupées par la boîte puis réduites.
- Lloyd sans pondération : cellules régulières mais densité aplatie ; la pondération garde l'effet des contrôleurs d'espacement (atténué par la relaxation, signalé dans l'infobulle).
- Lignes fluides à espacement uniforme (Jobard-Lefer complet, germes ajoutés le long des lignes) : couverture plus régulière dans les champs très courbés ; reporté, le semis transverse suffit aux motifs courants.

## Consequences

Les cellules en bord de plaque non rectangulaire sont coupées par le mode Découper ou retirées en mode Trous entiers (bord en escalier). Les bouts ronds des rubans sont facettisés (faces planes en STEP). Une zone que la transverse ne traverse pas (contour libre en L) peut rester sans lignes.

## Validation

Tests moteur : nervure minimale égale à la nervure demandée (1e-6 mm), densité plus forte près d'un contrôleur d'espacement, rubans sans chevauchement (droits et courbés), aire exacte d'un ruban, cellules qui pavent la boîte. Cinq panneaux STEP valides dans FreeCAD, au volume calculé.

## Complément v1.1 : maillage (R-017)

Date: 2026-11-30

**Contexte.** Le nid d'abeille est le motif d'aération le plus demandé. Avec la grille et une forme hexagonale, il faut caler la taille de l'hexagone sur le pas pour obtenir la nervure voulue ; la nervure n'est pas un réglage. Voronoï règle bien la nervure, mais ses cellules sont irrégulières.

**Décision.**

- Nouvelle disposition **Maillage** (`mode: "mesh"`), qui donne la forme des trous comme Voronoï : germe = centre du cercle inscrit de la cellule, contour imposé = la cellule (chemin « contour imposé » de `layout` et `Layout::shapes_holes`). Cellules : hexagone (côtés plats à gauche et à droite, rangées comme la grille hexagonale), carré, triangles alternés (pointe en haut, pointe en bas), losange (grande diagonale horizontale, angle aigu de 30 à 90°). Le réseau est centré sur la plaque, puis décalé et tourné.
- **Pas = diamètre du cercle inscrit de la cellule, nervure comprise** (entraxe pour l'hexagone et le carré). Toutes les cellules sont tangentielles (tous les côtés à la même distance du centre) : la réduction d'une demi-nervure de chaque côté est une **homothétie** de centre le centre inscrit, exacte et sans découpe. À congé nul, le taux d'ouverture vaut `((pas − nervure) / pas)²` quelle que soit la cellule, ce qui donne au solveur une relation simple.
- **Perforation = âme + arrondi** (ADR-0005) : cellule réduite de `nervure / 2 + congé`, arrondie du congé. Nervure exacte entre deux cellules voisines (mesurée par les âmes), arcs exacts en SVG (`A`), DXF (*bulge*) et STEP (un cylindre par congé), sans code d'export spécifique.
- **Canaux.** Taille → nervure, lue au centre de chaque cellule : entre deux cellules, la matière vaut la moyenne de leurs demi-nervures, donc reste entre les extrêmes du canal, sans chevauchement. Forme → congé, du congé de base (0) au cercle inscrit de la cellule réduite (1), sans forme cible. Espacement et Angle sans effet (le pas variable est le rôle de Voronoï) : l'interface retire leurs onglets et le dit dans la section Forme.
- **Congé trop grand** (supérieur au rayon inscrit de la cellule réduite) : la perforation devient le cercle inscrit, jamais une forme invalide, et l'avertissement `layout.fillet_limited` compte les cellules concernées.
- **Bords** : une cellule suit le mode de bord comme une forme posée — par son centre, entière, ou découpée au contour.
- **Solveur** : nervure (elle ferme quand elle grandit, comme Voronoï) ou pas (il ouvre quand il grandit, la nervure restant la même). Pour le pas, le plus ouvert n'est pas la borne haute (les grandes cellules se perdent au bord) : il est cherché par 25 échantillons géométriques, puis la dichotomie habituelle vise le taux.

**Alternatives écartées.** Réduction par demi-plans (`voronoi::inset`) : exacte aussi, mais l'homothétie est plus simple et donne directement le cercle inscrit à la limite. Pas = côté de la cellule : plus parlant pour le triangle, mais la formule du taux changerait d'une cellule à l'autre.

**Validation.** Tests moteur : nid d'abeille au pas de 10 et nervure 1,5 (nervure mesurée 1,5 mm, taux par cellule `(8,5 / 10)²` à 0,1 % près), nervure exacte pour le carré, le triangle et le losange (30°, 60°, 90°, avec et sans congé, réseau tourné), canal Taille de 1 à 3 mm, congé limité, canal Forme jusqu'au cercle, canaux Espacement et Angle sans effet, trois modes de bord, solveur sur la nervure et le pas, exports SVG / DXF / STEP. Trois panneaux STEP en maillage (hexagone à congés, losange découpé au bord d’un disque, triangle avec dépouille) valides dans FreeCAD (un solide, aucune face invalide, un cylindre ou un cône par congé).
