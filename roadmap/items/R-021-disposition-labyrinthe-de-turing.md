---
id: R-021
titre: "Disposition Labyrinthe de Turing"
resume: "Labyrinthes, empreintes et bandes par réaction-diffusion, orientés et mis à l'échelle localement par les contrôleurs."
statut: specifiee
jalon: v1.2
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Proposer un motif organique qui n'existe nulle part ailleurs dans FabVents : des labyrinthes, des empreintes digitales et des bandes issus de la réaction-diffusion (motifs de Turing). Ce qui nous distinguerait : les contrôleurs orientent les rayures et règlent leur échelle par endroits, par exemple des bandes qui suivent une courbe ou s'enroulent autour d'un point. Inspiré de « Turing Maze » (HoleSnap Flow Scene).

## Inclus

- Nouvelle disposition **Labyrinthe de Turing** : une simulation de réaction-diffusion (type Gray-Scott) sur la zone utile, dont les contours deviennent les perforations. La disposition donne la forme des trous.
- Préréglages : **Labyrinthe**, **Empreinte** (bandes orientées), **Taches**, **Bandes**.
- Réglages : échelle (mm, largeur d'une bande, base du canal Espacement), taux d'ouverture visé (%, base du canal Taille), lissage des contours, graine.
- Canal **Angle** : orientation locale des rayures (diffusion anisotrope). Canal **Espacement** : échelle locale. Canal **Taille** : taux d'ouverture local.
- Changer le taux d'ouverture ou le lissage ne relance pas la simulation : la réponse est immédiate.
- Le solveur de taux d'ouverture (FAB-06) sait viser le taux du labyrinthe.
- Les îlots (matière isolée) sont comptés et signalés comme aujourd'hui.
- Calcul dans le worker (ADR-0002), avec une indication de progression ; l'interface reste réactive.
- Contours facettisés à 0,004 mm puis simplifiés (comme les formes dessinées) dans le DXF et le STEP.
- Projet : nouvelle disposition ; les projets existants se lisent tels quels.
- Documentation : ligne LAY dans FEATURES, nouvel ADR (simulation, déterminisme, coût), textes FR / EN.

## Hors périmètre

- Ponts automatiques pour relier les îlots : idée à part si le besoin se confirme à l'usage.
- Autres modèles de réaction-diffusion que Gray-Scott, réglage direct de ses coefficients (seuls les préréglages les exposent).
- Animation de la simulation.

## Dépendances

Aucune. Le contrôleur Bruit (R-015) et la répétition (R-016) enrichissent les possibilités sans être requis.

## Critères d'acceptation

- Même projet et même graine → même géométrie, en natif comme en WebAssembly (empreinte comparée, test).
- Taux d'ouverture visé 40 % → taux mesuré à ± 2 points sur une plaque de 200 × 150 mm (test sur les quatre préréglages).
- Préréglage Empreinte avec une ligne prolongée sur le canal Angle à 45° : l'orientation moyenne des bandes près de la ligne est à 45° ± 10° (test sur le tenseur de structure).
- Plaque de 200 × 150 mm à l'échelle 4 mm : calcul complet en moins de 3 s dans le navigateur sur la machine de l'utilisateur. Le changement du taux d'ouverture se voit en moins de 300 ms.
- Échelle ≤ 0 ou taux hors ]0, 100[ → erreur à code stable.
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer un labyrinthe et une empreinte orientée par une courbe, et juger le rendu.
- Mesurer le temps de calcul sur une grande plaque dans l'application de bureau.
- Découper une plaque labyrinthe et vérifier la tenue des nervures.
