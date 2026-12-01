# ADR-0024 : Perforations le long des courbes guillochées

Status: Accepted
Date: 2026-12-01

## Context

R-036 veut des perforations qui suivent les courbes du guillochage : une rosette, un spirographe ou un soleil de trous, et une façade d'enceinte dont le cadran gravé et les trous restent accordés. La disposition Chemin (LAY-08) pose déjà des perforations le long de tracés, mais il faut les dessiner à la main ; les générateurs de gravure (ADR-0021, ADR-0022, modulés par ADR-0023) savent produire ces courbes exactement. Contraintes : les projets existants se relisent et se calculent à l'identique (format 6 inchangé), le cœur reste déterministe, et la gravure évite les perforations (ADR-0021) : prendre les traits gravés comme tracés créerait une boucle perforations → évitement → gravure → perforations.

## Decision

**Modèle.** `PathLayout` gagne `source` (absent, donc non écrit, à sa valeur par défaut) :

- `{"type": "drawn"}` (défaut) : les tracés dessinés `paths`, comme avant ;
- `{"type": "guilloche", "generator": {…}, "mask": {…}, "center": {x, y}}` : un générateur guilloché propre au Chemin, avec son masque (zone utile, cadran ou tracé fermé) et son centre, comme un calque de gravure mais sans garde ni outil (`GuillocheSource`, vue comme un calque d'identifiant 0 par `GuillocheSource::layer`). Valeur par défaut à l'échelle des perforations : rosette à six lobes, anneaux à 8 mm ;
- `{"type": "layer", "layer": id}` : les courbes du générateur du calque de gravure `id`, avec son masque, son centre et sa modulation par les contrôleurs (R-035). Les courbes suivent le calque en direct : modifier son amplitude déplace les trous.

Avec une source guillochée, `paths` est gardé (retour aux tracés dessinés) mais ignoré et non validé.

**Courbes avant l'évitement** (`engrave::source`). Les tracés sont les courbes du générateur **avant** l'évitement des perforations, découpées par la région du masque seulement (plaque réduite de la marge ∩ masque, `region::mask`, sans les obstacles). La boucle est ainsi rompue : les tracés ne dépendent ni des perforations ni des traits gravés. Un calque lié qui suit les contrôleurs donne ses courbes **modulées** (mêmes familles et même borne que la gravure, ADR-0023) : ce sont les mêmes courbes que les traits gravés avant leur découpe, à l'échantillonnage près (voir plus bas). Le partage passe par `engrave::generate_lines`, extraite de `layer_strokes` sans changer les traits d'un calque.

**Précision.** Les courbes sont échantillonnées plus finement que la gravure (tolérance passée au générateur `SAMPLING` = 0,8 µm, soit une flèche de 0,2 µm), puis simplifiées (Ramer-Douglas-Peucker) à `SIMPLIFY` = 0,6 µm : chaque point d'un tracé reste à `DEVIATION` = 0,8 µm au plus de la courbe exacte (mesuré : 0,62 µm sur la rosette du test d'acceptation). Pour un calque lié modulé, la marge de la borne des traits voisins (trois tolérances, ADR-0023) se calcule à cette tolérance fine : là où l'ondulation est bornée, les trous peuvent différer de quelques microns des traits gravés à 0,005 mm. Taille : quelques centaines de nœuds par anneau (≈ 1 000 pour un anneau de 50 mm de rayon à six lobes) ; une conversion de cinq anneaux donne environ 5 000 nœuds.

**Pose.** Les tracés (`Curve` sans congé, ouverts ou fermés : un anneau entièrement dans le masque reste fermé, un anneau coupé par le masque donne des morceaux ouverts) passent par la pose des tracés dessinés (`layout::path`), sans changement : espacement le long du tracé (canal Espacement), répartition régulière sur un tracé fermé (nombre entier de perforations : l'espacement réel d'un anneau de longueur L vaut L / round(L / e), à 1 % de e dès que L ≥ 50·e), centrage sur un tracé ouvert, rangées parallèles, orientation selon le tracé, pas lié à la taille (ADR-0014), canaux Taille, Angle et Forme. Des trous de courbes voisines qui se chevauchent (anneaux en opposition de phase, rayons d'un soleil près du centre) sont fusionnés et signalés comme toujours (`holes.merged`, FAB-04).

**Pipeline.** Un étage « 0 bis » calcule les tracés d'une source guillochée, en cache sous la clé (source, calque désigné sans identifiant ni visibilité ni garde ni outil, contrôleurs s'il en suit, plaque) ; les germes dépendent de sa génération (`SeedsKey::path_gen`). Changer l'épaisseur d'outil, la garde ou la visibilité du calque lié ne repose pas les perforations ; changer son générateur, son masque, son centre ou un contrôleur qu'il suit, si. La gravure reste calculée après la découpe, comme avant.

