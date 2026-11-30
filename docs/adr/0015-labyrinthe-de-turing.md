# ADR-0015 : Labyrinthe de Turing (réaction-diffusion)

Status: Accepted
Date: 2026-11-30

## Context

R-021 ajoute une disposition organique qui n'existe nulle part ailleurs dans FabVents : labyrinthes, empreintes digitales, taches et bandes issus de la réaction-diffusion (motifs de Turing), orientés et mis à l'échelle localement par les contrôleurs. Comme Voronoï et le maillage, la disposition donne la forme des trous. Contraintes : moteur pur et déterministe (même projet → même géométrie en natif et en WebAssembly), calcul complet en moins de 3 s pour une plaque de 200 × 150 mm à l'échelle de 4 mm dans le navigateur, et réponse en moins de 300 ms au taux d'ouverture.

## Decision

### Simulation (`turing::simulate`)

- **Modèle de Gray-Scott** (substrat `u`, activateur `v`) : `∂u/∂t = Du ∇·(T ∇u) − u v² + F (1 − u)`, `∂v/∂t = Dv ∇²v + u v² − (F + k) v`, Euler explicite, `u = 1, v = 0` au départ, avec des pavés d'un tiers de période (`u = 0,5`, `v = 0,25` plus un bruit par cellule) tirés de la graine (SplitMix64, `rng`). Bords sans flux (rangées fantômes). Durée fixe de 3 000 unités de temps (motif formé et presque immobile) ; pas de temps `dt = min(1, 0,9 / max(coefficient central))`.
- **Grille** : boîte de la zone perforable élargie d'une période (pour éloigner les bords de la simulation), pas `h = 2 × échelle la plus fine / période`, soit environ 10 cellules par période. Les deux champs sont en `f32`, la boucle intérieure est écrite pour la vectorisation automatique (tranches de même longueur, sans test de bord).
- **Préréglages** (coefficients ; période mesurée en cellules par le test `turing::tests::calibrate`, rapport de diffusion `Du / Dv = 2`) :

  | Préréglage | F | k | Du | Dv | Anisotropie | Période | Pavés semés |
  | --- | --- | --- | --- | --- | --- | --- | --- |
  | Labyrinthe | 0,029 | 0,057 | 0,12 | 0,06 | 1 | 10,0 | 25 % |
  | Empreinte | 0,029 | 0,057 | 0,12 | 0,06 | 1,5 | 10,8 | 25 % |
  | Taches | 0,030 | 0,062 | 0,12 | 0,06 | 1 | 8,8 | 10 % |
  | Bandes | 0,037 | 0,060 | 0,12 | 0,06 | 5 | 10,6 | 25 % |

  Des taches semées trop serrées s'éteignent par endroits : 10 % suffisent, elles se divisent jusqu'à couvrir la plaque.
