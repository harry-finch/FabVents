---
id: R-040
titre: "Retouches d'interface relevées par l'audit"
resume: "Sélecteurs à 4 options en 2 × 2, doublons de texte retirés, aides exactes, bascules de gravure en cases à cocher, garde-fous et pied de l'atelier de formes."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Corriger les petits défauts relevés par l'audit qui gênent la lecture ou trompent l'utilisateur : troncatures, doublons de texte, contrôles à l'affordance trompeuse, action possible sans donnée.

## Inclus

- Sélecteurs à 4 options en grille 2 × 2 (option `grid` de `Segmented`) : Alternance de la grille, cellule du Maillage, et tout autre sélecteur à 4 options trouvé ; aucune troncature à 1100 px.
- Doublons supprimés :
  - l'aide en bas du canevas ne répète plus le texte de l'inspecteur (onglets Plaque et Gravure) : l'un des deux seulement ;
  - En situation à vide : un seul bouton « Choisir une photo… » (au centre) ;
  - pastille du projet : « Projet sans nom » sans le libellé « Projet » répété (le libellé reste pour les lecteurs d'écran).
- Aide de l'onglet Gravure exacte selon l'état : aucun calque, calques sans masque à dessiner, masque modifiable.
- « Suivre les contrôleurs » (gravure) : cases à cocher ou puces avec coche, clairement indépendantes, au lieu de boutons qui ressemblent à un sélecteur à choix unique.
- Préréglages : « Enregistrer le motif » désactivé tant que le nom est vide.
- Atelier de formes : pied de fenêtre avec un bouton Fermer et la mention « Modifications appliquées en direct ; ⌘Z pour revenir ».
- En erreur, la portée des contrôleurs n'est plus dessinée sans plaque (ou la plaque reste dessinée en fantôme) : canevas cohérent.

## Hors périmètre

- Les changements de structure (divulgation, navigation, mesures) : R-043 à R-045.

## Dépendances

Aucune.

## Critères d'acceptation

- Captures à 1100 × 800 et 1440 × 900, sombre et clair : aucune troncature dans les sélecteurs, aucun texte répété entre inspecteur et canevas.
- « Enregistrer le motif » est désactivé avec un nom vide, actif dès un caractère.
- Les bascules « Suivre les contrôleurs » ont le rôle `checkbox` (ou `switch`) et un état coché lisible sans la couleur.
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Parcourir l'application à 1100 px de large et signaler toute troncature ou doublon restant.
