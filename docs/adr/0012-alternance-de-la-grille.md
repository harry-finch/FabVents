# ADR-0012 : Alternance de la grille

Status: Accepted
Date: 2026-11-30

## Context

La rotation par rangée et par colonne (surface vrillée) ne donne pas les mosaïques où une case sur deux diffère : vannerie de fentes croisées, triangles pointe en haut et pointe en bas, damiers de formes. HoleSnap Pattern les obtient par une grille « Tri ». FabVents veut les obtenir d'une seule option de la grille (R-019), sans nouvelle disposition.

## Decision

- **Champ optionnel de la grille** : `alternate` = `{ mode, rotation, offset_x, offset_y }`, absent par défaut (« aucune ») et alors non écrit. `mode` : `checker` (damier, rangée + colonne impaire), `rows` (rangée impaire), `columns` (colonne impaire). `rotation` vaut 90° par défaut (vannerie), les décalages 0.
- **Indices** : ceux de la grille, comptés depuis la case centrale (indice 0, non alternée), dans le repère de la grille tournée ; la parité est prise sur des entiers relatifs (`rem_euclid`). Valable pour les motifs carré, hexagonal et quinconce.
- **Effet** : la case alternée est décalée de (`offset_x`, `offset_y`) dans le repère de la grille (le décalage tourne avec elle), puis tournée de `rotation` en plus de la rotation de base, des torsions et du canal Angle (l'angle du germe s'ajoute comme avant). Le rayon couvert par la grille grandit de la longueur du décalage, pour ne perdre aucune case au bord.
- **Triangles** : un pavage exact de triangles alternés n'existe qu'en grille **carrée** en damier (les centres d'un pavage de triangles forment un réseau en nid d'abeilles, dont le sous-réseau des triangles de même sens est le réseau pair d'une grille carrée de pas S/2 × S·√3/2 ; aucune parité d'une grille en quinconce ou hexagonale ne le donne). Triangle de diamètre `d` (cercle circonscrit) et nervure `b` : pas X = √3/2 · (d/2 + b), pas Y = pas X · √3, rotation alternée 180°, décalage Y = pas Y / 3 (le centre d'un triangle n'est pas à mi-hauteur ; signe inversé si le triangle de base pointe en bas). L'interface le calcule (bouton « Paver des triangles », nervure = nervure mini), le guide du serveur MCP le donne.
- **Solveur** (espacement) : les décalages alternés suivent le pas, pour garder le pavage.

## Alternatives considered

- Une disposition « triangles » à part : une disposition de plus pour un seul cas ; l'alternance sert aussi la vannerie et les damiers de formes.
- Alternance de forme (deux formes) : hors périmètre ; le canal Forme piloté par une répétition en créneau (R-016) en tient lieu.
- Damier calculé sur la position (cases de la plaque) plutôt que sur les indices : il ne suivrait pas une grille tournée ni décalée.
- Triangles en quinconce, comme le suggérait la spécification : impossible à paver exactement (voir ci-dessus) ; le bouton choisit la grille carrée.

## Consequences

Format 6, champ optionnel : les projets existants se lisent et se calculent à l'identique (empreintes de la 1.0 inchangées ; une alternance neutre — rotation et décalage nuls — donne aussi la même géométrie). Le décalage alterné peut faire se chevaucher des trous : les chevauchements sont mesurés et signalés comme d'habitude.

## Validation

Tests `pipeline::alternate` : vannerie (chaque fente a ses quatre voisines directes tournées de 90°), triangles alternés (aucun chevauchement, nervure minimale et maximale entre voisins égales à la nervure voulue au micron près, trois voisins par les côtés à l'intérieur, grille tournée comprise), alternance neutre identique, rangées et colonnes ; `validate` (valeurs non finies), `project` (aller-retour JSON, valeurs par défaut).