- **Échelle** (`scale`, base du canal Espacement) : demi-période, soit la largeur d'une bande (perforation ou nervure) à 50 % d'ouverture, ou le rayon d'une tache à 50 %. **Échelle locale** : la diffusion est multipliée par `(s(p) / s_min)²` au nœud (la période varie comme la racine de la diffusion) ; la grille suit l'échelle la plus fine (échantillonnée sur une grille d'essai) et le pas de temps l'échelle la plus grossière.
- **Anisotropie (canal Angle)** : la diffusion du substrat est `r` fois plus forte en travers des bandes (normale `n = (−sin θ, cos θ)`) que le long, celle de l'activateur reste isotrope : `T = I + (r − 1) n nᵀ`. Une anisotropie appliquée aux deux espèces ne ferait qu'étirer un labyrinthe isotrope (bandes de largeurs inégales, à peine orientées) ; une anisotropie différentielle sélectionne l'orientation des bandes et garde leur largeur (essais du prototype ; test : 41° près d'une ligne à 45°, 2° sans contrôleur, avec `r = 1,5`). `θ` est la direction des bandes (degrés, base `angle` de la disposition). Le Labyrinthe et les Taches sont isotropes : le canal Angle y est sans effet (l'onglet est retiré).
- **Schéma anisotrope** : `T : ∇²u` en somme de dérivées secondes le long des axes et des diagonales, à poids positifs (`α1 ∂xx + α2 ∂yy + α3 ∂d1d1 + α4 ∂d2d2`, `α3 − α4 = 2 Dxy`, part isotrope `β` = 1/3 de la trace quand elle est possible) : stencil 3 × 3 positif (stable, sans oscillation) tant que `|Dxy| ≤ min(Dxx, Dyy)`, soit une anisotropie ≤ 5,8. Isotrope, c'est le laplacien à 9 points (2/3, 1/6, −10/3).
- **Déterminisme** : la boucle n'emploie que `+`, `−`, `×` en `f32` (IEEE 754, sans FMA : Rust ne contracte pas, WebAssembly n'en a pas ; pas de parallélisme). Les coefficients par nœud sont calculés en `f64` sans fonction transcendante (`cos 2θ` et `sin 2θ` par polynômes après réduction exacte au quart de tour, `turing::cos_sin_deg`), puis arrondis en `f32`. Les contrôleurs (distances, `hypot`) peuvent différer d'un ulp entre plateformes : l'arrondi en `f32` l'absorbe, sauf valeur à moins d'un ulp d'une frontière d'arrondi (probabilité ~1e-9 par nœud). Empreintes figées dans `turing::pipeline_tests::fingerprints_are_stable` et vérifiées identiques en WebAssembly (Node, `fabvents_bg.wasm`) ainsi que les quatre préréglages sur 200 × 150 mm.
- **Coût** : travail = cellules × pas, limité à 2,5·10⁹ (≈ 15 fois la plaque de référence) ; au-delà, ou si l'échelle locale passe sous 0,2 mm, erreur `layout.too_fine` (champ `layout.scale`), sans calcul. Mesures (Apple M4) : plaque de 200 × 150 mm à l'échelle de 4 mm, 290 × 225 cellules, 3 000 pas : 0,2 s en natif ; 0,37 à 0,56 s dans Chrome selon le préréglage (WebAssembly ; 1,3 s pour le premier calcul après le chargement de la page, avant l'optimisation du code par le navigateur) ; 1,2 s à l'échelle de 2,5 mm.

### Contours (`turing::contours`)

- **Lissage** (`smoothing`, 0 à 1) : flou binomial séparable du champ (`round(2σ²)` passes de [1 2 1] / 4, `σ = lissage × période / 4` cellules), sans exponentielle.
- **Seuil** : quantiles du champ flouté sur les nœuds de la zone utile (plaque réduite de la marge ∩ zone perforée, hors gardes des éléments). Le taux visé se rapporte à l'aire de la **plaque**, comme le taux mesuré : la part locale de la zone utile à ouvrir vaut `κ × taux local`, `κ = aire de la plaque / aire utile`. **Canal Taille** = taux local (en %) : seuil `Q(1 − κ φ(p))` par nœud. Une correction multiplicative (au plus six passes, sans relancer la simulation) ramène l'aire ouverte à 0,1 % de la plaque de l'aire visée. Si la zone utile est trop petite pour le taux visé, avertissement `layout.open_limited` (valeur : taux le plus haut possible).
- **Zone utile dans le champ** : `g = min(v − seuil, −α (B + 0,001 mm))`, `B` = distance signée à la zone utile (marge, zone, gardes des trous de fixation et zones réservées). Les contours longent la marge et contournent les éléments ; le mode de bord est sans effet : les perforations sont toujours découpées au contour exact de la zone et autour des éléments (sémantique « Découper »), ce qui retire les écarts de facettisation.
- **Contours** : carrés marchants (intérieur à gauche ; case ambiguë tranchée par la valeur au centre), trois itérations de Chaikin (B-spline quadratique, côtés divisés par 8 : flèche bien sous 0,004 mm), puis simplification de Ramer-Douglas-Peucker à 0,002 mm, comme les formes dessinées. Contours extérieurs (sens trigonométrique) = perforations ; contours en sens horaire = îlots de matière, rangés dans le plus petit extérieur qui les contient.
- **Perforations** : un germe par contour extérieur (centre de gravité), contour imposé (`Seeds::shapes`) et îlots (`Seeds::islands`). Un trou qui entoure des îlots passe par les booléens : ses îlots, à l'envers, sont retirés par la règle non nulle (`i_overlay`) ; les îlots sont comptés et signalés comme les autres (`holes.islands`), de même qu'une perforation qui entoure un trou de fixation et sa garde. Perforation plus petite que la taille mini (diamètre équivalent) : retirée et comptée.
- **Mesures** : les perforations sont de longs polygones ; la nervure se cherche par une grille de segments (`metrics::measure_regions`) : paires trop fines à la nervure mini, puis la plus fine jusqu'au rayon de recherche avec une borne qui se resserre (6 ms en natif pour 300 taches et 40 000 sommets, contre 100 ms pour une grille sans borne). La matière entre deux bras d'une même perforation, ou un îlot, n'est pas une nervure entre deux trous : elle n'est pas mesurée.

### Pipeline, solveur, interface

- **Étage de simulation** séparé avant les germes, en cache (`SimKey` : disposition sans le taux ni le lissage, plaque, contrôleurs des canaux Espacement et Angle). Les germes (contours) dépendent en plus du taux, du lissage, des contrôleurs du canal Taille, des éléments de plaque et de la génération de la simulation. `Pipeline::simulated` dit si la simulation a été relancée. Changer le taux d'ouverture : 5 à 20 ms en WebAssembly sous Node, 38 à 45 ms dans Chrome (calcul du worker), sur la plaque de référence.
- **Solveur** (FAB-06) : il règle `open` ; le seuil vise déjà le taux, quelques pas de la sécante (au plus 6) corrigent l'écart dû au bord et aux petites perforations retirées, avec un seul pipeline (une simulation). Nervures trop fines : dichotomie vers le taux le plus haut qui les respecte (`reached: false`). L'échelle ne règle pas le taux : `solve.unsupported`.
- **Progression** : le calcul tourne dans le worker ; la simulation ne rend pas la main (une progression fine demanderait un rappel par pas, hors du moteur pur). La barre d'état affiche « Calcul… » quand un calcul dure plus de 250 ms.
- **Format** : disposition `{"mode":"turing","preset","scale","open","smoothing","angle","seed"}`, champs par défaut ; version 6 inchangée, les projets existants se lisent tels quels.

## Alternatives considered

- Autres modèles (FitzHugh-Nagumo, Schnakenberg) ou coefficients réglables : hors périmètre ; Gray-Scott couvre les quatre familles avec deux paramètres.
- Schéma implicite ou spectral (FFT) : pas de temps plus grands, mais une FFT anisotrope à coefficients variables n'existe pas, et l'implicite demande un solveur linéaire par pas ; l'explicite vectorisé suffit au budget.
- Parallélisme (threads WebAssembly) : demande des en-têtes d'isolement et casse le déterminisme de l'ordre des opérations, inutile au budget.
- Lissage par congés (décalages `i_overlay` aller-retour) : rayon exact, mais coûteux sur 40 000 sommets et facettisé autrement que les formes dessinées ; le flou du champ adoucit aussi les goulets.
- Respecter les modes de bord Centre et Entiers : une grande perforation de labyrinthe touche presque toujours la marge ; « Entiers » la retirerait, « Centre » n'a pas de sens pour une région ; la découpe au contour est la seule lecture utile.
- Ponts automatiques vers les îlots : hors périmètre (idée à part).

## Consequences

Les contours sont fins (sommets tous les 0,1 à 0,3 mm) : un STEP de 80 × 60 mm pèse environ 9 Mo (une face plane par côté), une plaque de 200 × 150 mm plusieurs dizaines de Mo. L'orientation du canal Angle est mélangée comme un angle ordinaire (0° et 170° passent par 85°, pas par −5°). Une échelle locale très variable allonge la simulation (pas de temps réglé sur l'échelle la plus grossière, grille sur la plus fine) et la grille de bord est plus grossière là où l'échelle est grande. La matière autour d'un trou de fixation entièrement entouré d'une perforation est un îlot (signalé).

