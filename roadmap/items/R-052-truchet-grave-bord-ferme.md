---
id: R-052
titre: "Truchet gravé : bord fermé"
resume: "Option qui ne garde que des tuiles entières et referme les extrémités du bord deux par deux : toutes les courbes deviennent des boucles fermées, réseau ajustable au masque."
statut: a-tester
jalon: v1.4
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Que le Truchet gravé (R-051) se termine proprement au bord du masque : aujourd'hui le réseau de tuiles est coupé par le masque et chaque arc qui sort laisse une extrémité ouverte. L'utilisateur veut des courbes qui se referment correctement à la limite.

## Inclus

- Option **Bord fermé** du générateur Truchet (gravure) : seules les tuiles entières qui tiennent dans le masque, avec une réserve d'une demi-tuile, sont gardées ; le long du contour de cet ensemble de tuiles, les extrémités d'arcs voisines sont reliées deux par deux par un arc de fermeture (demi-cercle sur un côté droit, quart de cercle dans un coin saillant ou rentrant), de sorte que **toutes les courbes sont des boucles fermées**.
- Le contour de l'ensemble de tuiles peut être en escalier (cadran, tracé) : les fermetures suivent l'escalier. Plusieurs îlots de tuiles sont traités séparément.
- Option **Ajuster au masque** : le réseau est centré dans le masque et le côté de tuile est adapté pour qu'un nombre entier de tuiles remplisse le rectangle englobant de la zone ; le côté réellement utilisé est affiché à côté du réglage (aucune valeur changée en silence).
- Bord fermé coché par défaut pour un nouveau calque Truchet (et dans les préréglages Truchet) ; un calque existant sans le champ garde son rendu actuel (coupé au bord).
- Chaque boucle fermée est une seule polyligne ; arcs exacts dans le DXF et le SVG, fermetures comprises.
- Fonctionne avec les symétries, la proportion, la variante Diagonales (fermeture par segments) et l'orientation par le canal Morphing.

## Hors périmètre

- Les traits restent interrompus autour des perforations et des éléments de plaque (garde) quand la plaque est perforée : la fermeture ne vaut que pour le bord du masque.
- Tuiles partielles au bord (seules les tuiles entières sont gardées).

## Dépendances

- R-051 (livré).

## Critères d'acceptation

- Masque rectangulaire, Bord fermé : aucune extrémité ouverte (chaque polyligne est fermée), sur 20 graines et les trois symétries (test).
- Masque disque (cadran) et tracé fermé : idem, aucune extrémité ouverte, aucun point hors du masque (test).
- Les arcs de fermeture se raccordent aux arcs des tuiles à 0,001 mm et sont des arcs exacts dans le DXF (test).
- Ajuster au masque : nombre entier de tuiles dans chaque direction, côté réel affiché et égal à celui utilisé (test).
- Champ absent : géométrie identique à celle d'aujourd'hui (empreintes figées) ; même graine → même géométrie, natif et WebAssembly.
- `cargo test --workspace`, clippy, `npm run check`, `npm test` sans erreur.

## Vérifications de l'utilisateur

- Graver ou tracer une plaque Truchet sans perforation et vérifier que toutes les courbes se referment au bord.
