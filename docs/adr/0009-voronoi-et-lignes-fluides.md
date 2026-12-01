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

## Complément v1.3 : lignes fluides vivantes et Voronoï étiré (R-025, R-026)

Date: 2026-12-01

**Contexte.** Les lignes fluides n'avaient qu'une direction (angle de base + canal Angle) et un semis sur la seule transverse du centre : une zone qu'elle ne traverse pas (bras d'une plaque en U, contour en L) restait vide, et obtenir des vagues ou un tourbillon demandait de poser des contrôleurs. Les cellules de Voronoï étaient toujours rondes ; les rendus bois, écorce ou pierre fendue veulent des cellules allongées. Les projets existants doivent garder leur géométrie au micron.

**Décision — lignes fluides.**

- **Champ de directions** (`flow::Directions`, en degrés) : angle de base + canal Angle, ou, **autour d'un centre** (`swirl`), `atan2(p − centre) + 90° + inclinaison` (sens trigonométrique ; inclinaison −90 à 90° : 0 donne des cercles, une valeur positive une spirale qui rentre, ±90° des rayons ; les lignes ne sont pas orientées, le sens de rotation n'est donc pas un réglage). Le canal Angle y ajoute son écart à l'angle de base (`valeur − angle`), continu partout. **Turbulence** : `amplitude · (2·bruit − 1)`, bruit du contrôleur Bruit (R-015, deux octaves, échelle, graine). **Ondulation** : `amplitude · sin(2π · t / λ)`, `t` étant la position le long de la direction de base depuis le centre de la plaque ; autour d'un centre, `n` ondes par tour, `n` entier (champ continu) tel que la longueur d'onde vaille λ au quart de la diagonale de la plaque. Amplitudes de 0 à 90°. Aucune fonction transcendante : sinus et cosinus polynomiaux de `turing::cos_sin_deg`, arc tangente polynomiale (`flow::atan2_deg`, réduction au huitième de tour et demi-angle par racine carrée), distances par racine carrée ; le tracé est identique en natif et en WebAssembly (empreintes figées, vérifiées sous Node).
- **Semis complet** (`fill`) à la manière de Jobard et Lefer : après la transverse, des germes candidats à un écart (canal Espacement) de part et d'autre de chaque ligne, dans l'ordre des lignes ; quand il n'y en a plus, le premier point resté vide d'une grille au demi-écart (bras isolés d'un U, îlots de zone) relance la propagation. Un germe est gardé s'il est à au moins 0,99 écart de toute ligne et que sa ligne est assez longue pour un ruban.
- **Règles de la v1.3** dès que `fill`, `turbulence`, `wave` ou `swirl` est présent (`Flow::legacy` faux) : deux axes restent à au moins `max(écart / 2, (l₁ + l₂) / 2 + nervure minimale + jeu)` (jeu de discrétisation `0,02 + pas² / 4`), donc deux rubans à au moins la nervure minimale de la fabrication (le pipeline la passe au tracé, `layout::flow_seeds`) ; une ligne s'arrête avant de revenir sur elle-même (point plus proche que cet écart d'un de ses points dont l'arc qui les sépare dépasse π/2 fois la corde, c'est-à-dire un demi-tour), ce qui empêche un cercle de se refermer en anneau (îlot) ; un disque sans ligne entoure le centre d'un tourbillon (rayon : moitié de l'écart plus une demi-largeur), où une ligne ne ferait pas un tour sans se recouper. Pas d'intégration au plus λ / 16 et échelle / 16.
- **Compatibilité** : un projet sans aucun de ces champs garde l'algorithme d'origine, inchangé (`streamlines`), et sa géométrie au micron ; le semis complet est absent par défaut du format (`false`), l'interface le coche pour une disposition Lignes fluides nouvelle. Les champs sont optionnels (`Option`, `skip_serializing_if`) : format 6 inchangé.
- **Interface** : préréglages **Eau calme** (ondulation 15°, période d'un tiers du petit côté de la plaque, turbulence 10° à grande échelle), **Balayage d'air** (turbulence 35°, échelle d'un tiers du petit côté), **Tourbillon** (centre au milieu de la plaque ou gardé, inclinaison 20°) ; ils ne changent que direction, turbulence, ondulation et semis (écart, largeur, extrémités, angle et tirage restent), et le préréglage reste allumé tant que les réglages sont les siens. Amplitude 0 = turbulence ou ondulation retirée du projet. Le centre est une poignée du canevas visible dans tous les onglets (pas un onglet de plus), prioritaire sur le corps d'un élément mais pas sur ses poignées.

**Décision — Voronoï étiré.**

- Réglages `stretch` (1 à 5, absent : 1) et `stretch_angle` (degrés). Application linéaire `S` : rotation de −direction puis compression du facteur `k` le long de l'axe ; la boîte de la zone perforable devient un parallélogramme convexe. Germes Poisson-disc (même générateur, `poisson_box`), relaxation de Lloyd pondérée et cellules calculés dans cet espace (`voronoi::cells_in` : cellule = parallélogramme coupé par les demi-plans médiateurs), puis cellules ramenées sur la plaque par `S⁻¹`. Une application linéaire garde la convexité et les côtés communs : la réduction de la demi-nervure et du congé, faite **sur la plaque** (`cell_geometry`), reste exacte (nervure mesurée = nervure demandée).
- **Densité** : dans l'espace comprimé, l'espacement vaut celui du canal Espacement, lu à la position réelle du point, divisé par √k : l'aire moyenne d'une cellule reste l'espacement au carré (longueur ≈ √k · espacement, largeur ≈ espacement / √k).
- **Facteur 1** : le chemin de calcul d'origine, inchangé (géométrie au micron, quelle que soit la direction). Facteur hors [1, 5] → erreur `value.out_of_range`.

**Alternatives écartées.** Lignes fluides : ondulation le long de chaque ligne (abscisse curviligne propre à la ligne) — deux voisines ondulent alors en décalage et se heurtent ; le champ partagé garde l'écart. Turbulence par sinus et cosinus de bibliothèque — résultats différents d'un bit entre natif et WebAssembly, qui suffisent à changer les lignes. Écart garanti appliqué aussi aux anciens projets — il change leur géométrie. Voronoï : distance anisotrope dans le calcul des cellules (métrique étirée) — équivalente à l'espace comprimé, sans réutiliser le code ; étirer les cellules après coup — la nervure s'étirerait avec elles.

**Validation.** Tests moteur : semis complet sur une plaque en U (sondes tous les 2 mm de la zone utile : plus grand vide 5,5 mm pour un écart de 8, contre 84,5 mm au semis d'origine) ; nervure minimale ≥ nervure demandée avec turbulence et ondulation à 90° (trois couples écart / largeur / nervure, aucun chevauchement) ; tourbillon d'inclinaison nulle : direction du champ tangente au cercle (1e-9°) et segments des lignes tangents au cercle centré sur le point à moins de 1°, sans îlot ; arc tangente polynomiale ; valeurs hors domaine ; lecture d'un projet v5 ; projets sans réglage v1.3 (plaque ronde avec élément, plaque en U, Voronoï à canaux) identiques à la v1.2 ; empreintes v1.3 figées, identiques en WebAssembly. Voronoï étiré : facteur 3 à 0°, rapport moyen longueur / largeur (moments d'inertie) dans [2,5 ; 3,5] sur plus de 200 cellules intérieures, aire moyenne conservée à 15 % ; nervure mesurée = 1,5 mm à 0,001 mm près (facteurs 1,7 à 5, directions −70 à 90°, avec et sans congé) ; facteur 1 quelle que soit la direction : empreinte d'origine.