**Préréglages.** Les préréglages, le tirage au hasard et les générateurs de départ de R-034 servent aussi à la source propre, avec une adaptation `Fit::for_holes` : masque et centre comme pour un calque, mais unité d'écart = espacement des perforations le long du tracé (les courbes d'un préréglage, à une ou deux unités l'une de l'autre, donnent des rangées espacées comme les trous). Seul le générateur de départ de la rosette diffère (`source::for_kind`) : six lobes, écart de 1,5 espacement, amplitude de 0,3 espacement, amortie vers le centre — des anneaux qui ne se croisent pas, donc des rangées de trous nettes (la « rosette des heures » de départ de la gravure, aux anneaux qui se croisent, donnerait d'emblée un semis de trous fusionnés). Interface et WebAssembly : le calque 0 désigne la source du Chemin (`engrave_preset`, `engrave_random`, `engrave_generator`, `engrave_mask_center`) ; CLI `engrave … --path`, MCP `fabvents_engraving` avec `path: true`.

**Convertir en tracés** (`engrave::source::freeze`, WebAssembly `path_curves`, CLI `convert-paths`, MCP `fabvents_convert_paths`) : les courbes de la source deviennent les tracés dessinés `paths` (ceux d'avant sont remplacés), source revenue à `drawn`. Ce sont exactement les tracés que la pose utilisait : géométrie des trous identique au bit près (au micron après relecture du fichier JSON).

**Erreurs.** Réglages de la source propre contrôlés comme ceux d'un calque (champs `layout.source.<réglage>`, `layout.source.mask.…`) ; calque lié introuvable : `layout.path_layer_missing` ; calque lié en erreur : `layout.path_layer_invalid` (ses propres erreurs restent sur le calque) ; trop de points : `engraving.too_dense` sur `layout.source.<densité>` ou `layout.source.layer`. Un masque hors de la plaque ne donne aucun tracé (`holes.none`). Conversion d'un Chemin déjà dessiné : `layout.path_drawn` ; d'une autre disposition : `layout.not_path`.

**Interface.** Section Chemin du panneau Disposition : source en sélecteur pleine largeur (Tracés / Guilloché / Calque) ; Guilloché : choix du générateur, préréglages (sans le portrait), Au hasard à graine affichée, réglages du générateur (composant `GeneratorFields`, partagé avec la section Gravure), puis l'espacement et les rangées, puis « Masque et centre » sous un repli (zone utile ou cadran ; un masque tracé lu dans un fichier est gardé) ; Calque : choix du calque (s'il y en a plusieurs) et rappel du calque suivi ; bouton « Convertir en tracés ». L'onglet Chemin du canevas n'apparaît qu'avec des tracés dessinés. Passer de Calque à Guilloché copie les réglages du calque (les trous ne bougent pas) ; choisir Calque sans calque de gravure en crée un (avec les réglages de la source guillochée s'il y en avait une, sinon la rosette de départ) ; supprimer le calque suivi donne au Chemin une copie de ses réglages.

## Consequences

- Les projets existants (source absente) se lisent, se calculent et se réécrivent à l'identique ; empreintes de référence v1.0 inchangées.
- Un cadran gravé et ses trous restent accordés : un seul jeu de réglages (le calque) pilote les deux.
- Les tracés d'une conversion sont lourds (milliers de nœuds) : modifiables nœud par nœud, mais la conversion est surtout utile pour retoucher localement ou pour figer un dessin.
- Hors périmètre : rubans découpés le long des courbes (R-037), gravure qui contourne chaque trou. Le canevas ne montre pas les courbes de la source (les perforations les révèlent) et le cadran d'une source propre se règle par ses champs, pas par des poignées.
