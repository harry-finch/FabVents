---
id: R-045
titre: "Mesures toujours visibles"
resume: "Mesures fixées en bas de l'inspecteur, taux d'ouverture et nervure dans la barre d'état, mesures adaptées à la disposition."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Garder la donnée clé (taux d'ouverture, nervure mini) toujours sous les yeux : aujourd'hui, un contrôleur sélectionné repousse les mesures hors de l'inspecteur, et certaines mesures n'ont pas de sens pour la disposition (taille 3,6–79 mm pour un labyrinthe).

## Inclus

- Section Mesures fixée en bas de l'inspecteur (toujours visible, repliable) ; le reste de l'inspecteur défile au-dessus.
- Taux d'ouverture et nervure mini aussi dans la barre d'état (« 32,8 % · nervure 1,04 mm »), avec la couleur et l'icône d'avertissement quand la nervure est sous le minimum.
- Mesures adaptées à la disposition : pour Turing, Nervures, Voronoï, Maillage et lignes fluides, la ligne « Taille » est remplacée par la grandeur qui a du sens (nervure, largeur des fentes) ou retirée.
- Les mesures de gravure suivent la même logique quand un calque existe.

## Hors périmètre

- Nouveaux calculs de mesure dans le moteur (on réutilise ceux qui existent).

## Dépendances

Aucune.

## Critères d'acceptation

- Avec un contrôleur Image sélectionné (inspecteur le plus long), les Mesures restent visibles à 1100 × 800 (capture).
- La barre d'état affiche le taux et la nervure mini et suit leur mise à jour (test DOM).
- Turing : pas de ligne « Taille » trompeuse.
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Régler un contrôleur avec beaucoup d'options et vérifier que le taux reste lisible pendant le réglage.
