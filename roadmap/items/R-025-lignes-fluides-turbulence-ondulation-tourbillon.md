---
id: R-025
titre: "Lignes fluides : turbulence, ondulation, tourbillon"
resume: "Turbulence, ondulation et direction autour d'un centre pour les lignes fluides, avec un semis qui comble les zones vides."
statut: specifiee
jalon: v1.3
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Rendre les lignes fluides plus vivantes et plus faciles à obtenir : de la turbulence, des ondulations, un tourbillon autour d'un point. En même temps, combler les zones vides que laisse le semis actuel sur une seule transverse. Inspiré des réglages « turbulence, wavelength, amplitude » et des préréglages de HoleSnap Flow Scene.

## Inclus

- **Turbulence** : amplitude (degrés), échelle (mm), graine. Le bruit de R-015 s'ajoute à la direction des lignes.
- **Ondulation** : amplitude (degrés) et longueur d'onde (mm), variation sinusoïdale de la direction le long de chaque ligne.
- **Direction autour d'un centre** : les lignes tournent autour d'un point déplaçable sur le canevas, avec une composante vers le centre réglable (degrés) pour une spirale.
- **Semis complet** : de nouvelles lignes partent des zones restées vides jusqu'à ce que l'écart du canal Espacement soit respecté partout. Cela lève le point ouvert de STATUS.md.
- Préréglages du panneau : **Eau calme**, **Balayage d'air**, **Tourbillon**. Ils ne changent que les réglages des lignes fluides.
- Projet : nouveaux champs avec valeurs par défaut ; un projet existant garde exactement ses lignes, le semis complet étant désactivé pour les anciens projets jusqu'à ce qu'on le coche.
- Documentation : FEATURES (LAY-11) et ADR-0009 complétés, STATUS.md mis à jour, textes FR / EN.

## Hors périmètre

- Champ de directions dessiné au pinceau.
- Lignes qui se croisent ou fusionnent.

## Dépendances

- R-015 (contrôleur Bruit, dont le moteur de bruit sert à la turbulence).

## Critères d'acceptation

- Semis complet sur une plaque en U : aucune zone de plus de deux écarts sans ligne (test sur une grille de sondes).
- Écart entre deux rubans ≥ nervure minimale, avec turbulence et ondulation maximales (test).
- Tourbillon : direction tangente au cercle centré sur le point, à ± 1° avec une composante vers le centre nulle (test).
- Projet de la v1.0 rouvert : géométrie identique au micron (non-régression).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Essayer les trois préréglages et juger leur rendu.
