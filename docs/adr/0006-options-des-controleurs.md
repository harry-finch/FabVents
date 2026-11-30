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

## Alternatives considered

- Options toutes sur l'influence : le même tracé pourrait être d'un côté pour la taille et des deux pour l'angle, au prix d'une interface plus lourde ; SolidVents attache ces options au tracé.
- Image stockée à part (fichier lié) : le projet ne serait plus autonome ; 40 Ko en base64 restent raisonnables.
- Disparition tirée par numéro de perforation : le tirage changerait dès qu'un trou apparaît ou disparaît ailleurs.
- Répétition sur le contrôleur (commune à ses canaux) : on perdrait des bandes de taille sous un dégradé d'angle continu ; sur l'influence, elle se règle canal par canal comme la portée.
- Crêtes calculées dans l'interface par décalage des tracés : il faudrait refaire en TypeScript la distance du moteur (prolongement, côté, congés) ; les lignes de niveau de la distance du moteur sont exactes par construction.

## Consequences

Le format passe en version 2, sans migration (champs nouveaux optionnels). La répétition (format 6) est un champ optionnel de plus : les projets existants se lisent et se réécrivent tels quels. Les projets avec images grossissent (jusqu'à ~90 Ko pour 256 × 256 px) et l'historique d'annulation garde des copies complètes.

## Validation

Tests `field` (côté, prolongement, remplissage, symétrie et paliers, image, disparition reproductible et proportionnelle ; répétition : crêtes et creux au millième, créneau à deux valeurs et transitions franches, portée comme enveloppe, côté et prolongement, créneau sur l'angle, crêtes de l'aperçu), `pipeline` (disparition dans un motif ; empreintes de la 1.0 inchangées), `validate` (géométries et options invalides, période nulle ou négative, répétition d'un bruit) ; essais dans le navigateur.
