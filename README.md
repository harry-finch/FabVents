# FabVents

Générateur de **motifs de perforation paramétriques** pour makers et fablabs : grilles de ventilation, grilles de haut-parleur, panneaux décoratifs. On règle une plaque (rectangle, disque, ellipse, contour importé), une disposition (grille droite ou ondulée, maillage en nid d'abeille à nervure réglée, aléatoire, spirale d'Archimède ou logarithmique, anneaux circulaires ou polygonaux, rayons, Fibonacci, hachures croisées, chemin, Voronoï aux cellules rondes ou étirées, lignes fluides avec turbulence, ondulation ou tourbillon, labyrinthe de Turing par réaction-diffusion, nervures de feuille, tuiles de Truchet, rangées le long du contour, script) et une forme de trou (simple ou dessinée dans l'atelier de formes), puis on pose des **contrôleurs** sur le canevas qui font varier la taille, l'espacement, l'angle ou la forme des perforations. FabVents mesure ce qui compte avant la découpe (taux d'ouverture exact, nervure minimale, chevauchements, îlots), vise un taux d'ouverture à la demande, et exporte à l'échelle en millimètres : **SVG**, **DXF**, **STEP** (solide exact, dépouille, dalles) et **PNG** ; un aperçu **en situation** pose la plaque en perspective sur la photo d'un mur ou d'un meuble.

Inspiré des fonctions de SolidVents, sans compte ni abonnement, dans le même écosystème que [FabSpeed](../FabSpeed) (même langage visuel, mêmes conventions).

> État : **v1.0** en préparation (release GitHub en brouillon ; v0.7 livrée pour essai). Voir [STATUS.md](STATUS.md) et [ROADMAP.md](ROADMAP.md).

## Lancer

