---
id: R-016
titre: "Répétition des contrôleurs (bandes, vagues, ondes)"
resume: "Option qui rend périodique le dégradé d'un contrôleur : ondes concentriques, bandes parallèles ou qui suivent une courbe."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Faire des bandes, des vagues et des ondes concentriques sans aligner des contrôleurs un par un. Une option de répétition transforme le dégradé d'un contrôleur en motif périodique. Inspiré du contrôle « repeat » de HoleSnap Mesh.

## Inclus

- Option **Répétition** sur chaque influence d'un contrôleur géométrique : point, ligne, courbe, cercle, ellipse, polygone. Elle n'existe pas pour l'image ni pour le bruit.
- Réglages : période (mm), forme d'onde (sinus, triangle, créneau, dent de scie), phase (degrés).
- Le poids devient onde(distance / période + phase) × atténuation habituelle. La portée reste l'enveloppe : les ondes s'effacent à la portée. Une case **Partout** supprime l'atténuation.
- Effets obtenus : ondes concentriques (point, cercle), bandes parallèles (ligne prolongée), bandes qui suivent une courbe.
- Compatible avec le côté unique, le prolongement, l'intérieur rempli, l'angle symétrique, le pas d'angle, le seuil franc et la disparition aléatoire. Créneau et canal Angle ensemble donnent des bandes alternées de fentes à 0° et 90°.
- Aperçu : les crêtes de l'onde sont tracées en pointillés fins autour du contrôleur sélectionné (jetons).
- Période ≤ 0 → erreur à code stable.
- Projet : champ optionnel de l'influence ; les projets existants se lisent tels quels.
- Documentation : ligne FLD dans FEATURES, ADR-0006 complété, textes FR / EN.

## Hors périmètre

- Formes d'onde dessinées à la main (courbe de profil libre).
- Rapport cyclique réglable du créneau (fixé à 50 %).
- Répétition d'une image ou d'un bruit.

## Dépendances

Aucune.

## Critères d'acceptation

- Point, sinus, période 20 mm, **Partout** : la cible est atteinte à 0, 20 et 40 mm du point, la base à 10 et 30 mm (test, au millième).
- Créneau : deux valeurs seulement, avec des transitions franches à chaque demi-période (test).
- Avec une portée finie, l'amplitude décroît selon l'atténuation actuelle (test).
- Sans l'option, la géométrie est identique au micron à celle d'aujourd'hui (non-régression sur le projet d'exemple et les gabarits).
- Les contrôles du projet (tests, clippy, `npm run check`) passent.

## Vérifications de l'utilisateur

- Créer des bandes alternées de fentes horizontales et verticales avec une ligne prolongée en créneau, et juger le résultat.
- Créer des ondes concentriques de taille autour d'un point, et juger le résultat.
