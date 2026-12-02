---
id: R-039
titre: "Contrastes et cibles conformes (AA)"
resume: "Texte atténué et bouton principal au contraste AA en thème sombre, bords de champs visibles, cibles d'au moins 24 px, jetons documentés dans le design system."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Rendre l'interface lisible et manipulable par tous, en thème sombre comme en clair. L'audit a mesuré deux contrastes sous le minimum AA en thème sombre (texte atténué 3,8:1, bouton principal 2,85:1), des bords de champs presque invisibles (1,5:1) et des cibles de 18 px dans la barre d'application.

## Inclus

- Thème sombre : `--text-muted` porté à `#8c8c8c` (4,67:1 sur les panneaux, 5,28:1 sur la barre) ; vérifier que la hiérarchie secondaire / atténué reste visible.
- Bouton principal (`btn primary`) en thème sombre : fond `#2b74c9` (texte blanc 4,73:1), survol et pression assortis ; l'accent `#4b9cf5` reste pour le focus, la sélection et les poignées du canevas. Nouveau jeton (ex. `--accent-strong`) défini dans les deux thèmes.
- Bords des champs et des sélecteurs : contraste d'au moins 3:1 avec leur fond dans les deux thèmes (WCAG 1.4.11), par le jeton de bord des contrôles, sans alourdir les séparateurs de panneaux.
- Barre d'application : sélecteurs Plan / En situation, mm / pouces, FR / EN et thème à 24 px de haut au moins ; segments des panneaux vérifiés à 24 px au moins.
- Numéros de section à 10,5 px (minimum du design system).
- Mise à jour de la skill fab-design-system (jetons.md, composants.md) avec les nouvelles valeurs, et des jetons `--noise-low`, `--noise-high`, `--engrave-stroke` qui n'y figurent pas encore.

## Hors périmètre

- Refonte de la palette ou de la couleur d'identité.
- Mode « contraste élevé » séparé.

## Dépendances

Aucune (les modifications en attente des skills de `.agents/` ont été commitées telles quelles, à la demande de l'utilisateur).

## Critères d'acceptation

- Calcul automatique (script ou test TypeScript) des contrastes des jetons de texte sur `--bg-panel`, `--bg-chrome` et `--bg-control` : tous ≥ 4,5:1 sauf `--text-disabled` ; texte du bouton principal ≥ 4,5:1 ; bords de contrôle ≥ 3:1 ; dans les deux thèmes.
- Toutes les cibles interactives de la barre d'application et des panneaux mesurent au moins 24 × 24 px (mesure dans la page, captures à 1440 et 1100 px).
- Aucune couleur en dur ajoutée dans les composants.
- `npm run check`, `npm test` et `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Comparer l'interface avant / après en thème sombre et juger la lisibilité et le rendu du bouton Exporter.
