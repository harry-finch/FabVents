# ADR-0027 : Truchet gravé (traits continus)

Status: Accepted
Date: 2026-12-02

## Context

R-051 veut graver des labyrinthes de Truchet en traits continus. La disposition Truchet (R-023, ADR-0017) découpe des fentes qui s'arrêtent avant le bord de leur tuile pour ne jamais fermer de boucle (un îlot tomberait) ; en gravure rien ne tombe, on trace le motif complet, et l'intérêt est de graver chaque boucle ou méandre d'un seul trait. Les traits de gravure sont des polylignes (ADR-0021), découpées par le masque, simplifiées et ordonnées ; les exports DXF et SVG les écrivent en segments droits.

## Decision

**Générateur.** `Generator::Truchet(EngraveTruchet)`, type `truchet` : `tile` (`arcs` | `diagonals`, l'énumération de R-023), `side` (> 0), `angle`, `offset_x`, `offset_y`, `proportion` (0 à 1), `seed`, `symmetry` (`none` par défaut, non écrite ; `horizontal` : miroir haut ↔ bas ; `vertical` : gauche ↔ droite ; `both`). Nature `Tiles` (nouvelle) : rien ne se module ni ne se mélange, sauf l'orientation.

**Réseau.** La tuile (i, j) couvre [i·s, (i + 1)·s] × [j·s, (j + 1)·s] dans le repère tourné de l'angle, d'origine le centre du générateur plus le décalage ; le réseau couvre la boîte du masque. Orientation A : arcs de rayon s/2 centrés sur les coins bas gauche et haut droit (diagonale de haut gauche à bas droit) ; B : la tuile tournée d'un quart de tour.

**Orientation.** Canal Forme suivi (`follow.morph`, sans second générateur : `Controls::of` garde ce canal pour un Truchet, `validate_layer` ne demande pas de `blend`) : B au-dessus de 0,5, au centre de la tuile. Sinon, tirage par indices entiers `truchet::draw_b(graine, proportion, [i, j])` — celui de R-023, extrait de `random_b` sans changer ses tirages : 0 ou 1 donnent un motif régulier, le même pour toute graine. Symétrie : les axes passent par l'origine du réseau, sur un bord de tuile (une tuile n'est jamais symétrique d'elle-même) ; la tuile i < 0 prend le tirage de −1 − i, inversé (une tuile reflétée échange A et B, pour les arcs comme pour la diagonale).

**Chaînage.** Les pièces forment un graphe : arcs → nœuds = milieux des côtés (degré ≤ 2 : chemins et cycles disjoints) ; diagonales → nœuds = coins (degré ≤ 4). Les traits partent d'abord des nœuds de degré impair (bords du réseau), dans l'ordre des nœuds, puis des cycles restants (boucles fermées) ; aux coins des diagonales, le trait continue tout droit s'il le peut. Les nœuds sont calculés une fois à partir de leurs indices : deux arcs qui se raccordent ont la même extrémité au bit près. Les points intermédiaires suivent le cercle exact (trigonométrie de `trig`, flèche ≤ tolérance / 4). Sur une plaque de 200 × 150 mm, la longueur à vide après ordre est moins de la moitié de celle des arcs isolés pris dans l'ordre des tuiles, avec quatre fois moins de levées d'outil au moins (test). Remarque : rangés par l'ordre du plus proche voisin, des arcs isolés retrouveraient d'eux-mêmes la plupart des chaînes ; le gain du chaînage est surtout dans les levées d'outil.

**Arcs exacts à l'export.** Le pipeline garde des polylignes (découpe, simplification, distances, ordre, canevas inchangés). À l'export, `Drawing::stroke_arcs` reconstruit les arcs d'un calque Truchet à arcs : les suites d'au moins trois sommets sur un cercle de rayon s/2 passant par leurs bouts (à tolérance / 4 près, même sens de rotation, balayage ≤ 100°) deviennent un arc ; un segment droit restant entre deux arcs de cercles tangents de sens contraires (raccord en S dont la simplification a retiré le point de contact) redevient deux arcs par ce point. DXF : `POLYLINE` à *bulge* (code 42) ; SVG : commande `A`. Seuls les bouts découpés par le masque restent des segments droits.

**Préréglages et tirage.** Labyrinthe de Truchet (proportion 50 %), Méandres réguliers (0 %), Truchet miroir (symétrie double) ; côté en unités du masque. « Au hasard » propose le Truchet une fois sur dix, dans une suite de tirage à part : les tirages des autres graines sont inchangés.

## Consequences

- Les autres générateurs et leurs exports sont inchangés.
- Le Truchet suit seulement le canal Forme ; les autres canaux cochés donnent `engraving.follow_ignored`.
- Une source guillochée de Chemin (R-036) peut techniquement prendre un Truchet (ses courbes sont des polylignes) ; ce cas n'est pas spécifié (idée à part).
- `engraving.too_dense` (champ `side`) si le réseau dépasse le plafond de points.
- Bord fermé (tuiles entières, extrémités du bord refermées) et réseau ajusté au masque : ADR-0028 (R-052).
