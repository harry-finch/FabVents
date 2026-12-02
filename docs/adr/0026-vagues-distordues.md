# ADR-0026 : Vagues distordues (gravure)

Status: Accepted
Date: 2026-12-02

## Context

R-050 veut graver des champs de lignes organiques, comme des courbes de niveau ou un tissu froissé : des lignes parallèles déformées par un bruit doux, qui se resserrent et s'écartent sans jamais se croiser. Le générateur Vagues (ADR-0021) ne trace que des sinusoïdes régulières ; la modulation par les contrôleurs (ADR-0023) sait déjà calculer des familles de lignes sur une grille de colonnes commune et empêcher deux lignes voisines de se croiser, mais sa borne ramène brusquement l'ondulation d'un trait vers sa ligne de base : avec un bruit de grande amplitude, cela ferait des pics. Contraintes : projets existants identiques au micron (format 6 inchangé), cœur déterministe et identique en natif et en WebAssembly.

## Decision

**Modèle.** `Waves` gagne `distortion` (absente, donc non écrite, par défaut) : `{"intensity": mm ≥ 0, "scale": mm > 0, "octaves": 1 à 4, "seed"}`. Absente ou d'intensité nulle, les vagues sont celles d'avant (même chemin de calcul, empreintes figées vertes). Valeurs hors domaine : erreurs `value.*` sur `distortion.intensity`, `distortion.scale`, `distortion.octaves`.

**Déplacement.** La ligne k (repère tourné de l'angle, ligne de base b_k, ondulation U_k) est déplacée perpendiculairement à sa direction de D_k(x) = I·g / √(1 + g²), g = 0,75 · fbm(point nominal / échelle) — le bruit fractal du contrôleur Bruit (R-015, sans fonction transcendante), mais sans sa borne dure : saturé, il aplatirait les lignes en paliers. La fonction g/√(1 + g²) est lisse et reste sous l'intensité (« déplacement maximal »). D s'ajoute à l'ondulation (sinusoïde, contrôleurs, mélange) : les vagues distordues passent toujours par les familles modulées (`modulate::families`, avec `Controls::none()` sans contrôleur). Les colonnes suivent aussi le bruit (chaque octave vue comme une sinusoïde d'amplitude I/2ᵏ et de longueur d'onde échelle/2ᵏ), et les lignes sont générées sur la boîte du masque élargie de I.

**Jamais de croisement : ordre par projection.** Dans chaque colonne, les positions voulues r_k = b_k + U_k + D_k deviennent les positions y_k les plus proches au sens des moindres carrés sous la contrainte y_k − y_{k−1} ≥ μ_k. Avec z_k = y_k − Σμ, c'est une régression isotone de r_k − Σμ (algorithme des blocs adjacents, linéaire) : la projection sur un convexe est continue, donc un trait reste continu d'une colonne à la suivante et les lignes que le bruit ferait se croiser se resserrent en faisceau. μ_k vaut l'épaisseur d'outil du calque × √(1 + s²) plus la marge de simplification d'ADR-0023 (trois tolérances élargies selon s), s étant la plus forte pente des lignes voisines (quatre de part et d'autre). Un faisceau peut être plus raide que ses lignes voulues : trois passes élargissent μ selon la pente des traits ordonnés, étalée sur ±16 colonnes (maximum puis moyenne glissants), pour que l'écart reste continu — une rétroaction sans lissage rendait l'écart discontinu (pentes de 190 mesurées). Mesuré sur 20 graines d'une distorsion extrême (écart 1 mm, intensité 12 mm, échelle 20 mm, 4 octaves, sinusoïde déphasée de 90°) : aucun croisement, aucun trait sous l'outil. Les points déplacés sont comptés : message `engraving.amplitude_bounded` de gravité **information** (le resserrement est voulu), champ `distortion.intensity` ; avec les contrôleurs seuls (R-035), il reste un avertissement.

**Nombre de lignes.** `engrave::line_count` : lignes nominales k·d dont la hauteur, mesurée perpendiculairement aux lignes depuis le centre du générateur, tombe dans l'étendue du masque ; rapport `engraving.lines` (WebAssembly, CLI `info`, MCP), affiché sous l'écart.

**Préréglages et tirage.** Courbes de niveau, Tissu, Dunes : écarts en unités du masque (ADR-0022), intensité et échelle en part du rayon utile (le dessin garde ses proportions d'un cadran à un panneau). « Au hasard » tire une distorsion six fois sur dix, dans une suite de tirage à part : les autres réglages d'une graine restent ceux d'avant.

## Consequences

- Les vagues sans distorsion, et tous les autres générateurs, sont inchangés au micron.
- Les lignes distordues ne se croisent jamais ; elles peuvent se toucher visuellement à l'épaisseur d'outil (faisceaux), ce que l'avertissement signale. Un réglage extrême peut encore laisser deux traits sous l'outil : l'avertissement `engraving.strokes_too_close` le dit.
- La distorsion d'un second générateur de mélange (canal Morphing) est ignorée : seule son ondulation se mélange.
- Calcul en O(lignes × colonnes) par passe ; une plaque de 200 × 150 mm se grave en environ 0,1 s en natif.
