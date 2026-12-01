# ADR-0022 : Générateurs guillochés et préréglages

Status: Accepted
Date: 2026-12-01

## Context

R-034 donne à la couche de gravure (ADR-0021) le répertoire classique du guillochage : rosettes, grain d'orge, moiré, rose des vents, soleil, spirales, spirographe, clous de Paris, avec une vingtaine de préréglages et un tirage au hasard reproductible. Les générateurs doivent rester déterministes au bit près entre le natif (CLI, MCP, bureau) et le WebAssembly (interface), signaler des traits trop proches pour l'outil sans rien corriger, et préparer R-035 (modulation de l'amplitude, de l'écart et du déphasage par les contrôleurs, mélange de deux générateurs).

## Decision

**Modèle.** `Generator` (énumération étiquetée de `project.rs`) gagne huit variantes : `rosette`, `barleycorn`, `moire`, `compass`, `sunburst`, `spirals`, `spirograph`, `hobnail` (identifiants dans `project::GENERATORS`, ordre d'affichage). Le calque gagne `center` (optionnel, non écrit quand il est absent) : centre du générateur ; absent, centre du masque (centre du cadran, milieu de la boîte du masque). Tous les champs ont une valeur par défaut serde ; les projets de R-033 se relisent et se réécrivent à l'identique ; format 6 inchangé.

**Repère.** `GenFrame` donne, vus du centre, `r_in` (distance au masque, 0 si le centre est dedans ; rayon intérieur d'un anneau centré) et `r_out` (point du masque le plus éloigné, noté R_ext). Angles en degrés, θ autour du centre, u(φ) = (cos φ, sin φ). Les générateurs rayonnants tracent les traits k ≥ 0 de rayon nominal R₀ + k·d qui, élargis de l'amplitude, rencontrent [r_in, r_out] ; un rayon nominal nul est omis.

**Formules.**

- *Rosette* : r = R₀ + k·d + A_k·sin(nθ + k·α) + A₂_k·sin(m(nθ + k·α)), A_k = A·(1 − a + a·min(1, R/R_ext)) et de même A₂_k (a : amortissement de 0 à 1, R : rayon nominal). Courbes fermées. A = A₂ = 0 : cercles concentriques espacés de d.
- *Grain d'orge* : pour chaque k, r = R₀ + k·d + A·sin(nθ + k·α) puis r = R₀ + k·d − A·sin(nθ + k·α).
- *Moiré* : famille 1, r = R₀ + k·d + A·sin(nθ + k·α) ; famille 2, mêmes rayons, n + s lobes (s de 1 à 4) ; leur battement dessine s pétales. R₀ : centre dégagé.
- *Rose des vents* : r = R₀ + k·d + A·|cos(n(θ − rotation))|^p ; 2n maxima par tour.
- *Soleil* : rayon i (N rayons), paramétré par r de max(R₀, r_in − A) à R_ext : centre + r·u(φ) + w·u(φ + 90°), φ = rotation + 360·i/N + τ·r/R_ext, w = A·sin(360·r/λ). Traits ouverts.
- *Spirales* : bras i, centre + ρ·u(rotation + 360·i/N ± θ), θ ≥ 0, ρ = r(θ) + A·sin(mθ) ; Archimède r(θ) = R₀ + pas·θ/360, logarithmique r(θ) = R₀·g^(θ/360) ; nombre d'or : g = φ⁴, le rayon est multiplié par φ à chaque quart de tour. θ va de l'angle où r = max(R₀, r_in − A) à celui où r = R_ext + A ; « sens contraire » ajoute les N bras de signe −.
- *Spirographe* : anneau R, roue r = R·Q/P, stylo à h·r. Hypotrochoïde : (R − r)·u(t) + h·r·u(−t·(P − Q)/Q), Q < P ; épitrochoïde : (R + r)·u(t) − h·r·u(t·(P + Q)/Q). R est choisi pour que le rayon extérieur (R ∓ r + h·r, atteint en t = 0) vaille le rayon demandé. Période t = 360·Q / pgcd(P, Q) : courbe fermée. Copie i : rayon − i·réduction (omise si ≤ 0), tournée de rotation + i·rotation par copie.
- *Clous de Paris* : deux familles de droites d'écart d (vagues d'amplitude nulle), l'une à la rotation, l'autre à rotation + 90° (carrés) ou + angle (losanges, angle strictement entre 0 et 180°).
- *Vagues* : inchangées (ADR-0021), sinus calculé par `trig`.

**Échantillonnage.** Vagues et clous de Paris gardent le pas régulier de R-033. Les autres générateurs passent par un échantillonneur adaptatif : au moins 32 segments par tour (8 par ondulation), chaque segment coupé en deux tant que son milieu ou ses quarts s'écartent de la corde de plus d'un quart de tolérance (profondeur 22 au plus). Le compte des points arrête un calque au-delà de 4 millions (`engraving.too_dense`, champ du réglage de densité : `spacing`, `rays`, `pitch` ou `growth`, `copies`).

**Déterminisme.** Le module `trig` réunit `cos_sin_deg` (Turing) et `atan2_deg` (lignes fluides), déplacés sans changement (empreintes v1.3 et v1.0 inchangées), et ajoute `exp` (réduction de Cody et Waite par ln 2, Taylor de degré 16, multiplication exacte par 2^k), `ln` (exposant lu dans les bits, mantisse dans [√½, √2], série de artanh) et `powf`. Ils n'emploient que les quatre opérations, la racine carrée, `floor` et `round`, exactes en IEEE 754 : mêmes bits en natif et en WebAssembly. Vérifié par l'empreinte des traits de 57 projets (vingt préréglages sur un cadran de 40 mm et sur une plaque de 200 × 150 mm, seize tirages au hasard, centre choisi), identique entre `fabvents info` et le moteur WebAssembly sous Node.

**Modulation (R-035).** Les générateurs ne lisent l'amplitude, l'écart et le déphasage qu'à travers le trait `generate::Modulation` (facteur d'amplitude, facteur d'écart, déphasage ajouté), évalué au point nominal de chaque échantillon (sur le cercle, le rayon ou la droite sans ondulation) ; `Unmodulated` rend 1, 1 et 0, sans changer un bit. R-035 y branchera les canaux des contrôleurs ; le mélange de deux générateurs pourra interpoler les rayons des familles rayonnantes, toutes exprimées comme r(k, θ) par `Sampler::rings`.

*Révisé par R-035 ([ADR-0023](0023-gravure-modulee-par-les-controleurs.md)).* L'interface `Modulation` rend désormais une amplitude absolue (`amplitude(base, point)`, `amplitude_max(base)`) et un déphasage ; elle ne sert plus qu'au soleil, aux spirales et au spirographe. Les familles de lignes et d'anneaux modulées passent par `engrave::modulate` (grille de colonnes, écart intégré le long de la normale, borne des traits voisins) ; leurs fonctions non modulées ont perdu le paramètre sans changer un bit (empreintes figées).

**Préréglages et hasard** (`engrave::presets`). Un préréglage est une fonction du masque vu du centre (`Fit` : r_in, rayon utile — rayon extérieur d'un cadran, demi-côté le plus court de la boîte d'un autre masque —, R_ext, unité d'écart u = 0,5 mm × √(largeur de la bande / 20 mm), bornée entre 0,4 et 3) : rayons de départ juste au-delà du bord intérieur, ou là où un lobe mesure deux unités le long du cercle (familles lobées, jusqu'à la moitié du rayon utile), figures au rayon utile, écarts en unités. Changer de générateur reprend le préréglage de départ de ce générateur. `random(graine, calque, plaque)` tire un générateur et des réglages plausibles avec `rng::Rng` (SplitMix64) : même graine, même masque → même générateur, donc même géométrie. La graine est affichée et saisissable dans l'interface, mais n'est pas enregistrée dans le projet (les réglages tirés le sont).

**Traits trop proches** (`engrave::near`). Avertissement `engraving.strokes_too_close` (champ : réglage de densité du calque ; valeur : plus petite distance) quand deux traits voisins sont plus proches que l'épaisseur d'outil. Les traits sont regroupés par courbe d'origine du générateur ; deux courbes qui se croisent ou se touchent (à deux tolérances près) quelque part dans le masque — croisements cherchés sur les courbes entières simplifiées, avant la découpe, même sous une perforation — ne comptent pas, ni les bouts coupés par la région ; une courbe se compare à elle-même hors de ses voisinages immédiats le long du trait (épingles, spires), sauf si elle se recoupe. Mesure : segments recoupés en morceaux d'au plus une maille (4 × outil, 0,25 mm au moins), rangés par leur milieu dans une grille, comparés aux mailles voisines. Les croisements sont dans le cache du calque ; l'épaisseur d'outil n'y est pas : la changer ne refait que la mesure.

## Alternatives considered

- **`sin`, `cos`, `exp`, `ln` de la bibliothèque standard** : rapides, mais Rust les délègue à la libm de la plateforme ; rien ne garantit le dernier bit identique entre macOS et WebAssembly, et un micron d'écart change l'empreinte.
- **Pas d'échantillonnage régulier pour tous les générateurs** : une borne de courbure sûre pour les spirographes à pointes et les roses à grand exposant imposerait des millions de points ; l'adaptatif suit la forme et reste déterministe.
- **Distance entre tous les traits, croisements compris** : le grain d'orge, les clous de Paris et les copies d'un spirographe se croisent par construction et seraient toujours signalés. Exclure seulement les traits découpés qui se croisent laissait de faux avertissements quand le croisement tombe sous une perforation : les croisements se cherchent donc sur les courbes entières.
- **Graine enregistrée dans le calque** : elle ne décrirait plus rien dès qu'un réglage tiré est retouché ; les réglages tirés sont le projet, la graine sert à retrouver un tirage.
- **Torsion du soleil en degrés par millimètre** : indépendante du masque, mais peu parlante ; « rotation au bord du masque » se lit sur la pièce, et les préréglages l'adaptent.

## Consequences

La gravure couvre le répertoire du guillochage, partout identique (natif, WebAssembly). Les préréglages sont un point de départ à juger à l'atelier (l'utilisateur dira lesquels garder). Un calque dense sur une grande plaque coûte quelques centaines de millisecondes (générateur, découpe, croisements, mesure), une fois : le cache par calque évite de le refaire. R-035 dispose de l'interface `Modulation` ; R-036 peut réutiliser les courbes des générateurs avant découpe.

## Validation

Tests `engrave::generate::tests` : rosette d'amplitude nulle (cercles espacés de d à 1e-9 près), rose des vents n = 8 (16 maxima), spirale logarithmique au nombre d'or (rapport φ par quart de tour à 1e-12, chaque sommet sur la spirale), spirographe 10:3 (période 1080°, premier et dernier points à moins de 0,001 mm, courbe fermée), rayons du repère. `engrave::tests` : tous les préréglages sans erreur ni trait trop proche, dans un cadran de 40 mm et sur une plaque de 200 × 150 mm ; préréglages adaptés au masque ; tirages au hasard reproductibles (même générateur, même empreinte) et sans erreur ; cercles d'une rosette au micron autour d'un centre choisi ; avertissement des traits trop proches (valeur, champ, sans recalcul quand l'outil change, grain d'orge non signalé) ; erreurs par champ des nouveaux réglages ; aller-retour JSON de tous les générateurs. `engrave::near::tests`, `trig::tests`. CLI : `engraving_presets_apply_to_a_layer` ; MCP : `engraving_presets_are_listed_and_applied` ; WebAssembly : `engraving_presets_are_exposed`. `pipeline::reference_set` vert.
