# ADR-0018 : Disposition Le long du contour

Status: Accepted
Date: 2026-12-01

## Context

R-024 ajoute des rangées de perforations parallèles au contour de la zone utile, de plus en plus petites vers l'intérieur (« Along Bounds » de HoleSnap Mesh). C'est surtout utile avec un contour libre importé, que les grilles ne suivent pas. Exigences : chaque rangée à distance constante du contour (rangée k à marge + retrait + k × pas du bord de la plaque, ± 0,01 mm sur un rectangle) ; une rangée qui se scinde donne une rangée par boucle ; perforations réparties régulièrement sur chaque rangée fermée ; option pour faire le tour des éléments de plaque ; canaux Taille, Angle et Forme comme ailleurs ; pas lié à la taille (ADR-0014) ; un contour importé de 5 000 sommets en moins de 2 s dans le navigateur.

## Decision

- **Rangées = érosions** : la zone utile (plaque réduite de la marge ∩ zone perforée, `Plate::perforable`, privée des éléments de plaque élargis de leur garde si `around_features`) est mise en formes orientées par `i_overlay` (`boolean::region` : extérieurs dans le sens trigonométrique, trous dans le sens horaire). La rangée k est le bord de la zone érodée de `retrait + k · pas` (`boolean::inset`, jonctions arrondies au pas angulaire le plus fin d'`i_overlay`, 0,01 π) : tous ses points sont à exactement cette distance du contour, les coins rentrants s'arrondissent, les coins saillants restent vifs (érosion exacte, comme un décalage d'outil vers l'intérieur). Chaque contour (extérieur, ou tour d'un élément) est une rangée : une rangée qui se scinde donne une rangée par boucle.
- **Érosion par pas** : l'érosion d'un coup d'une grande profondeur est très lente avec `i_overlay` (les bandes de décalage des arêtes voisines se recouvrent : 1,4 s pour un haricot importé de 1 000 sommets à 38 mm). Les rangées sont donc érodées depuis la rangée précédente, par pas d'au plus un pas entre rangées ; l'érosion par des disques se compose exactement. Avant chaque pas, les sommets alignés à 0,002 mm près sont retirés (Ramer-Douglas-Peucker, `fit::simplify`) : les jonctions arrondies en ajoutent à chaque pas. La flèche reste bornée par celle d'un pas (≤ 0,001 mm pour un pas de 8 mm) et ne s'accumule pas.
- **Retrait** (`start`) : absent par défaut, il vaut alors un demi-pas (le pas résolu en pas lié) : la première rangée de perforations entières tient dans la zone, comme les cases d'une grille centrée. Réglé, 0 met la première rangée sur le contour (critère d'acceptation : rangée k à marge + k × pas).
- **Répartition** : chaque boucle commence au point le plus proche du milieu du bas de la boîte de la zone (les rangées successives partent du même endroit), puis `curve::place_along` en tracé fermé : nombre arrondi d'espacements locaux, répartis régulièrement, comme les anneaux. Quinconce : les rangées impaires décalées d'un demi-intervalle. Orientation : la tangente de la rangée (zone à gauche).
- **Perforations trop serrées** : sur un coin saillant aigu ou au fond étroit de la zone (dernière rangée en lame mince, ses deux côtés face à face), une perforation n'est pas posée à moins de `0,6 × min(espacement local, pas)` d'une perforation déjà posée (rangées extérieures d'abord). Deux voisines d'une rangée autour d'un coin droit restent à au moins `espacement / √2` et ne sont pas touchées ; les rangées voisines sont à un pas. Le nombre de perforations non posées est signalé (info `layout.rows_crowded`, champ `layout.pitch`).
- **Format** (version 6 inchangée) : `{"mode": "contour", "pitch", "spacing", "start"?, "rows" (0 : jusqu'au remplissage), "stagger", "orient", "around_features", "pitch_link"?}`. Pas lié : `pitch` est la distance « entre » (taille de base), `spacing` « le long » (taille locale) ; le retrait automatique suit le pas résolu.
- **Cache** : les éléments de plaque entrent dans la clé des germes quand les rangées en font le tour.
- **Contrôles** : `pitch`, `spacing` > 0, `start` ≥ 0 ; trop de rangées (plus de 2 000) ou de sommets denses → `layout.too_many_holes` sur le pas. Solveur : `spacing` (le pas suit dans la même proportion, un retrait réglé reste).

## Alternatives considered

- Érosion d'un coup depuis la zone pour chaque rangée : exacte mais très lente en profondeur (voir plus haut).
- Coins saillants arrondis (ouverture morphologique) : les points des coins ne seraient plus à la distance voulue du contour ; la spécification exclut seulement de garder les coins vifs dans les rangées décalées, qu'une érosion arrondit déjà aux coins rentrants.
- Remplacer la dernière rangée en lame mince par son axe médian : plus juste, mais il faudrait un squelette ; l'exclusion par distance donne une seule ligne de perforations, décalée d'au plus la demi-épaisseur de la lame.
- Une perforation posée sur chaque coin vif (comme les sommets marqués des anneaux polygonaux) : la spécification demande une répartition régulière sur la boucle fermée.

## Consequences

Sur un rectangle, les perforations sont à la distance exacte du contour (± 0,01 mm), coins compris. Autour d'un coin saillant droit, deux perforations voisines peuvent se rapprocher jusqu'à `espacement / √2` : avec un pas lié en écart constant, la nervure y est approchée, pas garantie (comme le long d'un anneau). La dispersion et le canal Taille s'appliquent ensuite comme ailleurs. Contour de 5 000 sommets : environ 0,4 s en natif (dont 0,35 s pour la zone perforable de la plaque, commune aux autres dispositions qui découpent au bord), 1,2 s en WebAssembly sous Node (Node 22, M-series).

## Validation

Tests `pipeline::along_contour` : rectangle 200 × 150, marge 6, pas 8, retrait 0 : chaque perforation à 6 + 8k mm du bord (± 0,01), rangées 0 à 8, coins arrondis ou vifs ; retrait par défaut (demi-pas) : aucune perforation retirée au bord, aucun chevauchement, info `layout.rows_crowded` ; nombre maximal de rangées ; disque : répartition régulière ; quinconce ; contour libre importé d'un SVG (haricot en courbes de Bézier) : aucune perforation hors de la zone utile, rangées à distance constante (± 0,02), une rangée scindée en deux boucles ; éléments contournés : aucune perforation dans la garde, une rangée autour du trou ; contour de 5 000 sommets ; pas lié et pas trop fin. `boolean::insets_keep_holes_and_split`, `project::contour_layout_roundtrips_with_defaults`, `validate::contour_layout_values_are_checked`, `solve::contour_rows_follow_the_solved_spacing`, `pitch_link::every_linkable_layout_follows_the_size`.
