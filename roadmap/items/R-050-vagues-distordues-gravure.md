---
id: R-050
titre: "Vagues distordues (gravure)"
resume: "Le générateur Vagues reçoit une distorsion par bruit lisse : lignes organiques, façon courbes de niveau, qui se resserrent sans jamais se croiser."
statut: a-tester
jalon: v1.4
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Graver des champs de lignes ondulées organiques, comme des courbes de niveau ou un tissu froissé : des lignes parallèles déformées par un bruit doux, qui se resserrent et s'écartent par endroits sans jamais se croiser. Le générateur Vagues ne fait aujourd'hui que des sinusoïdes régulières.

## Inclus

- Le générateur **Vagues** reçoit un réglage **Distorsion** : les lignes sont déplacées par un champ de bruit lisse (bruit de Perlin du moteur, R-015), dans la direction perpendiculaire aux lignes.
- Réglages de la distorsion : intensité (mm, déplacement maximal), échelle (mm, taille des ondulations du bruit), détails (octaves, 1 à 4), graine ; l'ondulation sinusoïdale existante (amplitude, longueur d'onde, déphasage) reste et s'additionne. Intensité 0 = vagues actuelles, au micron.
- Nombre de lignes affiché à côté de l'écart (calculé sur le masque), pour retrouver le réglage « nombre de lignes » habituel.
- **Jamais de croisement** : deux lignes voisines peuvent se rapprocher jusqu'à l'épaisseur d'outil mais ne se coupent pas ; là où le bruit les ferait se croiser, l'ondulation est bornée (mécanisme de R-035) et le moteur le signale par son avertissement existant.
- Préréglages : « Courbes de niveau », « Tissu », « Dunes » (ajoutés aux préréglages de gravure, adaptés au masque).
- « Au hasard » tire aussi la distorsion.
- Compatible avec la modulation par les contrôleurs (R-035) et avec les perforations le long des courbes (R-036).
- Déterministe, identique en natif et en WebAssembly (bruit et trigonométrie du moteur).

## Hors périmètre

- Distorsion des générateurs rayonnants (rosette, soleil…) : idée à part si le besoin se confirme.
- Couleurs, fond, épaisseur de trait variable : la gravure reste un trait d'outil.

## Dépendances

- R-033, R-034, R-035 (livrés).

## Critères d'acceptation

- Intensité 0 : géométrie identique à celle d'aujourd'hui (empreintes de gravure figées inchangées).
- Distorsion maximale sur 20 graines : aucun croisement entre lignes voisines (test), avertissement de bornage quand il y a lieu.
- Même graine → même géométrie, en natif et en WebAssembly (empreintes comparées).
- Les trois préréglages gravent une plaque de 200 × 150 mm sans erreur ni trait plus proche que l'outil.
- `cargo test --workspace`, clippy, `npm run check`, `npm test` sans erreur.

## Vérifications de l'utilisateur

- Composer un champ de lignes distordues comparable à votre exemple et juger le rendu.
- Graver ou tracer une petite plaque et juger la finesse du résultat.
