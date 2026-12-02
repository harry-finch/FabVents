# ADR-0025 : Sélecteurs illustrés et groupés

Status: Accepted
Date: 2026-12-02

## Context

R-046 (jalon v1.5, audit UX du 02/12/2026) : le choix parmi 16 dispositions et 9 générateurs de gravure se faisait dans un menu `Popover` d'une colonne (pictogramme de 22 px, nom, description), qui sortait de l'écran par le bas et n'était ni groupé ni illustré ; plusieurs pictogrammes de formes se ressemblent (fente, ellipse, feuille, anneau) et le nom de la forme choisie n'apparaissait qu'en infobulle. Exigences : sélecteur de disposition groupé par famille avec une vignette calculée par le moteur pour chaque disposition, tenant dans une fenêtre de 1100 × 800 (16 dispositions en au plus deux écrans), navigable au clavier ; même traitement pour les générateurs ; vignettes affichées en moins d'une seconde à la première ouverture, calculées dans le worker et gardées pour la session ; nom de la forme choisie écrit sous la grille.

## Decision

- **Vignettes dans `fabvents-core`** (module `thumbs`, à côté de la galerie, ADR-0020) : `layout_thumbnail(mode)` calcule le projet de démonstration de la disposition — ses réglages par défaut du moteur, forme ronde de 5 mm — sur la plaque des vignettes de la galerie (120 × 90 mm, marge 4 mm) et rend la silhouette de la plaque (`export::svg::silhouette`, chemin à remplir en pair-impair). Retouches de lisibilité, documentées dans le module : le Chemin reçoit un tracé en S sur trois rangées et les Nervures une racine au milieu du bas (sans eux, rien n'est posé) ; Spirale et Concentrique ont un pas de 10 mm pour un espacement de 6,5 mm (spires et anneaux lisibles) ; Hachures croisées posent des fentes. `engrave_thumbnail(kind)` calcule le générateur à ses réglages de départ (`presets::for_kind_fit`) sur un cadran de 23 mm de rayon (plaque 64 × 48 mm, sans perforation), écarts et amplitudes multipliés par 3 (`ENGRAVE_COARSE`) : à environ 1 px par millimètre, les traits de départ se confondraient en un disque gris ; la vignette est le tracé des traits (simplifiés à 0,05 mm, au dixième de millimètre), à dessiner en trait. WebAssembly : `layout_thumbnail` et `engrave_thumbnail` (`{width, height, path}`, erreurs `layout.unknown_mode`, `engraving.unknown_generator`).
- **Calcul et cache** (`ui/src/lib/thumbs.svelte.ts`) : comme la galerie, une vignette par message au Web Worker (le calcul du canevas passe entre deux), gardées pour la session ; calcul d'avance une seconde après le lancement (dispositions, générateurs, puis galerie) et, au plus tard, à l'ouverture d'un sélecteur.
- **Familles** (`ui/src/lib/pickers.ts`, testées par `npm test`) :
  - Grilles et réseaux — un motif répété sur un réseau régulier : Grille, Maillage, Hachures croisées, Truchet ;
  - Rayonnantes — organisées autour d'un centre : Spirale, Concentrique, Rayons, Fibonacci ;
  - Organiques — nées d'un tirage ou d'une croissance : Aléatoire, Voronoï, Turing, Nervures ;
  - Tracés — des perforations qui suivent une ligne : Chemin, Contour, Lignes fluides ;
  - Avancé — le placement écrit : Script.
  Générateurs, selon la nature de leurs traits : Lignes (Vagues, Clous de Paris), Anneaux (Rosette, Grain d'orge, Moiré, Rose des vents), Rayons et figures (Soleil, Spirales, Spirographe). Le second générateur d'un mélange ne montre que les groupes de même nature.
- **Sélecteur illustré** (`ThumbPicker.svelte`, qui sert `LayoutPicker` et `GeneratorPicker`) : `Popover` en mode `side`, ouvert à côté du déclencheur (à droite, sinon à gauche), 600 px de large, aussi haut que la fenêtre moins 8 px de chaque côté, remonté pour ne jamais dépasser le bas, défilement interne au-delà. Groupes sous un sous-titre de menu, cartes sur deux colonnes : vignette 64 × 48 px (fond `--canvas-bg`, plaque `--plate-fill`, traits `--engrave-stroke`), nom 500, une description courte (`layout.modeLines`, ≤ 52 caractères, deux lignes au plus), coche et fond `--bg-selected` pour l'option courante. Les longues descriptions des dispositions (`layout.modeHints`) sont retirées : elles ne servaient qu'à l'ancien menu. À 1100 × 800, les 16 dispositions tiennent en un écran (680 px, sans défilement).
- **Clavier** : liste `role="listbox"`, groupes `role="group"`, cartes `role="option"` ; `use:roving` avec l'option `spatial` (nouvelle, `spatialIndex` dans `keyboard.ts`) : ← → dans l'ordre de lecture, ↑ ↓ vers la rangée voisine à l'écran et la carte la plus proche en colonne (les groupes ont des nombres impairs de cartes : l'arithmétique d'une grille régulière tomberait à côté). À l'ouverture, le focus va à l'option courante ; Entrée ou Espace choisit, le focus revient au déclencheur ; Échap ferme et rend le focus au déclencheur.
- **Formes** : sous chaque grille de pictogrammes (forme, forme cible), une ligne écrit le nom de la forme choisie ; au survol ou au focus d'une tuile, son nom la remplace (`peeked` dans `pickers.ts` : survol, puis focus, puis choix). L'infobulle des tuiles est retirée : la ligne la remplace sans masquer la grille.

## Alternatives considered

- Agrandir le menu d'une colonne avec des vignettes : 16 rangées de 60 px dépassent 800 px de haut.
- Vignettes dessinées à la main (SVG figés) : instantanées, mais elles dériveraient du moteur ; calculées, elles montrent la disposition réelle, comme la galerie.
- Réutiliser les réglages par défaut de l'interface (`store.setLayoutMode`, qui part du pas courant) : la vignette dépendrait du projet ouvert et ne pourrait pas être gardée pour la session.
- Navigation ↑ ↓ par index sur deux colonnes (`nextIndex` avec `cols: 2`) : fausse dès qu'un groupe a un nombre impair d'options.

## Consequences

Le choix montre l'allure de chaque disposition et de chaque générateur avant de l'appliquer. La disposition appliquée garde le comportement d'avant (`store.setLayoutMode` part du pas courant) : la vignette montre l'allure, pas le résultat exact. Turing domine le calcul des vignettes (0,11 s en natif sur 0,16 s pour les 16 dispositions ; 0,15 s pour les 9 générateurs). Le `Popover` de panneau reste limité à 520 px de haut et 320 px de large ; seul le mode `side` va au-delà.

## Validation

Tests `thumbs::tests` (chaque disposition et chaque générateur a une vignette dessinée, sans erreur du moteur ; identifiants des fichiers ; vignettes déterministes ; `timing` ignoré pour mesurer), `fabvents-wasm::tests::selector_thumbnails_are_exposed` ; `npm test` : `pickers.test.ts` (chaque disposition et chaque générateur dans un seul groupe, groupes réduits, textes FR / EN, longueur des descriptions, nom sous la grille), `keyboard.test.ts` (`spatialIndex`). Chrome sans fenêtre : première ouverture à froid, 16 vignettes de disposition en 0,47 s et 9 vignettes de générateur en 0,36 s ; panneau de 680 px dans une fenêtre de 800 px (haut 112, bas 792) ; ↓ ↓ ↓ → depuis Grille mène à Fibonacci, Espace choisit et rend le focus au déclencheur, Échap ferme.
