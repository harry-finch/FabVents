---
id: R-022
titre: "Disposition Nervures de feuille"
resume: "Fentes ramifiées et effilées qui poussent depuis des racines, sans îlot par construction."
statut: specifiee
jalon: v1.2
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Proposer un motif décoratif en nervures de feuille : un réseau de fentes ramifiées et effilées qui pousse depuis une ou plusieurs racines. Comme une arborescence n'entoure aucune zone, elle ne crée aucun îlot, par construction. Inspiré de « Growth Network / Leaf Veins » (HoleSnap Flow Scene).

## Inclus

- Nouvelle disposition **Nervures** : arborescence calculée par colonisation de l'espace (attracteurs semés dans la zone utile, branches qui poussent vers eux), puis tracée en fentes effilées. La disposition donne la forme des trous.
- Racines : un point (déplaçable sur le canevas), plusieurs points, ou le bas de la zone utile.
- Réglages : couverture (densité des attracteurs), profondeur de ramification maximale, écart entre branches, largeur au tronc et largeur aux pointes (mm), lissage des branches, graine.
- Canal Taille : largeur locale. Canal Espacement : densité locale des branches. Canal Angle : direction de croissance privilégiée.
- Deux branches restent séparées d'au moins la nervure minimale de la fabrication ; une branche qui ne le pourrait pas s'arrête plus tôt.
- Les branches s'arrêtent avant la marge, les trous de fixation et les zones réservées (avec leur garde).
- Les fentes d'une même arborescence sont réunies en une seule découpe par racine ; contours facettisés puis simplifiés dans le DXF et le STEP.
- Projet : nouvelle disposition ; les projets existants se lisent tels quels.
- Documentation : ligne LAY dans FEATURES, ADR (algorithme, garanties), textes FR / EN.

## Hors périmètre

- Nervures en matière avec des trous entre elles (le complément d'une arborescence ne contient aucun trou fermé).
- Croissance animée, autres organismes (racines, coraux) que la feuille.

## Dépendances

Aucune.

## Critères d'acceptation

- Aucun îlot, sur 20 graines et trois réglages de couverture (test).
- Écart minimal entre deux branches ≥ nervure minimale (test).
- Largeur au tronc et largeur aux pointes respectées à 0,01 mm près (test).
- Même graine → même géométrie (test).
- Plaque de 200 × 150 mm, couverture par défaut : calcul en moins de 2 s dans le navigateur.
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer une feuille depuis une racine en bas de plaque et juger le rendu.
- Découper une plaque en nervures et vérifier sa rigidité.
