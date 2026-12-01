# ADR-0004 : Contrôleurs multi-canaux et mélange pondéré

Status: Accepted
Date: 2026-10-23

## Context

Dans SolidVents, des contrôleurs posés sur le canevas modulent quatre canaux (taille, espacement, angle, forme) ; un contrôleur peut être « synchronisé » entre plusieurs canaux avec des portées et des valeurs propres. La recherche proposait des attracteurs à intensité `[-1, 1]` combinés par `Max`, `Add` ou `Multiply` entre une taille mini et une taille maxi.

## Decision

- Un **contrôleur** = une géométrie (point, ligne ; courbe et image en v0.2) + une **influence optionnelle par canal** (`size`, `angle`, …) : portée (mm), valeur cible (unité du canal), bord net. La synchronisation est donc native : activer un canal sur un contrôleur existant.
- Chaque canal a une **valeur de base** (taille de la forme, rotation de la forme) : c'est la valeur loin de tout contrôleur.
- Poids `w = smoothstep(1 − d / portée)` (ou 1 / 0 en bord net). Mélange : `valeur = base + max(w) · (Σ w·cible / Σ w − base)`.
- Valeurs dans l'unité du canal (mm, degrés) : « 5 mm, 8 mm près du point » plutôt qu'une intensité abstraite.

## Alternatives considered

- `Max / Add / Multiply` : `Add` dépasse les bornes, `Multiply` annule tout loin des contrôleurs, et l'utilisateur doit raisonner en intensités relatives.
- Un contrôleur par canal (copies liées) : synchronisation plus fragile à maintenir dans le projet.

## Consequences

Deux contrôleurs qui se recouvrent donnent une valeur intermédiaire, jamais au-delà de leurs cibles (testé). L'angle est mélangé linéairement (pas de repliement à 360°), suffisant pour les usages courants. Les options de la v0.2 (côté unique, remplir une courbe fermée, disparition aléatoire, paliers d'angle) s'ajouteront à l'influence ou à la géométrie.

## Validation

Tests `field` (base loin, cible sur le contrôleur, pas de dépassement, bord net, canaux indépendants) ; essai à l'écran avec un point de taille et une ligne d'angle.

## Complément (v1.1, R-015) : contrôleur Bruit et dispersion

- **Bruit** : nouvelle géométrie `noise` (`scale` en mm, `octaves` de 1 à 6, `seed`, `offset`). Comme l'image, il couvre toute la plaque sans portée ; son poids est sa valeur `v ∈ [0, 1]` (maxima = 1), avec les options de l'image : `w = borne((v − ½)·contraste + ½)`, inverser (`1 − v`), seuil (`w ≥ ½`). Il se mélange aux autres contrôleurs par la même règle (`max(w)`, moyenne pondérée des cibles) : sa cible est la valeur atteinte aux maxima du bruit. Avec l'**angle symétrique**, le poids est l'écart à mi-hauteur `borne(|2v − 1|·contraste)` et le côté son signe : les sommets tournent vers la cible, les creux vers l'angle opposé, la mi-hauteur garde l'angle de base.
- **Calcul du bruit** (`noise`) : bruit de gradient de Perlin 2D, seize directions tirées par hachage entier (SplitMix64) des nœuds et de la graine, lissage d'ordre 5, octaves de fréquence double et d'amplitude moitié décalées l'une de l'autre, somme normalisée par son écart type puis bornée à `[0, 1]` (gain choisi pour que sommets et creux atteignent 0 et 1, moins de 1 % des valeurs bornées). Aucune fonction transcendante ni dépendance : additions, produits, divisions et `floor` IEEE 754, donc la même valeur au bit près en natif et en WebAssembly, indépendante de l'ordre d'évaluation. Invariance d'échelle exacte : `v(x, y ; s) = v(2x, 2y ; 2s)`.
- **Dispersion** (`shape.scatter`) : variations uniformes de la taille (facteur `1 ± size`, `size < 1`), de l'angle (± degrés) et de la position (± mm sur chaque axe), tirées par perforation (hachage de la position du germe au micromètre et de la graine). Elle s'applique **après** les canaux, lus au germe ; la perforation est ensuite construite à sa position déplacée et passe les contrôles habituels (zone, bords, taille mini, garde des éléments) : un trou rendu trop petit est retiré et compté (`holes.removed_small`), un chevauchement est détecté et fusionné comme les autres. Sans effet sur les cellules de Voronoï et les rubans des lignes fluides.
- **Valeurs hors domaine** : échelle ≤ 0 (`value.must_be_positive`), octaves hors 1 à 6, dispersion de taille hors `[0, 1)` (`value.out_of_range`), dispersions d'angle ou de position négatives (`value.must_be_non_negative`) : erreurs à code stable, jamais bornées en silence.
- **Format** : version 6 ; les nouveaux champs ont une valeur par défaut et ne s'écrivent pas quand ils sont nuls, les projets de version 5 se lisent et se calculent à l'identique (empreintes de géométrie de la 1.0 figées dans les tests).

Alternatives écartées : bruit simplexe (aspect voisin, mais son brevet historique et sa complexité n'apportaient rien ici) ; bruit de valeur (aspect « en blocs ») ; bornes du bruit par `tanh` (fonction de bibliothèque, résultat non garanti identique entre plateformes) ; dispersion appliquée avant les canaux (la taille d'un trou ne serait plus bornée autour de la valeur du canal).

Validation : tests `noise` (poids dans `[0, 1]` sur 10 000 points pour 1 à 6 octaves, invariance d'échelle exacte, graine et décalage, continuité, valeurs de référence au bit près), `field` (poids dans `[0, 1]` quels que soient contraste, octaves, inversion, symétrie et seuil), `pipeline` (reproductibilité au micron, dispersion de taille ± 20 % sur plus de 2 000 trous, trous retirés et chevauchements signalés, erreurs, non-régression 1.0), `project` (lecture d'un projet de version 5) ; empreinte comparée entre le natif et le WebAssembly.

## Complément (v1.4, R-035) : les canaux pilotent aussi la gravure

Un calque de gravure peut suivre, canal par canal (`follow`), les mêmes contrôleurs, mélangés par la même règle : la valeur du canal au point nominal d'un trait devient l'amplitude (Taille, base : l'amplitude du générateur), l'écart entre traits (Espacement, base : l'écart du générateur), un déphasage (Angle, base 0) ou le mélange avec un second générateur (Forme, base 0). Les cibles s'entendent en valeur absolue (mm, degrés, 0 à 1), les mêmes pour les perforations et la gravure. Détails, borne des traits voisins et portrait guilloché : [ADR-0023](0023-gravure-modulee-par-les-controleurs.md).
