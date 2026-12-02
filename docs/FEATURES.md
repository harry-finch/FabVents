# Inventaire des fonctions

Périmètre fonctionnel de FabVents, établi à partir de l'inventaire des fonctions de SolidVents (recherche du 22/10/2026, dossier `docs/research/`, hors dépôt) et des besoins des makers. Chaque fonction a un identifiant stable, un jalon ([ROADMAP.md](../ROADMAP.md)) et un état.

États : **fait** · **en cours** · **prévu** · **hors périmètre**. *Ajout* = fonction absente de SolidVents.

## Dispositions (LAY)

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| LAY-01 | Grille carrée, hexagonale (60°), quinconce ; pas, angle, décalage. v1.1 : **ondulation** des rangées ou des colonnes (sinusoïde : amplitude, longueur d'onde, déphasage d'une ligne à la suivante ; pas mesuré le long de la vague par l'abscisse curviligne ou projeté ; formes selon la tangente), compatible avec l'angle, les torsions, l'alternance et tous les canaux ; chevauchements signalés ; amplitude < 0 ou longueur d'onde ≤ 0 → erreur (ADR-0013) | v0.1, v1.1 | fait |
| LAY-02 | Rotation des formes par rangée / colonne (surface vrillée) | v0.1 | fait |
| LAY-03 | Aléatoire : Poisson-disc à densité variable, graine reproductible | v0.2 | fait |
| LAY-04 | Spirale continue. v1.1 : spirale d'**Archimède** (écart constant entre spires) ou **logarithmique** (rayon de départ > 0, croissance par tour en %) ; espacement le long de la spirale **régulier** ou **selon le rayon** (espacement × rayon / départ : motif autosimilaire) ; sens, centre, orientation selon la tangente (ADR-0013) | v0.2, v1.1 | fait |
| LAY-05 | Anneaux concentriques. v1.1 : anneaux **polygonaux** (3 à 12 côtés, angle ; départ et pas mesurés entre côtés parallèles), perforations réparties sur le périmètre ou **sommets marqués** (une perforation sur chaque sommet), formes selon le côté (bissectrice au sommet) (ADR-0013) | v0.2, v1.1 | fait |
| LAY-06 | Fibonacci (angle d'or 137,5°) ; l'espacement y varie avec la distance au centre | v0.2 | fait |
| LAY-07 | Hachures croisées : treillis de fentes au milieu des arêtes, matière aux croisements | v0.2 | fait |
| LAY-08 | Chemin : répétition le long d'un tracé. v1.4 : **source** des tracés (`layout.source`, absente : tracés dessinés, projets inchangés) — **générateur guilloché** propre (générateurs, préréglages, tirage au hasard de R-033 / R-034 à l'échelle des perforations ; masque zone utile ou cadran, centre) ou **calque de gravure** lié, dont les courbes (modulées s'il suit des contrôleurs) sont suivies en direct : cadran gravé et trous accordés ; courbes prises avant l'évitement des perforations, découpées par le masque, à 0,8 µm au plus des courbes exactes ; espacement le long de la courbe (canal Espacement), rangées parallèles, orientation, canaux Taille, Angle et Forme ; chevauchements entre courbes voisines fusionnés et signalés (FAB-04) ; **Convertir en tracés** : tracés dessinés modifiables nœud par nœud, géométrie des trous identique ; erreurs `layout.path_layer_missing`, `layout.path_layer_invalid` ; CLI `engrave --path`, `convert-paths`, MCP `fabvents_engraving` (`path`), `fabvents_convert_paths` (ADR-0024) | v0.2, v1.4 | fait |
| LAY-09 | Orientation selon le chemin (concentrique, spirale, chemin) | v0.2 | fait |
| LAY-10 | Voronoï : Lloyd, nervures variables, congés aux sommets. v1.3 : **étirement** des cellules (facteur 1 à 5, direction en degrés ; calcul dans un espace comprimé puis retour sur la plaque, nervure et congé exacts sur la plaque ; densité du canal Espacement lue à la position réelle, aire moyenne d'une cellule conservée ; facteur 1 : géométrie d'origine au micron ; facteur hors [1, 5] → erreur) (ADR-0009) | v0.5, v1.3 | fait |
| LAY-11 | Lignes fluides : rubans d'épaisseur et de courbure variables. v1.3 : **turbulence** (bruit du contrôleur Bruit, deux octaves : amplitude 0 à 90°, échelle, graine), **ondulation** (amplitude 0 à 90°, longueur d'onde ; autour d'un centre, nombre entier d'ondes par tour), **direction autour d'un centre** (poignée déplaçable sur le canevas dans tous les onglets, inclinaison vers le centre de −90 à 90° : cercles, spirales, rayons ; disque sans ligne autour du centre), **semis complet** à la Jobard-Lefer (germes à un écart de chaque ligne puis dans les zones vides ; coché pour une disposition nouvelle, absent des projets antérieurs) ; dès qu'un réglage v1.3 est présent, écart entre rubans ≥ nervure minimale et ligne qui ne se referme pas sur elle-même (pas d'îlot) ; sinon semis et géométrie d'origine au micron ; préréglages **Eau calme**, **Balayage d'air**, **Tourbillon** ; valeurs hors domaine → erreur ; déterministe en natif et en WebAssembly (ADR-0009) | v0.5, v1.3 | fait |
| LAY-12 | Disposition scriptée (« IA sur mesure ») avec curseurs déclarés | v0.7 | fait |
| LAY-13 | Alternance de la grille (carrée, hexagonale, quinconce) : damier, une rangée ou une colonne sur deux ; rotation alternée (ajoutée à la rotation de base, aux torsions et au canal Angle) et décalage alterné dans le repère de la grille ; vannerie de fentes, triangles alternés (bouton « Paver des triangles » : grille carrée en damier, nervure égale) | v1.1 | fait |
| LAY-14 | Maillage (nid d'abeille à nervure réglée) : cellules hexagonales, carrées, triangulaires alternées ou en losange (angle aigu 30 à 90°) ; pas = diamètre du cercle inscrit nervure comprise, nervure (canal Taille, constante sur chaque côté), congé (canal Forme jusqu'au cercle inscrit ; au-delà, avertissement `layout.fillet_limited` et cercle inscrit), angle, décalage ; canaux Espacement et Angle sans effet ; modes de bord ; contours exacts (SVG, DXF, STEP) ; solveur sur la nervure ou le pas (ADR-0009) | v1.1 | fait |
| LAY-15 | Rayons (réseau polaire) : N rayons (2 à 360), nombre fixe ou doublé (écart le long de l'anneau entre une et deux fois celui du premier anneau, nouvelles perforations au milieu des rayons), pas des anneaux (canal Espacement, moyenne sur l'anneau), rayon de départ (0 : perforation au centre), torsion par anneau, orientation aucune / radiale / tangentielle, décalage | v1.1 | fait |
| LAY-16 | **Pas lié à la taille** (grille, y compris ondulée et alternée, hachures, aléatoire, spirales, anneaux circulaires et polygonaux, Fibonacci, chemin, rayons ; le long du contour en v1.2) : mode **Libre** (mm, par défaut), **Proportionnel** (pas = facteur × taille) ou **Écart constant** (pas = taille + écart : nervure constante) ; taille de référence = diamètre du cercle circonscrit à la forme ; valeurs « le long » et « entre les lignes » (pas X / Y de la grille, rangées des hachures, spires, anneaux, rangées d'un chemin) ; grille, hachures et distances entre lignes suivent la taille de base, les espacements des dispositions à espacement libre la taille locale (canal Taille au point ; un dégradé de taille écarte les perforations de lui-même) ; canal Espacement inactif dans les modes liés (onglet atténué, note dans les panneaux) ; facteur ≤ 0 ou écart < 0 → erreur ; le solveur règle le facteur ou l'écart, la taille est refusée en Proportionnel (`solve.size_proportional`) ; préréglages : mode et valeurs gardés (ADR-0014) | v1.1 | fait |
| LAY-17 | **Labyrinthe de Turing** (*Ajout*) : réaction-diffusion de Gray-Scott sur la zone perforable, champ seuillé, contours (carrés marchants) lissés, facettisés puis simplifiés à 0,002 mm : la disposition donne la forme des trous ; préréglages **Labyrinthe**, **Empreinte** (bandes orientées, fourches), **Taches**, **Bandes** ; échelle (largeur d'une bande à 50 %, base du canal Espacement = échelle locale), taux d'ouverture visé (%, rapporté à la plaque, base du canal Taille = taux local), lissage, direction (canal Angle : orientation locale des bandes par diffusion anisotrope, Empreinte et Bandes), graine ; simulation en cache (taux, lissage, canal Taille, éléments : contours seulement), déterministe en natif et en WebAssembly ; toujours découpé au contour de la zone et autour des éléments ; îlots comptés ; échelle ≤ 0, taux hors ]0, 100[, lissage hors [0, 1] ou simulation trop lourde (`layout.too_fine`) → erreur ; zone trop petite pour le taux → `layout.open_limited` (ADR-0015) | v1.2 | fait |
| LAY-18 | **Nervures de feuille** (*Ajout*) : arborescences par colonisation de l'espace (attracteurs Poisson-disc, croissance pas à pas, distances d'influence et de destruction), tracées en fentes effilées (rubans réunis par `i_overlay`) : la disposition donne la forme des trous, **une découpe par racine, sans îlot** ; racines **posées** sur le canevas (onglet Racines, outil Point, déplaçables ; sans point : milieu du bas de la zone) ou réparties le long du **bas de la zone utile** ; écart entre branches (base du canal Espacement = densité locale), couverture (part des attracteurs gardés), profondeur de ramification (0 à 16), largeur au tronc (base du canal Taille = largeur locale) et aux pointes, selon la longueur restante jusqu'à la pointe la plus lointaine, lissage, direction privilégiée et sa force (canal Angle), graine ; deux branches séparées d'au moins la nervure minimale hors du voisinage d'une même fourche, branches arrêtées avant la marge, les trous de fixation et les zones réservées (avec leur garde) : garanti par un élagage exact ; ramifications plus courtes que l'écart retirées ; racine hors de la zone ou sans place → `layout.roots_blocked` ; couverture hors ]0, 100], profondeur > 16, largeurs ≤ 0, lissage ou force hors [0, 1] → erreur ; toujours découpé au contour exact de la zone ; déterministe en natif et en WebAssembly ; pas de solveur (ADR-0016) | v1.2 | fait |
| LAY-19 | **Tuiles de Truchet** (*Ajout*) : labyrinthe de fentes à bouts ronds sur un réseau de tuiles carrées ; variante **arcs** (deux quarts de cercle centrés sur deux coins opposés, âme en arc exacte) ou **diagonales** (une fente droite) ; côté de tuile, largeur de fente (base du canal Taille = largeur locale), **pont** (chaque fente s'arrête à pont / 2 du bord de sa tuile : écart entre tuiles voisines ≥ pont, **aucun îlot**), angle et décalage du réseau ; orientation de chaque tuile tirée au hasard (graine, proportion de l'orientation B) ou imposée par le **canal Forme** quand il est piloté (au-dessus de 0,5 : orientation B ; une image en deux tons dessine dans le labyrinthe) ; canaux Espacement et Angle sans effet ; modes de bord fente par fente ; contours exacts (arcs) dans le SVG, le DXF et le STEP ; côté trop petit pour la fente et le pont → `layout.tile_too_small` ; pont plus étroit que la nervure minimale → `layout.bridge_thin` ; fentes trop larges sous le canal Taille retirées → `layout.slots_too_wide` ; solveur sur la largeur ou le côté (ADR-0017) | v1.2 | fait |
| LAY-20 | **Le long du contour** (*Ajout*) : rangées parallèles au contour de la zone utile (plaque moins la marge ∩ zone perforée), par décalages successifs vers l'intérieur (érosion exacte : rangée k à retrait + k × pas du contour, coins rentrants arrondis comme un décalage d'outil), y compris un contour libre importé ; pas entre rangées, espacement le long d'une rangée (base du canal Espacement), retrait de la première rangée (absent : un demi-pas, des perforations entières tiennent dans la zone), nombre maximal de rangées (0 : jusqu'au remplissage), quinconce (une rangée sur deux décalée d'un demi-espacement), orientation selon la rangée ; perforations réparties régulièrement sur chaque rangée fermée, depuis le point le plus proche du milieu du bas de la zone ; une rangée qui se scinde donne une rangée par boucle ; option **Contourner les éléments de plaque** (trous de fixation et zones réservées, avec leur garde) ; une perforation n'est pas posée à moins de 0,6 × min(espacement, pas) d'une autre (coins aigus, fond étroit) : info `layout.rows_crowded` ; canaux Taille, Angle et Forme ; pas lié à la taille (LAY-16 : pas des rangées « entre », espacement « le long ») ; pas ou espacement ≤ 0, retrait < 0 → erreur ; solveur sur l'espacement (le pas suit) (ADR-0018) | v1.2 | fait |

## Contrôleurs et canaux (FLD)

Quatre canaux : **Taille**, **Espacement**, **Angle**, **Forme**. Un contrôleur a une géométrie et, pour chaque canal où il agit, une portée et une valeur cible (ADR-0004).

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| FLD-01 | Contrôleur Point (dégradé radial) | v0.1 | fait |
| FLD-02 | Contrôleur Ligne (dégradé le long d'un segment) | v0.1 | fait |
| FLD-03 | Canal Taille | v0.1 | fait |
| FLD-04 | Canal Angle | v0.1 | fait |
| FLD-05 | Bord net (seuil franc au lieu d'un dégradé) | v0.1 | fait |
| FLD-06 | Synchronisation : un même contrôleur sur plusieurs canaux ; v1.4 : il pilote aussi les calques de gravure qui suivent ses canaux (ENG-20) | v0.1, v1.4 | fait |
| FLD-07 | Canal Espacement (densité) | v0.2 | fait |
| FLD-08 | Courbe / polyligne ouverte ou fermée, congés aux nœuds | v0.2 | fait |
| FLD-09 | Conversion d'un tracé fermé en cercle, ellipse, polygone régulier ; saisie aux cotes (inspecteur) | v0.2 | fait |
| FLD-10 | Image (halftone) sur n'importe quel canal, inverser, contraste. v1.3 : **niveaux** (noir et blanc de référence, 0 à 255), **gamma**, **seuil** (0 : désactivé, sinon deux valeurs du canal seulement), appliqués dans cet ordre avant l'inversion et le contraste ; mode **Contours** (force des contours : flou léger, gradient de Sobel, normalisée, étendue sur une épaisseur en mm ; calculée une fois par calcul) sur n'importe quel canal, par exemple le canal Forme pour changer la forme des trous le long du contour d'un logo ([exemple](exemples/logo-contour.md)) ; aperçu de l'image traitée quand le contrôleur est sélectionné ; réglages au neutre : géométrie identique au micron ; valeurs hors domaine → erreur, réglages sur un autre contrôleur → avertissement (ADR-0006) | v0.2, v1.3 | fait |
| FLD-11 | Unifier la portée / la valeur cible d'un canal | v0.2 | fait |
| FLD-12 | Remplir l'intérieur d'une courbe fermée | v0.2 | fait |
| FLD-13 | Côté unique, extension infinie des extrémités | v0.2 | fait |
| FLD-14 | Disparition aléatoire (*cull*) : centre, bord ou uniforme, graine | v0.2 | fait |
| FLD-15 | Angle symétrique, angle par paliers | v0.2 | fait |
| FLD-16 | Canal Forme (morphing) | v0.6 | fait |
| FLD-17 | Contrôleur Bruit : bruit de gradient fractal sur toute la plaque, sans portée, sur tous les canaux ; échelle, octaves (1 à 6), contraste, inverser, graine, décalage ; seuil, paliers, angle symétrique, disparition ; aperçu en niveaux de gris du contrôleur sélectionné | v1.1 | fait |
| FLD-18 | Répétition d'une influence (point, ligne, courbe, cercle, ellipse, polygone) : période, onde (sinus, triangle, créneau, dent de scie), phase, « partout » (sans atténuation) ; ondes concentriques, bandes parallèles ou qui suivent une courbe ; crêtes en pointillés autour du contrôleur sélectionné | v1.1 | fait |

## Formes (SHP)

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| SHP-01 | Cercle, rectangle à coins arrondis, polygone régulier, étoile, fente | v0.1 | fait |
| SHP-02 | Taille de référence (diamètre, largeur, hauteur) suivie par le canal Taille | v0.1 | fait |
| SHP-03 | Éditeur de formes (atelier) : nœuds, Bézier, primitives cotées, congés non destructifs | v0.6 | fait |
| SHP-04 | Import SVG / DXF d'une forme | v0.6 | fait |
| SHP-05 | Symétrie miroir et radiale (2 à 12 axes), soudure sur l'axe | v0.6 | fait |
| SHP-06 | Calques et rôles booléens (union, soustraction) ; réponse au gradient par calque, pivot | v0.6 | fait |
| SHP-07 | Morphing vers une primitive, morphing personnalisé départ ↔ cible | v0.6 | fait |
| SHP-08 | Dispersion trou par trou après les canaux : taille (± %), angle (± degrés), position (± mm), graine ; trous trop petits retirés et comptés | v1.1 | fait |
| SHP-09 | Anneau à ponts : diamètre, largeur de l'anneau, 2 à 12 ponts (mm, à l'endroit le plus étroit) ; arcs à bouts ronds exacts, un par perforation ; pont plus étroit que la nervure mini signalé ; ni forme ni cible du canal Forme | v1.1 | fait |
| SHP-10 | Losange (proportions, congé) et croix (largeur des bras, congé des coins extérieurs, coins rentrants vifs), contours exacts | v1.1 | fait |
| SHP-11 | Chevron : ouverture, épaisseur, congé des coins extérieurs ; dos coupé droit, contour exact | v1.1 | fait |
| SHP-12 | Ellipse (proportions) en arcs tangents à 0,002 mm de l'ellipse vraie, et feuille (amande : deux arcs, pointes arrondies au rayon voulu), contours exacts | v1.1 | fait |

## Contour et bords (BND)

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| BND-01 | Plaque rectangulaire (coins arrondis) ou ronde, marge | v0.1 | fait |
| BND-02 | Bords : par le centre, trous entiers | v0.1 | fait |
| BND-03 | Bords : découpe au contour (booléens 2D) | v0.3 | fait |
| BND-04 | Ellipse ; contour importé ou dessiné | v0.3 | fait |
| BND-05 | *Ajout* : trous de fixation et zones réservées | v0.3 | fait |
| BND-06 | *Ajout* : gabarits de grilles de ventilateur standard | v0.3 | fait |

## Mesures et fabrication (FAB)

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| FAB-01 | Nombre de trous, taux d'ouverture, tailles min / max | v0.1 | fait |
| FAB-02 | *Ajout* : nervure minimale mesurée et seuil d'alerte | v0.1 | fait |
| FAB-03 | *Ajout* : trous trop petits supprimés et comptés (jamais en silence) | v0.1 | fait |
| FAB-04 | Chevauchements détectés et signalés | v0.1 | fait |
| FAB-05 | Taux d'ouverture exact (booléens) avec chevauchements et découpe | v0.3 | fait |
| FAB-06 | Solveur de taux d'ouverture cible (dichotomie) ; nervure ou pas du maillage (v1.1) ; facteur ou écart du pas lié à la taille (LAY-16, v1.1) ; taux visé du labyrinthe de Turing, sans relancer la simulation (LAY-17, v1.2) ; refusé sur une plaque sans perforation (ENG-26, v1.4) | v0.7 | fait |

## Exports et fichiers (EXP)

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| EXP-01 | SVG en mm, couleurs de découpe, projet embarqué (rouvrable) | v0.1 | fait |
| EXP-02 | DXF R12 en mm, calques `CUT_INNER` / `CUT_OUTER`, cercles exacts ; v1.4 : calque `ENGRAVE` en premier s'il y a une gravure (ENG-07) | v0.1, v1.4 | fait |
| EXP-03 | Projet `.fabvents.json` ; ouverture d'un projet ou d'un SVG FabVents | v0.1 | fait |
| EXP-04 | Reprise automatique du dernier projet | v0.1 | fait |
| EXP-05 | PNG haute résolution, fond transparent | v0.3 | fait |
| EXP-06 | STEP : plaque B-Rep, cercles analytiques | v0.4 | fait |
| EXP-07 | STEP : découpage en dalles (ZIP ou assemblage) | v0.4 | fait |
| EXP-08 | STEP : angle de dépouille avec validation | v0.4 | fait |
| EXP-09 | DXF : arcs exacts (*bulge*), simplification RDP (découpes et congés, tous les exports) | v0.4 | fait |
| EXP-10 | Préréglages : bibliothèque locale, adaptation aux proportions (le mode de pas et ses valeurs sont gardés, v1.1) | v0.7 | fait |
| EXP-11 | Wrap : projection sur une face 3D courbe | — | hors périmètre |
| EXP-12 | Galerie de motifs intégrée (Fichier → Galerie…) : quinze motifs définis dans le moteur (nid d'abeille, persiennes, grille d'enceinte, Fibonacci, coquille, vagues de fentes, triangles alternés, vannerie, vagues, labyrinthe, empreinte, feuille, Truchet, bois, tourbillon), vignettes calculées par le moteur, appliqués à la plaque en cours adaptés à sa zone utile (contour, éléments de plaque et fabrication gardés, une étape d'annulation) ; `fabvents template --list` et `template <motif> [--on projet]`, outil MCP `fabvents_gallery` (ADR-0020) | v1.3 | fait |

## Gravure (ENG)

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| ENG-01 | **Couche de gravure** (*Ajout*) : liste de calques (`engraving.layers`), chacun avec son générateur, ses réglages, son masque, sa visibilité, sa garde et son épaisseur d'outil ; ordre modifiable (ordre de gravure), dupliquer, supprimer, masquer (un calque masqué n'est ni dessiné, ni exporté, ni mesuré) ; champ absent du fichier quand la gravure est vide (format 6 inchangé) ; étage du pipeline après la découpe, en cache par calque : un changement de gravure ne recalcule pas les perforations ; déterministe (ADR-0021) | v1.4 | fait |
| ENG-02 | Générateur **Vagues** : y = k·d + A·sin(2πx / λ + k·α) dans le repère tourné de l'angle autour du centre du masque (ou du centre choisi, ENG-15), couvrant la boîte du masque ; écart d, amplitude A, longueur d'onde λ, déphasage par ligne α, angle ; échantillonnage à la flèche de la tolérance ; écart ou longueur d'onde ≤ 0, amplitude < 0 → erreur ; trop de points (`engraving.too_dense`) → erreur du calque (ADR-0021) | v1.4 | fait |
| ENG-03 | **Masques** : zone utile (plaque moins la marge ∩ zone perforée), **cadran** (disque ou anneau : centre, rayon extérieur, rayon intérieur ; rayon intérieur ≥ extérieur → `engraving.dial_inverted`), **tracé fermé** dessiné sur le canevas (onglet Gravure, poignées du cadran et nœuds du tracé) ; toujours dans la plaque réduite de la marge ; calque sans trait → info `engraving.layer_empty` | v1.4 | fait |
| ENG-04 | **Évitement** : les traits s'arrêtent à la garde (mm, réglable par calque) des perforations (contours exacts des trous et des découpes), des trous de fixation et des zones réservées ; découpe de polylignes exacte (points de coupe sur les contours élargis, tracés à l'extérieur du contour exact) (ADR-0021) | v1.4 | fait |
| ENG-05 | **Simplification** des traits à une tolérance réglable (0,005 mm par défaut, Ramer-Douglas-Peucker), traits ouverts ou fermés ; **ordre de gravure** : plus proche voisin depuis le coin bas gauche de la plaque, sens alterné (un trait ouvert se prend par l'un ou l'autre bout, un trait fermé par son sommet le plus proche), calques dans l'ordre de la liste (ADR-0021) | v1.4 | fait |
| ENG-06 | **Mesures** : nombre de traits, longueur gravée, longueur à vide, temps estimé = (longueur + vide) / avance (mm/min saisie) ; dans l'inspecteur, la CLI (`info`) et le MCP (`fabvents_compute`) ; empreinte des traits séparée de celle des perforations | v1.4 | fait |
| ENG-07 | **Exports** : DXF calque `ENGRAVE` (couleur 7), entités écrites avant `CUT_INNER` et `CUT_OUTER` ; SVG groupe `engrave` (trait `#000000`, une épaisseur d'outil par calque) avant les découpes ; PNG avec les traits ; **gravure seule** en SVG et DXF (traceur) ; CLI `export … --engraving`, formats MCP `engrave_svg` et `engrave_dxf` ; STEP inchangé (ADR-0021) | v1.4 | fait |
| ENG-08 | Interface : section **6 Gravure** du panneau (liste des calques, réglages du calque choisi, masque en sélecteur pleine largeur, avance, tolérance sous « Avancé ») ; onglet **Gravure** du canevas (raccourci 7) pour les masques ; traits dessinés à leur épaisseur d'outil, couleur du jeton `--engrave-stroke` (thèmes sombre et clair) ; menu Exporter : « Gravure seule (SVG / DXF) » | v1.4 | fait |
| ENG-09 | Générateur **Rosette** : r = R₀ + k·d + A_k·sin(nθ + k·α) + A₂_k·sin(m(nθ + k·α)), cercles fermés autour du centre ; lobes n, rayon de départ R₀, écart d, amplitude A, déphasage α, **amortissement** vers le centre a (A_k = A·(1 − a + a·min(1, R/R_ext))), **seconde harmonique** (amplitude A₂, rang m) ; amplitude nulle → cercles concentriques espacés de d au micron (ADR-0022) | v1.4 | fait |
| ENG-10 | Générateurs **Grain d'orge** (deux ondes opposées R₀ + k·d ± A·sin(nθ + kα)), **Moiré** (familles de n et n + s lobes, symétrie s de 1 à 4, centre dégagé R₀) et **Rose des vents** (r = R₀ + k·d + A·|cos(n(θ − rotation))|^p : 2n pointes par tour, finesse p) (ADR-0022) | v1.4 | fait |
| ENG-11 | Générateur **Soleil** : N rayons du rayon de départ au bord du masque, **torsion** (rotation τ au bord, rayons en spirale), **ondulation** latérale (amplitude, longueur d'onde), rotation (ADR-0022) | v1.4 | fait |
| ENG-12 | Générateur **Spirales** : N bras d'Archimède (r = R₀ + pas·θ/360) ou logarithmiques (r = R₀·g^(θ/360)), option **nombre d'or** (rayon × φ à chaque quart de tour), modulation A·sin(mθ), bras **en sens contraire** en option, rotation (ADR-0022) | v1.4 | fait |
| ENG-13 | Générateur **Spirographe** : hypotrochoïde (roue dans l'anneau) ou épitrochoïde de rapport P / Q, stylo h, rayon extérieur, courbe fermée après Q / pgcd(P, Q) tours ; **copies** tournées et réduites ; roue pas plus petite que l'anneau d'une hypotrochoïde → `engraving.wheel_too_large` (ADR-0022) | v1.4 | fait |
| ENG-14 | Générateur rectiligne **Clous de Paris** : deux familles de droites d'écart d, en **carrés** (90°) ou en **losanges** d'angle réglable, rotation (ADR-0022) | v1.4 | fait |
| ENG-15 | **Centre du générateur** : centre du masque (cadran, ou milieu de la boîte du masque) ou **point choisi** (`center` du calque), déplaçable par sa poignée dans l'onglet Gravure du canevas ; pivot des générateurs rectilignes (ADR-0022) | v1.4 | fait |
| ENG-16 | **Préréglages** de gravure (vingt : médaillon grain d'orge, couronne des minutes, rosette des heures, rosace amortie, soleil, soleil tourbillon, soleil ondulé, spirale dorée, tournesol, spirale d'Archimède, spirale ondulée, spirographe 10:3, couronne épicycloïdale, clous de Paris, tapisserie, losanges, moirés à 2, 3 et 4 symétries, rose des vents), appliqués au calque choisi et **adaptés à son masque** (rayon de départ au bord intérieur, rayon utile, écarts selon la largeur de la bande) ; changer de générateur reprend ses réglages de départ adaptés ; textes FR / EN ; CLI `fabvents engrave`, MCP `fabvents_engraving` (ADR-0022) | v1.4 | fait |
| ENG-17 | Bouton **Au hasard** : réglages plausibles tirés pour le masque du calque, **graine affichée** et saisissable ; même graine et même masque → mêmes réglages et même géométrie (CLI `--random`, MCP `seed`) (ADR-0022) | v1.4 | fait |
| ENG-18 | Avertissement **`engraving.strokes_too_close`** : deux traits voisins d'un calque à moins de l'épaisseur d'outil, avec la plus petite distance mesurée (traits qui se croisent dans le masque et bouts coupés exclus ; grille de répartition) ; rien n'est corrigé ; changer l'épaisseur ne refait que la mesure (ADR-0022) | v1.4 | fait |
| ENG-19 | **Déterminisme natif / WebAssembly** : toute la trigonométrie des générateurs (et des dispositions Turing, lignes fluides, nervures) passe par le module `trig` (polynômes, exponentielle et logarithme sans bibliothèque mathématique) : même empreinte de gravure en natif et en WebAssembly (ADR-0022) | v1.4 | fait |
| ENG-20 | **Gravure suivie par les contrôleurs** : chaque calque choisit canal par canal (`follow`) de suivre les contrôleurs du projet (point, ligne, courbe, cercle, ellipse, polygone, image, bruit ; mélange ADR-0004, options ADR-0006) — Taille → **amplitude** (mm), Espacement → **écart** (mm), Angle → **déphasage** (degrés), Forme → **mélange** avec un second générateur ; mêmes contrôleurs et mêmes cibles que les perforations (FLD-06) ; par défaut, ne suit rien : traits identiques à R-033 / R-034 (empreintes figées) ; canal que le générateur ne suit pas → avertissement `engraving.follow_ignored` (ADR-0023) | v1.4 | fait |
| ENG-21 | **Écart variable ordonné** : lignes et anneaux modulés sur une grille de colonnes commune, écart intégré le long de la normale ; deux traits voisins d'une famille ne se croisent jamais : l'ondulation des paires qui se croiseraient est bornée et comptée (avertissement `engraving.amplitude_bounded`) ; écart piloté ≤ 0 → erreur `engraving.spacing_not_positive` (ADR-0023) | v1.4 | fait |
| ENG-22 | **Morphing de traits** (canal Forme) : second générateur (`blend`) de même nature — lignes (vagues, clous de Paris) ou anneaux (rosette, grain d'orge, moiré, rose des vents) —, ondulations mélangées au même trait et au même point ; écart, angle et centre du calque ; second générateur absent → `engraving.blend_missing`, d'une autre nature → `engraving.blend_incompatible` (ADR-0023) | v1.4 | fait |
| ENG-23 | Soleil, spirales et spirographe : amplitude (spirographe : distance du stylo) et déphasage suivis par les contrôleurs, sans écart ni mélange (ADR-0023) | v1.4 | fait |
| ENG-24 | Préréglage **Portrait guilloché** : vagues serrées d'amplitude de base nulle qui suivent la Taille d'une image (cible 0,42 écart, contraste 1,5) ; en tête du menu des préréglages, il fait choisir une image s'il n'y en a pas (une étape d'annulation) ; CLI `engrave --portrait [image]`, MCP `fabvents_engraving` `portrait` (ADR-0023) | v1.4 | fait |
| ENG-25 | Interface : « Suivre les contrôleurs » (cases à cocher indépendantes Amplitude, Écart, Phase, Mélange depuis la v1.5, R-040 ; canaux impossibles grisés avec leur raison ; rappel quand aucun contrôleur n'agit sur un canal suivi), second générateur et ses réglages d'ondulation ; l'inspecteur signale qu'un contrôleur (ou un canal) agit aussi sur la gravure ; textes FR / EN (ADR-0023) | v1.4 | fait |
| ENG-26 | **Plaque sans perforation** (R-038) : case **Perforer** en tête de la section Disposition (champ `perforate` du projet, absent quand il est vrai) ; décochée, aucune perforation (ni germe ni trou), disposition, forme et bords gardés tels quels, grisés et ni calculés ni contrôlés (aucun message, pas même « aucune perforation »), sections Forme et Bords repliées ; recocher rend la géométrie au micron ; gravure inchangée (masque zone utile = plaque moins la marge ∩ zone perforée) ; exports SVG / DXF avec gravure, contour et trous de fixation, STEP plaque pleine ; solveur refusé (`solve.no_perforation`, note dans l'interface) ; barre d'état « 0 perforation · gravure seule » ; galerie et préréglages recochent Perforer ; CLI et MCP par le JSON du projet (guide MCP) | v1.4 | fait |

## Canevas et ergonomie (UX)

| Id | Fonction | Jalon | État |
| --- | --- | --- | --- |
| UX-01 | Zoom molette centré sur le curseur, déplacement, cadrage | v0.1 | fait |
| UX-02 | Poignées déplaçables, création de points / lignes, suppression | v0.1 | fait |
| UX-03 | Annuler / rétablir | v0.1 | fait |
| UX-04 | Champs numériques : flèches (Maj × 10), glisser sur le libellé (Maj × 10, Alt ÷ 10) | v0.1 | fait |
| UX-05 | Calcul dans un Web Worker, l'interface ne se fige jamais ; « Calcul… » dans la barre d'état au-delà de 250 ms (v1.2) | v0.1 | fait |
| UX-06 | FR / EN, mm / pouces, thème sombre / clair / système | v0.1 | fait |
| UX-07 | Outil Règle | v0.2 | fait |
| UX-08 | Redimensionnement proportionnel du motif | v0.2 | fait |
| UX-09 | Calcul différé au relâchement pour les très grands motifs | v0.2 | fait |
| UX-10 | Application de bureau (Tauri) | v0.7 | fait |
| UX-11 | CLI et serveur MCP | v0.7 | fait |
| UX-13 | **Contrastes et cibles AA** (R-039) : texte atténué `#8c8c8c` en thème sombre (4,67:1 sur les panneaux), bouton principal sur `--accent-strong` (`#2b74c9`, texte blanc 4,73:1 ; survol et pression plus sombres), bords des champs, sélecteurs et rails sur `--border-control` (≥ 3:1 dans les deux thèmes, séparateurs inchangés), cibles de 24 × 24 px au moins dans la barre d'application (Plan / En situation, mm / pouces, FR / EN, thème) et les panneaux (segments, libellés des cases à cocher), numéros de section à 10,5 px ; rapports vérifiés par `npm test` (`contrast.ts` lit `app.css`) | v1.5 | fait |
| UX-14 | **Retouches de l'audit** (R-040) : sélecteurs à quatre options aux libellés longs en grille 2 × 2 (Alternance, cellule du Maillage, onde de la répétition), sans troncature à 1100 px ; l'aide d'un onglet vide n'est plus que dans l'inspecteur (plus de texte répété sur le canevas) ; aide de l'onglet Gravure selon l'état (aucun calque, aucun masque à modifier, masque modifiable) ; En situation à vide : un seul « Choisir une photo… » ; encart du projet sans nom sans le libellé « Projet » répété ; « Suivre les contrôleurs » en cases à cocher ; « Enregistrer le motif » désactivé sans nom ; pied de l'atelier de formes (« Modifications appliquées en direct ; ⌘Z pour revenir », Fermer) ; en erreur, la dernière plaque calculée reste en fantôme sous les contrôleurs (sans plaque du tout, pas de portée) | v1.5 | fait |
| UX-15 | **Saisie non bridée** (R-041) : une valeur tapée hors bornes part telle quelle au moteur, qui la signale (champ souligné, message qui cite la valeur tapée dans son unité : « Largeur de la plaque : −20 mm n'est pas accepté… ») ; flèches et défilement du libellé restent bornés ; texte illisible, compte négatif et réglage hors moteur hors bornes refusés dans le champ avec un message ; compte non entier arrondi et l'arrondi affiché ; bornes d'interface recensées : validations ajoutées au moteur (cible du canal Taille d'un labyrinthe ≤ 100 %, curseurs de script hors bornes en erreur au lieu d'être bornés en silence, valeur des congés négatifs dans le message), les autres sont des bornes de geste ; plus de panique du moteur sur une plaque de taille négative | v1.5 | fait |
| UX-16 | **Clavier et lecteur d'écran** (R-042) : une tabulation par groupe (segmentés, grilles de formes, matières, calques, outils, onglets), flèches dedans, Entrée / Espace pour choisir ; F6 / Maj + F6 entre barre d'application, panneau Motif, barre d'outils, canevas et inspecteur ; lien « Aller au canevas » au premier Tab ; Tab dans le canevas d'un élément de l'onglet à l'autre, focus visible ; zone principale `main`, titres de section `h2` ; messages du moteur annoncés (`aria-live`, erreur bloquante en `assertive`) ; aide complétée | v1.5 | fait |
| UX-17 | **Panneau Motif plus court** (R-043) : divulgation progressive, le contenu par défaut tient en 1 076 px sur le projet d'exemple (1 599 px avant) ; « ▸ Variations » (alternance, ondulation de la grille), « ▸ Mode de pas » (replié en pas libre, ouvert d'office sinon), « ▸ Zone perforée » et « ▸ Export STEP » (dépouille, dalles) repliés ; un repli non neutre montre un résumé (« Variations : damier, ondulation », « Export STEP : dépouille 2°, 2 × 1 dalles »), « ▸ Avancé » et « ▸ Dispersion » aussi ; état de chaque repli mémorisé par poste ; grille des formes cibles seulement si le canal Forme est piloté ou une cible choisie, sinon une ligne « Morphing » qui ouvre l'onglet Forme (outil Point) ; Gravure sans calque repliée d'office (+ dans l'en-tête) ; case Perforer dans l'en-tête de Disposition ; « Importer un contour… » avec le contour Libre (qui ouvre le choix du fichier quand aucun contour n'est importé) | v1.5 | fait |
| UX-12 | Aperçu en situation sur photo : plaque posée en perspective par ses quatre coins (JPEG, PNG), matière (couleur unie, bois clair ou foncé, acier, acrylique blanc ou noir), fond à travers les perforations (photo, couleur, rétroéclairage réglable), mise à jour en direct, export PNG à la résolution de la photo ; photo et placement repris au lancement, hors du fichier de projet (ADR-0019) | v1.3 | fait |

## Pistes techniques de la recherche : retenues et écartées

| Piste | Décision | Raison |
| --- | --- | --- |
| Interface `egui` | Écartée | Même écosystème que FabSpeed : Svelte 5 et jetons partagés (ADR-0001). |
| Moteur dans le processus de l'interface | Retenue, via WebAssembly + Web Worker | Pas de serveur, poignées fluides, version web statique possible (ADR-0002). |
| `rayon` | Écartée pour l'instant | Pas de threads en WebAssembly sans configuration spéciale ; mono-thread suffisant à ce jour. |
| Invalidation par étages (germes → instances → mesures) | Retenue | Cache par égalité des sous-configurations dans `Pipeline`, sans drapeaux à gérer côté interface. |
| Atténuation *smoothstep* | Retenue | Continue, sans palier visible. |
| Mélange `Max` / `Add` / `Multiply` des contrôleurs | Remplacée | Mélange pondéré vers la valeur cible (ADR-0004) : pas de dépassement, valeur de base loin des contrôleurs. |
| PRNG à graine | Retenue (SplitMix64) | Motifs reproductibles ; tirage par position pour la disparition aléatoire (une perforation garde son tirage). |
| Bridson à rayon variable | Retenue | Densité pilotée par le canal Espacement ; 25 000 germes en ~65 ms (natif). |
| `i_overlay` | Retenue (v0.3) | Booléens 2D en Rust pur, compilable en WebAssembly. |
| DXF AC1015 minimal | Remplacée par DXF R12 | Un AC1015 sans tables complètes ni identifiants est refusé par AutoCAD ; le R12 est lu partout (ADR-0003). |
| STEP `EXTRUDED_AREA_SOLID` | Écartée | Entité de géométrie constructive peu lue par les importeurs AP214 ; B-Rep explicite à la place (v0.4). |
| STEP via `truck` | Écartée (v0.4) | Générateur B-Rep maison (ADR-0008) : arcs, cônes et dalles exacts sans noyau NURBS, fichiers validés dans FreeCAD. |
| Wrap (OpenCascade, LSCM / ARAP) | Hors périmètre | Coût sans commune mesure avec le reste. |
| `rhai` pour les dispositions scriptées | Retenue (v0.7) | Bac à sable sans horloge ni modules, opérations bornées ; +1,5 Mo de WebAssembly (ADR-0011). |
| Aperçu PNG pour MCP (`tiny-skia`) | Retenue (v0.7) | Rendu sans fenêtre, dans la CLI seulement (le moteur reste léger). |
