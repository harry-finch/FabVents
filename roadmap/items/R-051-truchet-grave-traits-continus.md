---
id: R-051
titre: "Truchet gravé (traits continus)"
resume: "Nouveau générateur de gravure : labyrinthe de quarts de cercle raccordés en traits continus (boucles et méandres), avec symétrie et pilotage par image."
statut: a-tester
jalon: v1.4
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Graver des labyrinthes de Truchet en traits continus : des quarts de cercle qui se raccordent d'une tuile à l'autre pour former boucles et méandres. En perforation, ces boucles feraient tomber des îlots (d'où les ponts de R-023) ; en gravure, rien ne tombe, on peut donc tracer le motif complet.

## Inclus

- Nouveau générateur de gravure **Truchet** : réseau de tuiles carrées, chaque tuile porte deux quarts de cercle (centrés sur deux coins opposés) dans l'une de ses deux orientations ; les arcs se raccordent exactement d'une tuile à l'autre.
- Réglages : côté de tuile (mm), angle et décalage du réseau, proportion de l'orientation B (le « hasard » : 0 % ou 100 % donne un motif régulier), graine, **symétrie** (aucune, miroir horizontal, miroir vertical, les deux) appliquée au tirage des orientations.
- **Traits chaînés** : les arcs qui se raccordent sont réunis en une seule polyligne (boucles fermées et méandres ouverts), pour graver d'un trait continu et réduire les déplacements à vide.
- Variante de tuile « Diagonales » (segments), comme en perforation.
- Orientation pilotable par le canal Morphing quand le calque le suit (R-035) : au-dessus de 0,5, orientation B — une image dessine dans le labyrinthe.
- Arcs exacts dans le DXF et le SVG (arcs, pas de polylignes facettisées) quand le format le permet ; sinon facettisés à la tolérance de la gravure.
- Préréglages : « Labyrinthe de Truchet », « Méandres réguliers », « Truchet miroir » ; « Au hasard » le propose.

## Hors périmètre

- Tuiles hexagonales ou de Smith à plus de deux états.
- Truchet pour la disposition Chemin (R-036) : idée à part.

## Dépendances

- R-033, R-034, R-035 (livrés). Réutiliser le tirage par indices de R-023 (déterminisme).

## Critères d'acceptation

- Les arcs voisins se raccordent : extrémités confondues à 0,001 mm, et le nombre de polylignes après chaînage égale le nombre de boucles et méandres attendu sur un petit réseau connu (test).
- Proportion 0 et 100 % : motif régulier, identique d'une graine à l'autre (test) ; symétrie miroir : tirage symétrique (test).
- Canal Morphing piloté par une image en deux tons : l'orientation suit l'image, tuile par tuile (test).
- Le chaînage réduit la longueur à vide d'au moins 50 % par rapport aux arcs isolés (test).
- Même graine → même géométrie, natif et WebAssembly.
- `cargo test --workspace`, clippy, `npm run check`, `npm test` sans erreur.

## Vérifications de l'utilisateur

- Composer un labyrinthe de Truchet gravé comparable à votre exemple et juger le rendu.
- Graver une petite plaque et vérifier que les traits sont continus.
