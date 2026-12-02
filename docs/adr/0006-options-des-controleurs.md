# ADR-0006 : Options des contrôleurs

Status: Accepted
Date: 2026-10-23

## Context

La v0.2 ajoute aux contrôleurs les options de SolidVents : côté unique, prolongement à l'infini, remplissage d'un tracé fermé, image (inversion, contraste), angle symétrique et par paliers, disparition aléatoire, unification des portées et des cibles. Certaines options concernent la géométrie (le même tracé sur tous les canaux), d'autres un seul canal.

## Decision

- **Sur le contrôleur** (communes à ses canaux) : `side` (deux côtés, gauche, droite — ligne et courbe ouverte), `extend` (premier et dernier segments prolongés), `fill` (tracé fermé : distance nulle à l'intérieur). Champs omis quand ils valent leur défaut.
- **Sur l'influence** (propres à un canal) : `invert` et `contrast` (image), `symmetric` et `step` (angle), `cull` (taille : part, répartition centre / bord / uniforme, graine).
- **Image** : une géométrie comme les autres (`at`, `width`, `height`, `raster` en base64), poids = obscurité contrastée, sans portée ; le seuil franc devient un seuil à 50 %.
- **Symétrie** : la cible devient `base ± (cible − base)` selon le côté (droite / gauche d'un point, gauche / droite d'un tracé ouvert, intérieur / extérieur d'un tracé fermé).
- **Paliers** : la valeur finale est arrondie au plus petit pas des contrôleurs qui agissent au point.
- **Disparition** : tirage `[0, 1)` attaché à la position (au micromètre) et à la graine ; probabilité `part × proximité` (centre), `part × (1 − proximité)` (bord) ou `part` (uniforme), proximité linéaire `1 − d / portée`.
- **Unifier** est une action de l'interface (copie de la valeur), pas un état du projet.

### Répétition (v1.1, R-016)

- **Sur l'influence** : `repeat` = `{ period, wave, phase, everywhere }` (champ omis sans répétition ; `wave` sinus, `phase` 0, `everywhere` faux omis aussi). Une influence de taille peut se répéter et celle d'angle du même contrôleur non.
- **Poids** : `onde(u) × atténuation`, `u = d / période + phase / 360°`, `d` la distance habituelle (côté unique, prolongement, intérieur rempli compris). L'onde vaut 1 sur ses crêtes (`u` entier) et 0 dans ses creux : sinus `½ + ½ cos 2πu`, triangle `|1 − 2·frac(u)|`, créneau à 50 % centré sur la crête (transitions à `u = ¼` et `¾`), dent de scie `1 − frac(u)`. L'atténuation est celle d'aujourd'hui (smoothstep, ou seuil franc : ondes pleines dans la portée) ; `everywhere` la supprime et la portée n'est plus contrôlée.
- La symétrie, les paliers et le mélange des contrôleurs restent inchangés (ils s'appliquent au poids). La disparition aléatoire prend le poids comme proximité : elle suit les bandes.
- **Image, bruit** : pas de distance, rien à répéter ; une répétition présente est ignorée avec l'avertissement `controller.repeat_ignored`. Période ≤ 0 : erreur `value.must_be_positive` (champ `controllers.N.canal.repeat.period`).
- **Aperçu** : le moteur trace les crêtes (`field::crests`, carrés marchants sur la distance échantillonnée, polylignes reliées) ; le canevas les dessine en pointillés fins `[2, 3]` au jeton `--ctrl-reach`, autour du contrôleur sélectionné.

### Réglages de l'image et mode Contours (v1.3, R-027)

- **Sur l'influence** (propres à un canal, comme `invert` et `contrast`) : `black`, `white` (niveaux de référence 0 à 255, défaut 0 et 255), `gamma` (> 0, défaut 1), `threshold` (0 à 255, 0 = désactivé), `edges` = `{ width }` (mode Contours, épaisseur en mm ≥ 0). Champs omis à leur valeur neutre. Ils ne valent que pour une image : sur un autre contrôleur, avertissement `controller.image_options_ignored` ; hors domaine, erreur `value.out_of_range` (niveaux, seuil), `value.must_be_positive` (gamma), `value.must_be_non_negative` (épaisseur), `controller.levels_inverted` (noir ≥ blanc).
- **Ordre**, luminance `l ∈ [0, 1]` lue par interpolation bilinéaire :
  1. niveaux : `l ← clamp((l − noir) / (blanc − noir), 0, 1)` ;
  2. gamma : `l ← l^(1/γ)` (plus grand éclaircit les tons moyens, comme dans les logiciels de retouche) ;
  3. seuil : `l ← 1` si `255·l ≥ seuil`, sinon `0` ;
  4. puis, comme avant : obscurité `1 − l` (ou `l` inversé), contraste autour de ½, seuil franc à ½.
  Le seuil s'applique après l'interpolation : le canal ne prend que deux valeurs, sans gris aux transitions entre pixels.
- **Mode Contours** : le poids vient de la force des contours au lieu de l'obscurité. À la préparation du contrôleur (`field::Source`, une fois par calcul, pas à chaque trou ; une carte par réglage distinct de niveaux, gamma et épaisseur) : niveaux et gamma pixel par pixel, flou binomial 3 × 3, gradient de Sobel exprimé par mm (pixels non carrés compris), norme rapportée à son maximum (contour le plus fort = 1 ; image uniforme : 0 partout), puis étendue sur l'épaisseur : `max_q (g(q) − d(p, q) / (épaisseur / 2))`, distance de chanfrein 5 × 5 en deux passes. Un contour franc agit donc jusqu'à `épaisseur / 2` de part et d'autre, en décroissant ; un contour faible moins loin. La carte est ensuite lue par interpolation bilinéaire ; seuil, inversion (les aplats vers la cible), contraste et seuil franc s'y appliquent comme à la luminance. Le mode vaut pour tous les canaux : sur le canal Forme, les perforations changent de forme le long du contour d'un logo.
- **Non-régression** : au neutre, aucun calcul n'est fait (la luminance n'est pas recalculée par `0 / 1` ni par `l^1`) : géométrie identique au micron (deux projets d'image ajoutés au jeu de référence, empreintes prises avant R-027).
- **Aperçu** : `field::preview` sur le rectangle de l'image ; le canevas montre l'image traitée du contrôleur sélectionné (jetons `--noise-low` → `--noise-high`) à la place de l'image brute.

## Alternatives considered

- Options toutes sur l'influence : le même tracé pourrait être d'un côté pour la taille et des deux pour l'angle, au prix d'une interface plus lourde ; SolidVents attache ces options au tracé.
- Image stockée à part (fichier lié) : le projet ne serait plus autonome ; 40 Ko en base64 restent raisonnables.
- Disparition tirée par numéro de perforation : le tirage changerait dès qu'un trou apparaît ou disparaît ailleurs.
- Répétition sur le contrôleur (commune à ses canaux) : on perdrait des bandes de taille sous un dégradé d'angle continu ; sur l'influence, elle se règle canal par canal comme la portée.
- Réglages de l'image sur la géométrie (communs aux canaux) : un même logo ne pourrait pas piloter la taille par sa luminance et la forme par ses contours ; sur l'influence, chaque canal a les siens, et la spécification les veut sur l'influence.
- Seuil avant l'interpolation (sur les pixels) : des gris réapparaîtraient entre deux pixels de part et d'autre du seuil, et le canal aurait plus de deux valeurs.
- Contours par dilatation sur un disque de rayon fixe : coût en `pixels × rayon²` (jusqu'à 512² × 50² opérations) ; le chanfrein en deux passes est linéaire et tient compte de la force du contour.
- Contours normalisés par un centile (et non le maximum) : plus robuste au bruit d'une photo, mais le contour le plus net d'un logo n'atteindrait plus exactement la cible ; à reconsidérer si les photos le demandent.
- Crêtes calculées dans l'interface par décalage des tracés : il faudrait refaire en TypeScript la distance du moteur (prolongement, côté, congés) ; les lignes de niveau de la distance du moteur sont exactes par construction.

## Consequences

Le format passe en version 2, sans migration (champs nouveaux optionnels). La répétition (format 6) est un champ optionnel de plus : les projets existants se lisent et se réécrivent tels quels. Les réglages de l'image (format 6, R-027) aussi : un projet v5 ou v6 sans eux se rend à l'identique. Le mode Contours coûte un calcul de carte par réglage et par calcul (quelques millisecondes pour 512 × 512 px). Les projets avec images grossissent (jusqu'à ~90 Ko pour 256 × 256 px) et l'historique d'annulation garde des copies complètes.

## Validation

Tests `field` (côté, prolongement, remplissage, symétrie et paliers, image, disparition reproductible et proportionnelle ; répétition : crêtes et creux au millième, créneau à deux valeurs et transitions franches, portée comme enveloppe, côté et prolongement, créneau sur l'angle, crêtes de l'aperçu), `pipeline` (disparition dans un motif ; empreintes de la 1.0 inchangées), `validate` (géométries et options invalides, période nulle ou négative, répétition d'un bruit) ; essais dans le navigateur. R-027 : `field` (niveaux et gamma, seuil à deux valeurs, contours d'un disque : maximum sur le cercle, nul au centre et au loin, épaisseur, inversion et seuil des contours), `pipeline::reference_set` (empreintes des images avant R-027, réglages écrits au neutre, seuil 128 : deux tailles sur la plaque, contours sur le canal Forme), `validate` (domaines, niveaux inversés, réglages ignorés sur un bruit), `project` (lecture d'un v5, champs omis au neutre, aller-retour), `fabvents-wasm` (aperçu de l'image traitée).

### Nom du contrôleur (v1.5, R-048)

- **Sur le contrôleur** : `name`, texte facultatif donné par l'utilisateur (« Centre ») ; absent, l'interface affiche « Type n » (« Point 1 »). Champ omis quand il est absent : un projet sans nom s'écrit comme avant, au caractère près (format inchangé, version 6). L'interface normalise la saisie (espaces de bord et répétés retirés ; vide = absent) ; le moteur n'en contrôle pas le contenu.
- **Sans effet sur le calcul** : `Pipeline::compute` retire les noms avant de former ses clés de cache ; renommer ne recalcule aucun étage et la géométrie reste identique au micron (empreintes figées inchangées).
- La gravure n'est pas un canal du contrôleur : un calque suit les canaux des contrôleurs (`follow`, ADR-0023) ; l'inspecteur le dit dans la section du canal suivi plutôt que d'offrir un canal « Gravure ».
