# ADR-0013 : Spirale logarithmique, anneaux polygonaux et grille ondulée

Status: Accepted
Date: 2026-11-30

## Context

Les dispositions rayonnantes ne proposaient qu'une spirale d'Archimède et des anneaux circulaires ; une grille ne pouvait onduler qu'en traçant un chemin par rangée. R-029 et R-030 ajoutent une spirale logarithmique (espacement autosimilaire possible), des anneaux polygonaux et l'ondulation des rangées ou colonnes de la grille, sans changer la géométrie des projets existants.

## Decision

- **Format** (version 6 inchangée) : champs optionnels non écrits à leur valeur par défaut. Spirale : `kind` (`archimedean` par défaut, `logarithmic`), `growth` (fraction par tour, 0,5 par défaut, affichée en %), `spacing_mode` (`constant` par défaut, `proportional`). Anneaux : `polygon` = `{ sides (6), rotation (0), vertices (true) }`, absent = cercles. Grille : `wave` = `{ axis (rows), amplitude (2), wavelength (40), phase (0), along (true), orient (true) }`, absente = grille droite. Comme `alternate` (ADR-0012), un sous-objet optionnel par option.
- **Spirale logarithmique** : `r(θ) = départ · (1 + croissance)^(θ / 2π)`, tracée de `départ` jusqu'au rayon qui couvre la plaque (pas de tracé d'un quart de l'espacement mini, au plus 2° par pas), puis perforations posées le long du tracé comme pour Archimède. Le pas des spires (`pitch`) ne sert qu'à Archimède.
- **Espacement selon le rayon** : espacement local = canal Espacement × `rayon / départ` ; il vaut l'espacement de base au rayon de départ. Sur une spirale logarithmique, l'angle entre deux perforations est alors constant : motif autosimilaire. Le départ doit être > 0 (erreur `value.must_be_positive` sur `layout.start`), comme en logarithmique ; une croissance ≤ 0 donne la même erreur sur `layout.growth`.
- **Anneaux polygonaux** : le « rayon » d'un anneau est son **apothème** (départ + k · pas), si bien que le pas se mesure entre côtés parallèles. Rotation nulle : un côté à plat en bas (carré aligné sur la plaque, hexagone à plat). La rotation par anneau (`phase`) s'ajoute. Sommets marqués : chaque côté reçoit un nombre entier d'intervalles égaux (en espacements locaux), le premier point sur le sommet ; sinon le périmètre entier est réparti depuis le premier sommet. Une perforation sur un sommet prend la bissectrice (perpendiculaire au rayon du sommet). Côtés hors de 3 à 12 : `value.out_of_range` sur `layout.polygon.sides`.
- **Grille ondulée** : dans le repère de la grille, la ligne d'indice `n` (rangée ou colonne, comptée depuis la ligne centrale) est déplacée de `A · sin(k·t + n·φ)`, `t` étant la position le long de la ligne. Avec `along`, `t` est reparamétré pour que la position nominale (i · pas, décalage de quinconce compris) soit une **abscisse curviligne** mesurée depuis la case centrale de la ligne : la longueur de la sinusoïde est tabulée une fois sur une période (Simpson composite, 1024 intervalles, fonction de la phase), puis inversée par Newton gardé par un encadrement. Calcul déterministe, indépendant de l'ordre des cases. Orientation : `atan` de la pente ajouté à l'angle (rangées) ou retranché (colonnes). L'alternance et sa rotation s'appliquent ensuite. Une amplitude nulle saute tout le calcul (grille identique au bit près). Le solveur d'espacement met l'amplitude et la longueur d'onde à l'échelle du pas, comme le décalage alterné.

## Alternatives considered

- Pas des anneaux polygonaux mesuré au cercle circonscrit : le pas entre côtés varierait avec le nombre de côtés ; la spécification demande le pas entre côtés parallèles.
- Espacement proportionnel rapporté à un rayon de référence libre : un réglage de plus ; le rayon de départ est déjà là et donne une lecture simple (l'espacement de base au départ).
- Inversion de l'abscisse curviligne par intégration pas à pas le long de chaque rangée : dépendrait de l'ordre de parcours ; la table par période et Newton donnent chaque case indépendamment.
- Projeter les perforations de la spirale logarithmique sur la courbe exacte (comme les anneaux circulaires) : inutile à la précision du tracé dense (flèche de quelques centièmes de mm), et la spirale d'Archimède ne le fait pas.

## Consequences

Les projets existants se lisent et se calculent à l'identique : empreintes de la 1.0 inchangées, plus trois projets de référence (spirale décalée et horaire, anneaux tournés, quinconce tournée avec torsion) figés avant ces changements ; options au neutre (amplitude nulle, croissance sans effet sur Archimède) sans effet. Une forte amplitude peut faire se toucher deux lignes : chevauchements mesurés et signalés comme d'habitude. L'interface initialise le départ d'une spirale à l'espacement quand on choisit le type logarithmique ou la répartition selon le rayon alors que le départ vaut 0.

## Validation

Tests `layout` : rayon 15 puis 22,5 mm après un et deux tours (départ 10, croissance 50 %), perforations sur la spirale et à l'espacement voulu ; rapport espacement / rayon constant à 1 % ; anneaux hexagonaux à 8 mm entre côtés parallèles et une perforation exactement sur chaque sommet ; anneaux carrés sans sommets marqués ; grille ondulée : chaque perforation sur la sinusoïde de sa rangée (± 0,001 mm), écart curviligne = pas à 0,5 % près, déphasage 180° en opposition, colonnes avec alternance et angle, amplitude nulle identique, inversion de la table. `pipeline` : non-régression, chevauchements signalés ; `validate`, `project` (lecture d'anciens projets, aller-retour), `solve` (l'ondulation suit le pas). Empreintes natives et WebAssembly identiques (script Node sur `ui/src/wasm`).