Prérequis : Rust 1.88 (installé automatiquement par `rust-toolchain.toml`) avec la cible `wasm32-unknown-unknown`, [wasm-pack](https://rustwasm.github.io/wasm-pack/), Node 20+.

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cd ui && npm install && npm run wasm && npm run dev
```

Puis ouvrir http://localhost:5174. Après une modification du moteur Rust, relancer `npm run wasm`.

Version de production (site statique, aucun serveur) :

```bash
cd ui && npm run build && npm run preview
```

### Application de bureau

Installeurs macOS (Apple Silicon), Windows et Linux, non signés, dans les [releases GitHub](https://github.com/harry-finch/FabVents/releases) : un tag `v*` lance `.github/workflows/release.yml`, qui prépare une release en brouillon à partir de `RELEASE-NOTES.md`. Pour construire soi-même :

Même interface dans une fenêtre native (Tauri), avec les fenêtres d'ouverture et d'enregistrement du système, l'enregistrement sur place (`⌘S`) et les fichiers récents. Construire l'application (`.app` et `.dmg` sur macOS, dans `target/release/bundle/`) :

```bash
cargo install tauri-cli --version 2.11.5 --locked
```

```bash
cd crates/fabvents-desktop && cargo tauri build
```

## Utiliser

1. **À gauche** : plaque, disposition (choisie dans un sélecteur illustré : seize dispositions groupées par famille — grilles et réseaux, rayonnantes, organiques, tracés, avancé —, chacune avec sa vignette calculée par le moteur ; de même pour les générateurs de gravure ; dont l'**alternance** de la grille une case sur deux : vannerie de fentes, triangles alternés ; le **pas lié à la taille**, proportionnel ou à nervure constante), forme (cercle, rectangle, polygone, étoile, fente, ellipse, losange, croix, chevron, feuille, **anneau à ponts**, son nom écrit sous la grille ; l'**atelier de formes** et la forme cible du morphing), bords, fabrication (nervure mini, dépouille et dalles de l'export STEP), **gravure** (voir plus bas). Les réglages rares (variations de la grille, mode de pas, zone perforée, export STEP) sont repliés ; replié, un réglage actif affiche un résumé (« Variations : damier, ondulation »).
2. **Au centre** : onglets **Taille**, **Espacement**, **Angle**, **Chemin**, **Fixations** (trous de fixation, zones réservées), **Morphing**, **Gravure** (masques des calques de gravure), touches `1` à `7` dans cet ordre ; un onglet sans objet pour la disposition reste à sa place, atténué, et son infobulle dit pourquoi (un point signale un onglet qui a des éléments, leur nombre est dans l'infobulle) ; choisir **Gravure** ouvre et montre la section 6 Gravure du panneau, dont le bouton **Voir sur le canevas** ramène à l'onglet, et la section Plaque mène à l'onglet Fixations (**Poser un trou**) ; poser un point (`P`), une ligne (`L`), une courbe (`C`), une image (`I`) ou un bruit (`N`, variation organique sur toute la plaque), glisser les poignées. La forme peut aussi être **dispersée** trou par trou (taille, angle, position, avec une graine).
3. **À droite** : élément sélectionné (un contrôleur se **renomme** — « Point 1 » → « Centre », nom repris dans les listes et sur le canevas — et n'affiche que les canaux où il agit, « Agir aussi sur » en ajoute un d'un clic ; dont la **répétition** d'un contrôleur : ondes concentriques, bandes parallèles ou qui suivent une courbe ; les **réglages d'une image** : niveaux, gamma, seuil, et le mode **Contours**, voir l'exemple [logo dont le contour change de forme](docs/exemples/logo-contour.md)) ; fixés en bas et toujours visibles : mesures (et « Viser un taux » dans leur en-tête ; la ligne de taille suit la disposition), mesures de la gravure (traits, longueurs, temps estimé), messages du moteur. Taux d'ouverture et nervure mini sont aussi dans la barre d'état, en orange quand la nervure est sous le minimum.
4. **Fichier** : nouveau projet, exemple, **galerie de motifs** (voir plus bas), gabarits de ventilateur, **préréglages** (motifs enregistrés, adaptés à la plaque en cours), ouvrir, enregistrer.
5. **En situation** (en haut à droite) : importer la photo d'un mur, d'une façade ou d'un meuble (JPEG, PNG), y poser la plaque en perspective en glissant ses quatre coins, choisir la matière (couleur unie, bois clair ou foncé, acier, acrylique blanc ou noir) et ce qu'on voit à travers les perforations (la photo, une couleur, un rétroéclairage), puis exporter l'image à la résolution de la photo. Le motif suit les réglages en direct. La photo et le placement restent sur le poste (repris au lancement), hors du fichier de projet.
6. **Exporter** : SVG (projet embarqué, rouvrable), DXF R12, gravure seule (SVG, DXF), STEP, STEP par dalle (ZIP), PNG, image en situation. En tête du menu, une ligne de contrôle rappelle les avertissements avant de partir à l'atelier (« ⚠ 20 îlots tomberont à la découpe », avec **Voir les messages**) ou dit « Prêt à découper » ; l'export reste possible malgré un avertissement, une erreur le bloque. `⌘E` réexporte le dernier format après une retouche (sur le bureau, dans le même dossier, sans fenêtre ; dans le navigateur, un nouveau téléchargement) ; sans export précédent, il ouvre le menu. Le projet `.fabvents.json` s'enregistre par **Fichier → Enregistrer le projet** (`⌘S`).

Au premier lancement, trois bulles discrètes montrent où commencer (la galerie, un contrôleur, l'export) ; fermées, elles ne reviennent pas, et l'aide (`?`) les rejoue. L'aide reprend la prise en main étape par étape et tous les raccourcis.

Raccourcis : `?` dans l'application. Tout se règle au clavier : `F6` passe d'une zone à l'autre (barre, motif, outils, canevas, inspecteur), les flèches parcourent un groupe d'options (Entrée pour choisir), `Tab` dans le canevas passe d'un élément à l'autre. Une valeur tapée hors limites n'est jamais corrigée : le moteur la signale telle quelle.

### Gravure

La section **6 Gravure** ajoute à la plaque des traits fins gravés (fraise en V, laser en gravure vectorielle, stylo d'un traceur), en plus des perforations découpées. Chaque calque a son générateur — **Vagues** (y = k·d + A·sin(2πx / λ + k·α)), et le répertoire du guillochage : **Rosette** (cercles qui respirent, amortissement vers le centre, seconde harmonique), **Grain d'orge**, **Moiré** (symétrie 1 à 4), **Rose des vents**, **Soleil** (torsion, ondulation), **Spirales** (Archimède ou logarithmiques, nombre d'or, sens contraire), **Spirographe** (hypo- ou épitrochoïde P / Q, copies), **Clous de Paris** (carrés ou losanges) et **Truchet** (quarts de cercle raccordés en traits continus, boucles et méandres, symétrie, orientation par une image, arcs exacts à l'export ; **bord fermé** : tuiles entières seulement et extrémités du bord refermées deux par deux, toutes les courbes en boucles fermées ; réseau **ajusté au masque**, côté réel affiché) — ; les Vagues reçoivent une **distorsion** par un bruit lisse (lignes organiques façon courbes de niveau, qui se resserrent sans jamais se croiser, nombre de lignes affiché) —, centré sur le masque ou sur un point déplaçable ; plus de vingt **préréglages** (médaillon grain d'orge, couronne des minutes, soleil, spirale dorée, spirographe 10:3, tapisserie, moirés, courbes de niveau, tissu, dunes, labyrinthe de Truchet…) adaptés au masque, et un bouton **Au hasard** à graine affichée ; un avertissement signale deux traits voisins plus proches que l'épaisseur d'outil ; **Suivre les contrôleurs** : canal par canal, les contrôleurs de la plaque modulent l'amplitude (Taille), l'écart (Espacement), la phase (Angle) des traits ou les mélangent à un second générateur (Morphing) — deux traits voisins ne se croisent jamais, le moteur borne l'ondulation et le signale ; le préréglage **Portrait guilloché** fait dessiner une image par l'amplitude de vagues serrées, comme sur un billet de banque ; son **masque** (zone utile, **cadran** en disque ou en anneau, ou tracé fermé dessiné dans l'onglet **Gravure** du canevas, touche `7`), une **garde** autour des perforations, des trous de fixation et des zones réservées, et une épaisseur d'outil. Les traits s'arrêtent à la marge, sont simplifiés à 0,005 mm et ordonnés pour limiter les déplacements à vide (plus proche voisin, sens alterné) ; l'inspecteur donne le nombre de traits, la longueur gravée, la longueur à vide et le temps estimé pour l'avance saisie. Dans le DXF, la gravure est sur le calque `ENGRAVE` (couleur 7), écrite avant les découpes ; dans le SVG, dans le groupe `engrave` (trait noir) avant les découpes ; **Exporter → Gravure seule** donne les traits sans les découpes, pour un traceur.

**Plaque sans perforation** : décochez **Perforer** en tête de la section Disposition pour une plaque seulement gravée (cadran, plaque signalétique, décor). Les réglages de disposition, de forme et de bords restent dans le projet, grisés (Forme et Bords repliées) : recocher rend exactement le même motif. La gravure n'en dépend pas (le masque zone utile reste la plaque moins la marge ∩ la zone perforée) ; aucun message « aucune perforation », le solveur de taux d'ouverture est désactivé. Exports : SVG et DXF avec la gravure, le contour et les trous de fixation ; STEP : la plaque pleine, percée de ses trous de fixation. Appliquer un motif de la galerie ou un préréglage recoche Perforer.

**Perforations guillochées** : la disposition **Chemin** peut prendre ses tracés d'un générateur guilloché plutôt que de tracés dessinés (section Disposition, **Source** : Tracés, **Guilloché** ou **Calque**) — une rosette, un spirographe ou un soleil de trous. En **Guilloché**, le Chemin a son propre générateur (mêmes générateurs et préréglages que la gravure, à l'échelle des perforations), son masque (zone utile ou cadran) et son centre ; en **Calque**, il suit les courbes d'un calque de gravure en direct : le cadran gravé et ses trous restent accordés, même quand le calque suit des contrôleurs. Espacement le long de la courbe, rangées parallèles, orientation et canaux Taille, Angle et Morphing s'appliquent ; des trous de courbes voisines qui se chevauchent sont fusionnés et signalés. **Convertir en tracés** fige les courbes en tracés dessinés, modifiables nœud par nœud, sans déplacer un trou.

### Galerie de motifs

**Fichier → Galerie…** propose quinze motifs prêts à l'emploi, avec leur vignette calculée par le moteur. Choisir un motif l'applique à la plaque en cours, adapté à la taille de sa zone utile : le contour, les éléments de plaque (trous de fixation, zones réservées) et la fabrication ne changent pas, et `⌘Z` revient au motif précédent.

![Les quinze motifs de la galerie sur une plaque de 200 × 150 mm](docs/images/galerie.png)

Dans l'ordre : nid d'abeille (`honeycomb`), persiennes (`louvers`), grille d'enceinte (`speaker`), Fibonacci (`fibonacci`), coquille en spirale logarithmique (`nautilus`) ; vagues de fentes (`slot-waves`), triangles alternés (`triangles`), vannerie (`basketweave`), vagues (`waves`), labyrinthe (`maze`) ; empreinte (`fingerprint`), feuille (`leaf`), Truchet (`truchet`), bois (`wood`), tourbillon (`swirl`). Tous sont sans erreur, avec une nervure d'au moins 1 mm et un export STEP accepté sur une plaque de 200 × 150 mm en 3 mm.

## Ligne de commande et agents IA

Le binaire `fabvents` donne le moteur sans interface ; l'installer (dans `~/.cargo/bin`) :

```bash
cargo install --path crates/fabvents-cli
```

| Commande | Rôle |
| --- | --- |
| `fabvents template --list` | Gabarits de ventilateur et motifs de la galerie |
| `fabvents template 120 > grille.json` | Gabarit de grille de ventilateur |
| `fabvents template honeycomb --on grille.json > nid.json` | Motif de la galerie, sur la plaque d'un projet (sans `--on` : plaque de 200 × 150 mm) |
| `fabvents info grille.json` | Mesures et messages (JSON) |
| `fabvents solve grille.json --target 35 --param size -o réglé.json` | Viser un taux d'ouverture (taille ou espacement), sans nervure trop fine |
| `fabvents export réglé.json plaque.svg plaque.dxf plaque.step aperçu.png` | Exports, selon l'extension (`.svg`, `.dxf`, `.step`, `.zip`, `.png`, `.json`) ; gravure comprise (DXF, SVG, PNG) |
| `fabvents export réglé.json traceur.svg --engraving` | Gravure seule (`.svg` ou `.dxf`) |
| `fabvents engrave réglé.json --preset sunflower` | Préréglage de gravure sur le premier calque (`--random <graine>`, `--generator <nom>`, `--portrait [image]` : portrait guilloché, `--layer <id>` ; `fabvents engrave --list`) |
| `fabvents engrave chemin.json --path --preset hour_rosette` | Le générateur devient la source guillochée de la disposition Chemin, à l'échelle de ses perforations |
| `fabvents convert-paths chemin.json` | « Convertir en tracés » : courbes de la source guillochée du Chemin figées en tracés dessinés (trous identiques) |
| `fabvents mcp` | Serveur MCP sur stdio |

Le serveur MCP expose huit outils à un agent (Claude Code, Cursor…) : guide du format, galerie de motifs, nouveau projet (exemple, gabarit ou motif de la galerie), préréglages de gravure, calcul (mesures de la gravure comprises), solveur de taux d'ouverture, aperçu PNG, export (dont la gravure seule). Pour l'ajouter à Claude Code :

```bash
claude mcp add fabvents -- fabvents mcp
```

## Développer

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cd ui && npm run check && npm test
```

`npm test` lance les tests de l'interface (`node --test`, TypeScript lu directement par Node ≥ 22.18). Mire de l'aperçu en situation : `cd ui && node test/mire.mjs` ([validation](docs/validation/apercu-en-situation.md)).

Exporter un projet sans interface (SVG, DXF, STEP) : `cargo run -p fabvents-core --example export -- <dossier> [projet.json]`. Temps de calcul par étage : `cargo run --release -p fabvents-core --example bench -- projet.json`. Contrôle d'un STEP dans FreeCAD : [`scripts/check_step.py`](scripts/check_step.py).

| Dossier | Rôle |
| --- | --- |
| `crates/fabvents-core` | Moteur pur : projet, dispositions, formes, contrôleurs, mesures, découpe, solides, exports |
| `crates/fabvents-wasm` | Le moteur pour l'interface (WebAssembly, appelé depuis un Web Worker) |
| `crates/fabvents-cli` | Ligne de commande, serveur MCP, aperçu PNG |
| `crates/fabvents-desktop` | Application de bureau (Tauri) |
| `ui/` | Interface Svelte 5 (skill `fab-design-system`, partagée avec FabSpeed) |
| `docs/` | [Architecture](docs/ARCHITECTURE.md), [inventaire des fonctions](docs/FEATURES.md), [décisions](docs/adr), [validations](docs/validation) |
| `scripts/` | Outils de vérification (FreeCAD) |

## Licence

GPL-3.0-or-later, comme FabSpeed et FabCAM. Voir [LICENSE](LICENSE).
