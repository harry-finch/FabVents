---
id: R-036
titre: "Perforations le long des courbes guillochées"
resume: "La disposition Chemin prend pour source un générateur guilloché, lié ou non à un calque de gravure, pour des rosettes ou des spirographes de trous."
statut: specifiee
jalon: v1.4
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Faire des perforations qui suivent les courbes du guillochage : une rosette, un spirographe ou un soleil de trous. La disposition Chemin demande aujourd'hui de dessiner chaque tracé à la main ; les générateurs de gravure savent produire ces courbes exactement.

## Inclus

- La disposition **Chemin** reçoit une source : **tracés dessinés** (comme aujourd'hui) ou **générateur guilloché**, avec les générateurs et les préréglages de R-033 et R-034. La source guillochée a ses propres réglages, liés ou non à un calque de gravure.
- Quand la source est liée à un calque, ses courbes en suivent les modifications en direct : un cadran gravé et ses trous restent accordés.
- Toutes les options du Chemin s'appliquent : espacement le long du tracé (canal Espacement), rangées parallèles, orientation selon le tracé, et les canaux Taille, Angle et Forme.
- Commande **Convertir en tracés** : fige les courbes en tracés dessinés, modifiables nœud par nœud.
- Des trous de courbes voisines qui se chevauchent sont détectés et signalés comme aujourd'hui (FAB-04).
- Projet : champ de source du Chemin avec valeur par défaut « tracés dessinés » ; les projets existants se lisent tels quels.
- Documentation : ligne LAY-08 de FEATURES complétée, textes FR / EN.

## Hors périmètre

- Rubans découpés le long des courbes guillochées (R-037, idée).
- Gravure le long des perforations (traits qui contournent chaque trou).

## Dépendances

- R-033 et R-034.

## Critères d'acceptation

- Source Rosette, n = 6, espacement 5 mm : chaque trou est à ± 0,001 mm d'une courbe de la rosette, et l'écart curviligne entre trous voisins vaut 5 mm à 1 % près (test).
- Source liée à un calque : modifier l'amplitude du calque déplace les trous en conséquence (test).
- Convertir en tracés : géométrie des trous identique avant et après la conversion (test).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer une façade d'enceinte avec une rosette de trous accordée à un cadran gravé, et juger le rendu.
