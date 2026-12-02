---
id: R-042
titre: "Clavier et lecteur d'écran"
resume: "Une tabulation par groupe et les flèches dedans, F6 entre les zones, zone principale et titres déclarés, messages du moteur annoncés."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Rendre l'application praticable au clavier et lisible par un lecteur d'écran. Aujourd'hui, il faut une soixantaine de tabulations pour atteindre l'inspecteur, chaque icône de forme est un arrêt, il n'y a ni saut entre zones, ni zone principale, ni titres, et les messages du moteur ne sont pas annoncés.

## Inclus

- Groupes à une seule tabulation, flèches à l'intérieur (« roving tabindex ») : grilles de formes et de formes cibles, sélecteurs segmentés, grille de matières, liste des calques ; sélection par Espace / Entrée.
- Saut entre zones : F6 / Maj + F6 parcourt barre d'application → panneau Motif → barre d'outils → canevas → inspecteur ; un lien d'évitement « Aller au canevas » au premier Tab.
- Repères : zone principale (`main`) pour l'espace de travail, `aside` nommés pour les panneaux (déjà là), titres de section en vrais titres (niveau 2) sans changer leur apparence.
- Messages du moteur (section Messages de l'inspecteur) dans une région `aria-live="polite"`, annoncés seulement quand ils changent ; erreur bloquante annoncée en `assertive`.
- Canevas : le contrôleur sélectionné se déplace aux flèches (déjà), Tab dans le canevas passe d'un élément à l'autre de l'onglet affiché, avec un focus visible.
- Aide : liste des raccourcis complétée (F6, Tab dans le canevas).

## Hors périmètre

- Description vocale du motif (le dessin reste visuel ; ses mesures sont lisibles dans l'inspecteur).
- Navigation au clavier dans l'atelier de formes au-delà de ses champs.

## Dépendances

Aucune.

## Critères d'acceptation

- Depuis le chargement, l'inspecteur est atteint en au plus 25 tabulations, ou en 3 appuis sur F6 (mesuré par script).
- Une grille de 12 formes = un seul arrêt de tabulation ; les flèches changent la forme focalisée ; Entrée la choisit.
- Passe automatique : une seule zone `main`, des titres de niveau 2 pour chaque section visible, la région des messages en `aria-live`.
- Changer une valeur qui crée une erreur fait apparaître le message dans la région annoncée (test DOM).
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Régler une plaque complète sans souris (forme, disposition, un contrôleur, export) et dire ce qui bloque.
- Si possible, parcourir l'application avec VoiceOver (⌘F5) quelques minutes.
