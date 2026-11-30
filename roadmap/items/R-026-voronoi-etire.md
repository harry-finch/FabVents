---
id: R-026
titre: "Voronoï étiré"
resume: "Cellules de Voronoï allongées dans une direction (bois, écorce), nervure exacte conservée."
statut: specifiee
jalon: v1.3
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Allonger les cellules de Voronoï dans une direction pour des rendus de bois, d'écorce ou de pierre fendue, au lieu de cellules toujours rondes. Inspiré du réglage « Stretch » d'« Organic Cells » (HoleSnap Flow Scene).

## Inclus

- Réglages **Étirement** (facteur de 1 à 5) et **Direction** (degrés) dans la disposition Voronoï.
- Les cellules sont calculées dans un espace étiré puis ramenées sur la plaque. La nervure et le congé restent exacts sur la plaque, et non étirés.
- Le canal Espacement continue de régler la densité, évaluée à la position réelle des germes.
- Facteur 1 : résultat identique au micron à celui d'aujourd'hui.
- Projet : champs avec valeurs par défaut ; les projets existants se lisent tels quels.
- Documentation : FEATURES (LAY-10) et ADR-0009 complétés, textes FR / EN.

## Hors périmètre

- Direction d'étirement variable par endroits (pilotée par le canal Angle) : idée à part si le besoin se confirme.

## Dépendances

Aucune.

## Critères d'acceptation

- Facteur 3, direction 0° : rapport moyen longueur / largeur des cellules entre 2,5 et 3,5 (test sur 200 cellules).
- Nervure minimale mesurée = nervure demandée à 0,001 mm près, avec un étirement (test).
- Facteur 1 : géométrie identique à la v1.0 (non-régression).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer un Voronoï étiré façon bois et juger le rendu.