## Validation

Tests `turing` : sinus et cosinus polynomiaux, stencil = tenseur au second ordre et positif, carrés marchants orientés (extérieur et îlot) ; `turing::pipeline_tests` : même projet → même empreinte, graine différente → autre empreinte, empreintes figées (identiques en WebAssembly) ; taux visé 40 % atteint à ± 2 points sur 200 × 150 mm pour les quatre préréglages (mesuré : 39,9 à 40,1 %) ; Empreinte avec une ligne prolongée à 45° sur le canal Angle : orientation moyenne des bandes près de la ligne à 45° ± 10° (tenseur de structure des contours), 0° ± 10° sans contrôleur ; taux, lissage, canal Taille sans nouvelle simulation, échelle et graine avec ; canal Taille (moitié à 60 % : part ouverte locale) et canal Espacement (moitié à l'échelle double : deux fois moins de contour) ; erreurs (échelle ≤ 0, taux hors ]0, 100[, lissage hors [0, 1], simulation trop lourde) ; îlots comptés, perforations dans la zone et hors de la garde d'un trou de fixation ; taux hors d'atteinte signalé ; solveur (30 % atteint en au plus 8 essais, échelle refusée) ; DXF et STEP. `metrics::region_bridges_match_the_pairwise_measure`. Deux STEP valides dans FreeCAD (labyrinthe 80 × 60 avec un îlot : 2 solides ; taches sur un disque de 70 mm en deux dalles), au volume calculé.
