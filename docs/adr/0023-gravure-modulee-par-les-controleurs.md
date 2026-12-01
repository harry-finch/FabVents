# ADR-0023 : Gravure modulée par les contrôleurs (portrait guilloché)

Status: Accepted
Date: 2026-12-01

## Context

R-035 fait piloter les traits gravés (ADR-0021, ADR-0022) par les contrôleurs de la perforation (ADR-0004, ADR-0006, bruit R-015, image R-027) : un point gonfle la vague, une ligne fait varier la phase, une image module l'amplitude pour dessiner un **portrait guilloché**, comme sur un billet de banque. Les contrôleurs restent communs (pas de contrôleur propre à un calque) ; chaque calque choisit ses canaux. Deux traits voisins ne doivent jamais se croiser, même quand l'écart varie ; un calque qui ne suit rien doit garder exactement ses traits de R-033 / R-034 ; le résultat doit rester identique au bit près en natif et en WebAssembly.

## Decision

**Modèle.** Le calque gagne `follow` (`{"size", "spacing", "angle", "morph"}`, booléens, un canal faux n'est pas écrit, l'objet absent quand rien n'est suivi) et `blend` (second générateur, optionnel). Format 6 inchangé : les projets de R-033 / R-034 se relisent et se réécrivent à l'identique.

**Sens des canaux** (valeur = mélange ADR-0004 autour d'une base, cibles en valeur absolue) :

| Canal | Sens pour la gravure | Base |
|---|---|---|
| Taille | amplitude des traits (mm) | amplitude du générateur |
| Espacement | écart entre traits voisins (mm) | écart du générateur |
| Angle | déphasage ajouté (degrés) | 0 |
| Forme | mélange w ∈ [0, 1] avec le second générateur | 0 |

La même cible sert aux perforations et à la gravure : un contrôleur de Taille de cible 2 mm donne des trous de 2 mm et une amplitude de 2 mm. Pour un portrait, l'image se pose sur une partie non perforée (ou on accepte qu'elle module aussi les trous). Seconde harmonique de la rosette : elle garde son rapport à l'amplitude. Spirographe : l'amplitude est la distance du stylo au centre de la roue (mm), évaluée au centre de la roue.

**Nature des traits** (`Generator::nature`, `Generator::follows`) : *lignes* (vagues, clous de Paris), *anneaux* (rosette, grain d'orge, moiré, rose des vents), *rayons* (soleil), *bras* (spirales), *figure* (spirographe). L'écart et le mélange n'ont de sens que pour les familles ordonnées (lignes, anneaux) ; les clous de Paris n'ont ni amplitude ni phase ; le spirographe pas de phase. Un canal suivi que le générateur ne comprend pas : avertissement `engraving.follow_ignored` (champ `follow.<canal>`).

**Familles modulées** (`engrave::modulate`). Les lignes et les anneaux modulés sont calculés sur une grille de colonnes commune à tous les traits d'une famille (x dans le repère tourné ; θ autour du centre, N colonnes régulières sur le tour) :

1. *Lignes de base.* Écart non suivi : k·d (R₀ + k·d pour les anneaux). Écart suivi : **intégré le long de la normale** de proche en proche depuis le trait 0, b_k = b_{k−1} + d(point de b_{k−1}) (vers le bas : b_k = b_{k+1} − d(point de b_{k+1})). L'écart piloté étant toujours positif (sinon erreur `engraving.spacing_not_positive`, possible avec une cible symétrique), les lignes de base sont strictement ordonnées dans chaque colonne.
2. *Ondulation.* U = (1 − w)·U₁ + w·U₂ au point nominal (sur la ligne de base) : U₁ celle du générateur du calque avec l'amplitude et le déphasage modulés, U₂ celle du second générateur au même trait k et au même paramètre (x ou θ), avec le même déphasage. Écart, angle, rayon de départ et centre restent ceux du calque. Familles : grain d'orge (+U et −U) et moiré (n et n + s lobes) ont deux familles, mélangées famille à famille (la dernière du second générateur à défaut) ; les clous de Paris, deux directions, d'ondulation nulle (un second générateur Vagues les fait onduler).
3. *Borne.* Dans chaque colonne, deux traits voisins d'une même famille doivent rester séparés d'une marge μ = tol·(1 + 2·√(1 + s²)) (s : pente locale ; la simplification déplace un trait d'une tolérance au plus, mesurée en travers). Quand une paire ne l'est pas, l'ondulation de ses deux traits est ramenée (même forme, mise à l'échelle) sous ½·(plus petit écart de base voisin − μ) ; un trait borné peut en contraindre un autre, on recommence jusqu'à ce que la colonne soit ordonnée (au pire toute la colonne est bornée, ordonnée par construction). Seules les paires qui se croiseraient sont touchées : des vagues en phase d'amplitude supérieure à la moitié de l'écart restent telles quelles. Les points réduits sont comptés : avertissement `engraving.amplitude_bounded` (`count`, champ `follow`).

Deux colonnes voisines ordonnées donnent des segments qui ne se croisent pas : même abscisse pour les lignes ; pour les anneaux, deux cordes d'un même secteur de moins d'un demi-tour (1/ρ d'une corde est une sinusoïde en θ, négative aux deux bords d'un intervalle de moins de π, donc partout). Colonnes : flèche d'un quart de tolérance pour l'ondulation la plus fine et le cercle extérieur, et un écart minimal au plus (résolution des contrôleurs). Plafond de 4 millions de points (`engraving.too_dense`).

**Soleil, spirales, spirographe** : amplitude et déphasage par l'interface `generate::Modulation`, désormais en valeur absolue (`amplitude(base, point)`, `amplitude_max(base)` pour la portée et l'échantillonnage, `phase(point)`), implémentée par `modulate::Controls`. Ils n'ont pas d'écart : rien n'est borné (leurs traits se rejoignent déjà par construction au centre, ou se croisent : spirales en sens contraire, copies d'un spirographe).

