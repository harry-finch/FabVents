---
id: R-033
titre: "Couche de gravure (traits guillochés)"
resume: "Nouvelle couche de traits gravés sur la plaque, avec masque en cadran, évitement des perforations, exports DXF / SVG / PNG ordonnés et temps de gravure estimé ; premier générateur : Vagues."
statut: specifiee
jalon: v1.4
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Décorer une plaque par gravure, et plus seulement par découpe : des familles de traits fins, façon guilloché, suivis par une fraise en V, un laser en gravure vectorielle ou le stylo d'un traceur. FabVents devient un outil de décor de plaque : cadran gravé, façade d'enceinte, plaque de ventilation décorée. Cet élément pose la notion de gravure, avec un premier générateur ; les autres arrivent avec R-034. Inspiré de Guilloché Atelier (guillochegenerator.com).

## Inclus

- **Couche de gravure** de la plaque : une liste de calques de gravure, chacun avec son générateur, ses réglages, son masque et sa visibilité. Ordre des calques modifiable ; un calque se duplique et se supprime.
- Nouvel onglet **Gravure** dans le panneau, avec son raccourci clavier, à la suite des onglets existants.
- **Masque** d'un calque : zone utile de la plaque, **cadran** (disque ou anneau : centre, rayon extérieur, rayon intérieur), ou tracé fermé dessiné sur le canevas.
- Les traits **évitent les perforations**, les trous de fixation et les zones réservées, avec une garde réglable (mm), et s'arrêtent à la marge.
- Premier générateur, **Vagues** : ondes rectilignes y = k·d + A·sin(2πx / λ + k·α). Réglages : écart entre lignes d, amplitude A, longueur d'onde λ, déphasage par ligne α, angle.
- Traits ouverts ou fermés, simplifiés à une tolérance réglable (0,005 mm par défaut), **ordonnés pour limiter les déplacements à vide** (sens alterné, plus proche voisin).
- Canevas : traits dessinés à leur épaisseur d'outil (réglable, 0,1 mm par défaut), couleur issue d'un jeton (à ajouter au design system s'il manque).
- **Exports** :
  - DXF : calque `ENGRAVE` (couleur 7), écrit avant `CUT_INNER` et `CUT_OUTER`.
  - SVG : groupe `engrave`, trait noir `#000000` (une couleur par opération dans LightBurn), placé avant les découpes.
  - PNG : traits rendus.
  - Un export « gravure seule » pour le traceur.
- **Mesures** : nombre de traits, longueur totale, longueur à vide, et temps estimé à partir d'une vitesse d'avance saisie (mm/min).
- La géométrie de gravure est calculée dans `fabvents-core`, de façon déterministe ; la CLI (`export`) et le serveur MCP la produisent aussi.
- Projet : nouveau champ `engraving` avec valeur par défaut vide ; version du format relevée, et les projets existants se lisent tels quels (test).
- Documentation : nouvelle famille ENG dans FEATURES, nouvel ADR (gravure : modèle, ordre d'export, couleurs), ARCHITECTURE, README, textes FR / EN.

## Hors périmètre

- Gravure dans le STEP (rainures en V ou à fond plat) : idée à part si le besoin se confirme.
- Génération de G-code ou de trajectoires de FAO : FabVents exporte des tracés, la FAO reste à l'outil de la machine.
- Remplissage raster (gravure laser en balayage) et niveaux de gris.
- Les autres générateurs (R-034), la modulation par les contrôleurs (R-035), les perforations le long des courbes (R-036).

## Dépendances

Aucune.

## Critères d'acceptation

- Vagues, écart 1 mm, amplitude 0 : traits droits espacés de 1 mm (± 0,001) (test).
- Aucun point de trait à moins de la garde d'une perforation, d'un trou de fixation ou d'une zone réservée, ni hors du masque (test sur une plaque perforée).
- Le DXF exporté contient le calque `ENGRAVE`, avec ses entités avant celles des calques de découpe (test sur l'ordre des entités). Le SVG contient le groupe `engrave` avant les découpes (test).
- L'ordre optimisé réduit la longueur à vide d'au moins 50 % par rapport à l'ordre de génération, sur la plaque d'exemple (test).
- Temps estimé = (longueur de trait + longueur à vide) / avance, au dixième de seconde (test).
- Un projet v1.3 se lit sans changement de géométrie (test de lecture de l'ancien format).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Graver des vagues sur une chute au laser ou à la fraise en V depuis le DXF, et vérifier l'ordre gravure puis découpe.
- Ouvrir le SVG dans LightBurn et vérifier que la gravure arrive sur son propre calque.
- Tracer une gravure seule au traceur, si vous en avez un.
