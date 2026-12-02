---
id: R-038
titre: "Plaque sans perforation (gravure seule)"
resume: "Une case Perforer dans la section Disposition : décochée, la plaque n'a plus de perforation et garde sa gravure, ses réglages de motif étant conservés."
statut: a-tester
jalon: v1.4
cree: 2026-12-01
maj: 2026-12-02
livree:
---
## But

Faire une plaque seulement gravée, sans perforation : cadran, plaque signalétique, décor. Aujourd'hui il faut ruser (zone perforée réduite à un point), ce qui réduit aussi la zone de gravure et laisse un message parasite.

## Inclus

- Case **Perforer** en tête de la section Disposition, cochée par défaut.
- Décochée : aucune perforation ; les réglages de disposition et de forme sont conservés mais grisés, et les sections Forme et Bords sont repliées ; recocher rend exactement le motif d'avant.
- La gravure n'en dépend pas : le masque « Zone utile » reste la plaque moins la marge, intersectée de la zone perforée.
- Exports : DXF et SVG avec la gravure, le contour de la plaque et les trous de fixation ; STEP : plaque pleine avec ses trous de fixation ; « Gravure seule » inchangé.
- Mesures : aucune perforation, sans avertissement ni information « aucune perforation dans la zone » ; mesures de gravure inchangées. Le solveur de taux d'ouverture est désactivé, avec une note.
- Projet : un champ ajouté, absent quand les perforations sont actives (projets existants inchangés) ; CLI et MCP le lisent et l'écrivent (guide MCP).
- Documentation : FEATURES, README, textes FR / EN.

## Hors périmètre

- Désactiver une partie seulement des perforations (c'est le rôle de la zone perforée et des zones réservées).
- Désactiver la découpe du contour de la plaque (l'export « Gravure seule » le fait).

## Dépendances

- R-033 (couche de gravure, livrée).

## Critères d'acceptation

- Perforer décoché : 0 trou, aucun message de calcul lié aux perforations, gravure identique (empreinte de gravure égale) à celle obtenue avec les perforations actives quand le masque est un cadran hors des trous.
- Recocher : géométrie identique au micron à celle d'avant (empreinte).
- DXF : calque `ENGRAVE` et `CUT_OUTER` présents, aucune entité `CUT_INNER` hors trous de fixation ; STEP accepté (une plaque pleine, relue dans FreeCAD).
- Projets existants : empreintes de référence inchangées ; le champ n'est pas écrit quand les perforations sont actives.
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Faire une plaque seulement gravée (cadran guilloché) et l'exporter en DXF.
