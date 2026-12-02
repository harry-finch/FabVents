---
id: R-046
titre: "Sélecteurs illustrés et groupés"
resume: "Dispositions et générateurs groupés par famille avec vignettes du moteur ; nom de la forme choisie affiché sous la grille."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Aider à choisir parmi 16 dispositions, 9 générateurs et 12 formes : la liste des dispositions sort de l'écran et n'est ni groupée ni illustrée, et plusieurs icônes de formes se ressemblent (fente, ellipse, feuille, anneau).

## Inclus

- Sélecteur de disposition groupé par famille (Grilles et réseaux, Rayonnantes, Organiques, Tracés, Avancé), avec une vignette calculée par le moteur pour chaque disposition (réutiliser le mécanisme des vignettes de la galerie), titre et une ligne de description ; tient dans la hauteur de la fenêtre (défilement interne si besoin), navigable au clavier.
- Même traitement pour le choix du générateur de gravure (vignettes des générateurs).
- Formes : le nom de la forme choisie est écrit sous la grille (« Feuille ») ; au survol / focus, le nom de la forme survolée remplace le texte ; idem pour la forme cible.
- Vignettes mises en cache pour la session, calculées dans le worker sans bloquer l'interface.

## Hors périmètre

- Recherche textuelle dans les sélecteurs.

## Dépendances

- R-042 (clavier) pour la navigation aux flèches, si développé avant ; sinon le sélecteur gère ses flèches lui-même.

## Critères d'acceptation

- Le sélecteur de disposition ouvert ne dépasse pas la fenêtre à 1100 × 800 (capture) et montre les 16 dispositions en au plus deux écrans de défilement.
- Vignettes affichées en moins d'une seconde à la première ouverture (mesure).
- Le nom de la forme choisie est visible sans survol (capture).
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Choisir une disposition et une forme que vous connaissez mal, et dire si les vignettes et les noms aident.