**Non-régression.** Un calque dont aucun canal suivi n'est piloté par un contrôleur (canal non suivi, non compris, ou sans contrôleur) est calculé exactement comme avant (`generate::generate`). Les vagues et familles d'anneaux non modulées ont perdu leur paramètre de modulation sans changer un bit (multiplications par 1 et additions de 0 retirées) : empreintes des vingt préréglages sur un cadran et de deux calques de la plaque d'exemple figées dans `engrave::tests::unmodulated_engraving_is_unchanged_since_r034`.

**Mélange (canal Forme).** Le second générateur doit être de même nature (lignes ou anneaux) : sinon erreur `engraving.blend_incompatible` ; Forme suivie sans second générateur : `engraving.blend_missing` ; ses réglages sont contrôlés comme ceux du calque (champs `blend.…`). Un calque visible qui suit la Forme donne un sens au canal : l'avertissement `shape.morph_without_target` n'est plus émis.

**Cache.** La clé d'un calque qui suit au moins un canal contient les contrôleurs du projet ; celle d'un calque qui ne suit rien n'en contient pas.

**Déterminisme.** Le champ des contrôleurs lu par la gravure n'emploie plus de fonction de la bibliothèque mathématique : ellipses et polygones des contrôleurs, onde sinusoïdale de la répétition et gamma de l'image passent par `trig` (écarts de l'ordre de 1e-15, empreintes des perforations v1.0 inchangées). Vérifié par l'empreinte des traits de cinq projets modulés (image, bruit sur Taille / Espacement / Angle, rosette au bruit, mélange par une ellipse répétée, soleil piloté par un polygone), identique entre `fabvents info` et le moteur WebAssembly sous Node.

**Portrait guilloché** (`presets::portrait`). Sur le calque choisi : vagues horizontales d'amplitude de base nulle (le blanc donne des traits droits), écart = un centième du plus petit côté de l'image, entre 0,3 et 1,5 mm, longueur d'onde 2,5 écarts ; le calque suit la Taille seulement ; l'influence Taille de l'image : cible 0,42 écart (sous la borne : rien n'est borné), contraste 1,5, niveaux, gamma, seuil et inversion déjà réglés gardés, mode Contours retiré. Interface : en tête du menu des préréglages ; sans image, il en fait choisir une (ajoutée à la plaque et réglée en une seule étape d'annulation). CLI `fabvents engrave … --portrait [image]`, MCP `fabvents_engraving` avec `portrait`, WebAssembly `engrave_portrait`.

## Alternatives considered

- **Cibles relatives** (facteur de l'amplitude de base) : un calque d'amplitude nulle ne pourrait pas être modulé, or c'est le cas du portrait (traits droits dans le blanc) ; R-035 demande « un point de cible 2 mm → amplitude 2 mm ».
- **Écart local multiplié au point nominal** (k·d·facteur, l'interface prévue par R-034) : deux lignes voisines évaluent le facteur en des points différents et peuvent s'inverser ; l'intégration de proche en proche ordonne par construction.
- **Borne prudente partout** (amplitude < écart / 2 dès qu'un canal est suivi) : simple et lisse, mais elle aurait aplati des vagues classiques en phase (amplitude 0,5 pour 1 mm d'écart) et averti sur tout le calque ; la borne ne touche que les paires qui se croiseraient.
- **Écrêtage de la valeur** (U borné à ±limite) plutôt que mise à l'échelle : crêtes plates ; la mise à l'échelle garde la forme de l'ondulation.
- **Mélange point à point de deux courbes quelconques** (spirographe, soleil, spirales) : paramétrages différents (périodes, nombre de rayons, bras), sans correspondance naturelle ; refusé à code stable plutôt qu'approximé.
- **Échantillonneur adaptatif par trait** pour les anneaux modulés : l'intégration de l'écart en un angle quelconque coûterait k évaluations par point ; une grille commune intègre une fois par colonne et rend l'ordre vérifiable colonne par colonne.

## Consequences

Le même contrôleur pilote perforations et gravure (synchronisation FLD-06) ; l'inspecteur le dit (« Agit aussi sur l'amplitude de la gravure (calque 1) »). Les traits modulés d'une famille ne se croisent jamais ; la borne se voit (avertissement chiffré) au lieu de corriger en silence. Un portrait sur une grande plaque reste rapide (≈ 0,1 s en natif pour 200 × 150 mm). La modulation reste limitée à l'image en niveaux de gris (pas de seconde image couleur ni de profondeur de gravure, hors périmètre).

## Validation

Tests `engrave::tests::modulated` : point de cible 2 mm et de portée 30 mm sur des vagues d'amplitude nulle (2 mm sous le point, traits droits au-delà de 30 mm) ; dégradé noir → blanc sur l'amplitude (crêtes décroissantes le long du dégradé) ; écart piloté de 0,5 à 3 mm par un bruit, amplitude et phase pilotées, lignes voisines déphasées de 120° : aucun croisement sur 20 graines, borne signalée ; rosette et grain d'orge au bruit sans croisement (chaque famille) ; borne comptée et signalée ; sans contrôleur sur les canaux suivis, mêmes empreintes que sans suivi ; mélange de deux vagues par un cercle rempli (ondulation du second générateur dedans, du calque au-dehors) ; erreurs et avertissements du mélange et des canaux ignorés ; soleil, spirales et spirographe modulés ; recalcul quand un contrôleur suivi bouge ; aller-retour JSON ; portrait guilloché. `engrave::tests::unmodulated_engraving_is_unchanged_since_r034`, `pipeline::reference_set` verts. CLI `engraving_presets_apply_to_a_layer`, MCP `engraving_presets_are_listed_and_applied`, WebAssembly `engraving_portrait_is_exposed`.
