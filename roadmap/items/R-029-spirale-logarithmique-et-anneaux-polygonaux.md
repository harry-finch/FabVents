---
id: R-029
titre: "Spirale logarithmique et anneaux polygonaux"
resume: "Spirale qui s'ouvre de plus en plus vite, avec un espacement autosimilaire possible, et anneaux carrés, hexagonaux ou polygonaux."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Élargir les dispositions rayonnantes. Une spirale logarithmique s'ouvre de plus en plus vite, comme une coquille ; la spirale d'Archimède garde un écart constant entre ses spires. Des anneaux polygonaux, carrés ou hexagonaux, s'accordent mieux à une plaque carrée qu'à des cercles. Inspiré des motifs « Logarithmic Spiral » et « Regular Polygons » de MuralDXF.

## Inclus

- Disposition **Spirale** : choix du type, **Archimède** (actuel) ou **logarithmique**.
- Spirale logarithmique : rayon de départ (mm, > 0), croissance par tour (%, le rayon est multiplié par 1 + croissance à chaque tour), sens, centre, orientation selon la tangente.
- Espacement le long de la spirale : **constant** (base du canal Espacement, comme aujourd'hui) ou **proportionnel au rayon**, pour un motif autosimilaire qui garde le même aspect du centre au bord.
- Disposition **Anneaux** : forme de l'anneau, **cercle** (actuel) ou **polygone** (3 à 12 côtés, rotation).
- Anneaux polygonaux : le pas se mesure entre côtés parallèles. Les perforations sont réparties régulièrement le long du périmètre, avec l'option **sommets marqués** (une perforation à chaque sommet) pour des coins nets. Les formes orientées suivent le côté.
- Canaux Taille, Angle et Forme inchangés.
- Une valeur hors domaine (rayon de départ 0 en logarithmique, croissance ≤ 0, côtés hors 3 à 12) donne une erreur à code stable.
- Projet : champs avec valeurs par défaut ; une spirale ou des anneaux existants restent identiques.
- Documentation : lignes LAY-04 et LAY-05 de FEATURES complétées, textes FR / EN.

## Hors périmètre

- Spirales de Fermat, de Théodore et autres.
- Anneaux en étoile ou suivant une forme dessinée (R-024 suit le contour de la plaque).

## Dépendances

Aucune.

## Critères d'acceptation

- Logarithmique, départ 10 mm, croissance 50 % : le rayon vaut 15 mm après un tour et 22,5 mm après deux (test, au micron).
- Espacement proportionnel au rayon : le rapport espacement / rayon reste constant à 1 % près le long de la spirale (test).
- Anneaux hexagonaux, pas 8 mm : distance entre côtés parallèles d'anneaux voisins = 8 mm (test). Sommets marqués : une perforation exactement sur chaque sommet (test).
- Spirale d'Archimède et anneaux circulaires : géométrie identique à la v1.0 (non-régression).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Composer une spirale logarithmique autosimilaire et des anneaux carrés sur une plaque carrée, et juger le rendu.
