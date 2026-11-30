---
id: R-030
titre: "Grille ondulée"
resume: "Les rangées de la grille suivent une sinusoïde (amplitude, longueur d'onde, déphasage), à pas constant le long de la vague."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Donner du mouvement à une grille sans dessiner de courbe : les rangées ondulent comme des vagues. Aujourd'hui il faut tracer un chemin à la main pour chaque rangée, et la répétition (R-016) fait onduler les valeurs, pas les positions. Inspiré du motif « Sinusoidal » et de la trajectoire courbe de MuralDXF.

## Inclus

- Option **Ondulation** de la disposition Grille (carrée, hexagonale, quinconce) : chaque rangée suit une sinusoïde.
- Réglages : amplitude (mm), longueur d'onde (mm), déphasage d'une rangée à l'autre (degrés), sens (ondulation des rangées ou des colonnes).
- **Espacement le long de la vague** : les perforations restent à pas constant mesuré sur la courbe, et non projeté, pour qu'elles ne s'écartent pas dans les pentes.
- **Orientation selon la vague** : les formes suivent la tangente, en plus de la rotation de base et du canal Angle.
- Compatible avec l'angle de grille, le décalage, les torsions, l'alternance (R-019) et tous les canaux.
- Chevauchements créés par une forte amplitude : détectés et signalés comme aujourd'hui (FAB-04).
- Amplitude < 0 ou longueur d'onde ≤ 0 → erreur à code stable.
- Projet : champs optionnels de la grille ; une grille existante reste identique.
- Documentation : ligne LAY-01 de FEATURES complétée, textes FR / EN.

## Hors périmètre

- Ondes non sinusoïdales (triangle, créneau) et ondes à deux dimensions (rangées et colonnes à la fois).
- Ondulation des hachures croisées et du maillage (R-017).

## Dépendances

Aucune.

## Critères d'acceptation

- Grille carrée, amplitude 5 mm, longueur d'onde 40 mm, déphasage 0 : chaque perforation est à ± 0,001 mm de la sinusoïde de sa rangée (test).
- Espacement le long de la vague : écart curviligne entre perforations voisines = pas demandé à 0,5 % près (test).
- Déphasage 180° : deux rangées voisines sont en opposition (test).
- Amplitude 0 : géométrie identique à la v1.0 (non-régression).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer une grille de fentes ondulées et orientées et juger le rendu.
