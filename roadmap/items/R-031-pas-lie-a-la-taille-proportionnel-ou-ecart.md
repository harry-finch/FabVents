---
id: R-031
titre: "Pas lié à la taille (proportionnel ou écart constant)"
resume: "Le pas suit la taille des trous, en facteur ou avec une nervure constante, pour garder les proportions quand la taille change."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Garder les proportions d'un motif quand on change la taille des trous. Aujourd'hui le pas est en millimètres, indépendant de la taille : agrandir les trous fait se chevaucher la grille, et un dégradé de taille laisse des nervures inégales. Pour un maker, le réglage naturel est souvent « des trous de 5 mm avec 1,5 mm de matière entre eux ». Inspiré des réglages « Point spacing × d » et « Point gap » de MuralDXF.

## Inclus

- Choix du **mode de pas**, pour toutes les dispositions qui placent des formes (grille, hachures, aléatoire, spirale, anneaux, Fibonacci, chemin, Rayons R-018, Le long du contour R-024) :
  - **Libre** : en mm, comme aujourd'hui (par défaut).
  - **Proportionnel** : pas = facteur × taille.
  - **Écart constant** : pas = taille + écart (mm), donc une nervure constante.
- Grille et hachures : le pas suit la taille de base. Les dispositions qui suivent le canal Espacement prennent, en mode lié, l'espacement local de la taille locale ; un dégradé de taille écarte alors les trous de lui-même, à nervure constante en mode Écart. Le canal Espacement est inactif dans ces deux modes, et le panneau le montre.
- La taille de référence est le diamètre du cercle circonscrit à la forme, pour que l'écart soit une nervure réelle quelle que soit la forme. Pour une forme allongée (fente, rectangle), on règle le pas par axe en grille.
- Le solveur de taux d'ouverture (FAB-06) vise le facteur ou l'écart selon le mode. En mode Proportionnel, le taux ne dépend plus de la taille, et le panneau le dit.
- L'adaptation des préréglages (EXP-10) conserve le mode et ses valeurs.
- Facteur ≤ 0 ou écart < 0 → erreur à code stable.
- Projet : champ de mode avec valeur par défaut Libre ; les projets existants restent identiques.
- Documentation : FEATURES (nouvelle ligne LAY), ADR court sur la taille de référence, textes FR / EN.

## Hors périmètre

- Voronoï, lignes fluides, maillage et générateurs de la v1.2, qui règlent déjà leur nervure.
- Écart mesuré sur le contour réel de formes dessinées non convexes : le cercle circonscrit sert de référence.

## Dépendances

Aucune. R-018 et R-024 reprennent l'option s'ils sont développés après.

## Critères d'acceptation

- Grille hexagonale de cercles, écart constant 1,5 mm, taille de 3 à 8 mm : la nervure minimale mesurée vaut 1,5 mm (± 0,001) pour chaque taille (test).
- Aléatoire, écart constant 1,5 mm, un contrôleur Point qui fait passer la taille de 3 à 8 mm : nervure minimale ≥ 1,5 mm partout (test).
- Proportionnel 1,5 × : taux d'ouverture identique (± 0,1 point) pour des tailles de 4 et 8 mm (test).
- Mode Libre : géométrie identique à la v1.0 (non-régression).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Régler une grille en écart constant, faire varier la taille et vérifier que la nervure reste celle demandée.
