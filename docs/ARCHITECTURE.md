# Architecture

## Vue d'ensemble

```text
┌──────────────────────── navigateur, ou vue web Tauri (v0.7) ────────────────────────┐
│                                                                                      │
│  Interface Svelte (fil principal)                 Web Worker                         │
│  ┌──────────────────────────────┐   projet JSON  ┌────────────────────────────────┐  │
│  │ store : projet + historique  │ ─────────────► │ fabvents-wasm (WebAssembly)    │  │
│  │ panneaux, canevas, exports   │ ◄───────────── │  └─ fabvents-core (Rust pur)   │  │
│  └──────────────────────────────┘  géométrie en  │     Pipeline · mesures · SVG / │  │
│        │ reprise automatique        tableaux     │     DXF                        │  │
│        ▼ (localStorage)             transférés   └────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────────────────────────┘
```

Aucun serveur : l'interface est un site statique, le moteur tourne dans le navigateur (ADR-0002).

## Crates

### `fabvents-core`

Bibliothèque pure et déterministe (dépendances : `serde`, `serde_json`, `i_overlay` pour les booléens, `roxmltree` et `svgtypes` pour l'import SVG). Millimètres et degrés ; origine en bas à gauche de la plaque, Y vers le haut.

| Module | Rôle |
| --- | --- |
| `project` | `Project` sérialisable (format `fabvents.project`, version 6) : plaque (contour, zone perforée), couche de gravure (calques : générateur, masque, visibilité, garde, épaisseur d'outil, canaux suivis `follow` et second générateur `blend` ; avance et tolérance), disposition (dont le mode de pas lié à la taille, l'alternance et l'ondulation de la grille, la spirale logarithmique, les anneaux polygonaux, le labyrinthe de Turing, les nervures, les tuiles de Truchet, les rangées le long du contour), forme (dont la dispersion), bords, fabrication (dont dépouille et dalles de l'export STEP), contrôleurs, éléments de plaque (trous de fixation, zones réservées). Lecture avec contrôle du format et de la version. |
| `validate` | Contrôle des valeurs : erreurs (motif non calculé) et avertissements, par code stable et chemin de champ. |
| `geom` | `Vec2`, aires, distances point / segment / âme, arcs en *bulge* ; distances exactes entre segments et arcs de cercle. |
| `contour` | Contour exact : cercle, ou sommets avec arcs (*bulge*) ; contour d'une âme arrondie (somme de Minkowski ; coins rentrants vifs ; âme en chemin d'arcs) ; aire exacte ; facettisation à flèche donnée (ADR-0005). |
| `region` | Région plane en âme + arrondi (disque, rectangle arrondi, polygone) : distance signée, contenance d'un trou, écart, contour, élargissement. |
| `plate` | Plaque et zone perforée en régions : distance signée, contour exact, aire, contour de la zone perforable (plaque réduite de la marge ∩ zone). |
| `boolean` | Booléens `i_overlay` : décalage d'un contour, région orientée et érosion exacte d'une région à trous (rangées le long du contour, ADR-0018), union des perforations coupée par la zone et privée des zones réservées, îlots, combinaison des calques d'une forme. |
| `import` | Contour importé d'un SVG (chemins, formes, transformations, unités) ou d'un DXF (polylignes à *bulge*, cercles, ellipses, lignes et arcs chaînés) : contour extérieur et découpes intérieures. |
| `templates` | Gabarits de grilles de ventilateur 40 à 140 mm (entraxe, Ø des vis, ouverture). |
| `gallery` | Galerie de motifs (ADR-0020) : quinze motifs à identifiant stable, chacun construit pour une plaque (disposition, forme, bords, contrôleurs ; longueurs × (aire de la zone utile / aire de référence)^¼, nervures fixes) ; application au projet (plaque, éléments, fabrication gardés) ; vignette sur une plaque de 120 × 90 mm. |
| `layout` | Dispositions → germes (position, angle propre, contour imposé) ; pas lié à la taille (`SizeRef` : taille de référence locale ou de base, ADR-0014) : grille (alternance une case sur deux : rotation et décalage, ADR-0012 ; ondulation des rangées ou des colonnes, pas le long de la vague par abscisse curviligne tabulée, ADR-0013), maillage (cellules d'un réseau régulier : hexagone, carré, triangle, losange), aléatoire (Bridson à rayon variable), spirale (Archimède ou logarithmique, espacement régulier ou selon le rayon), concentrique (cercles ou polygones réguliers, sommets marqués), rayons (anneaux alignés sur des rayons, nombre fixe ou doublé, torsion), Fibonacci, hachures croisées, chemin, Voronoï (cellules), lignes fluides (polylignes), labyrinthe de Turing (contours et îlots, depuis `turing`), nervures (une découpe par racine, depuis `veins`), tuiles de Truchet (un germe par tuile et ses indices, depuis `truchet`), le long du contour (rangées = érosions successives de la zone utile, privée des éléments de plaque si demandé ; perforations réparties sur chaque boucle, trop serrées non posées, ADR-0018), script (Rhai). Les dispositions à espacement libre lisent le canal Espacement, ou la taille locale quand le pas est lié à la taille. |
| `voronoi` | Cellules par découpe de demi-plans (dans une boîte ou un polygone convexe), relaxation de Lloyd pondérée par la densité voulue, réduction exacte d'une cellule (nervure). Voronoï étiré (`layout`) : germes, relaxation et cellules dans un espace comprimé le long de la direction d'étirement, cellules ramenées sur la plaque avant la réduction (ADR-0009). |
| `turing` | Labyrinthe de Turing (ADR-0015) : simulation de Gray-Scott (`f32`, laplacien 3 × 3 à poids positifs, diffusion anisotrope du substrat selon le canal Angle, échelle locale selon le canal Espacement, bruit initial de la graine, sans fonction transcendante), préréglages ; contours : flou binomial (lissage), seuil par quantiles (taux visé, canal Taille), bornés par la zone utile, carrés marchants, Chaikin, simplification ; îlots rangés dans leur contour. |
| `truchet` | Tuiles de Truchet (ADR-0017) : réseau de tuiles carrées (indices entiers), fentes d'une tuile (deux arcs en âme d'arc ou une diagonale, arrêtées à pont / 2 du bord), tirage de l'orientation par la graine et les indices ; le pipeline lit le canal Taille (largeur) et le canal Forme (orientation) et juge chaque fente au bord. |
| `flow` | Lignes fluides : lignes de courant (Runge-Kutta 2) semées sur une transverse, écart minimal entre lignes, arrêt au bord et aux trous de fixation ; rubans de largeur variable (par point ou par sommet) nettoyés par `i_overlay`. Règles de la v1.3 (`Flow::legacy` faux) : champ de directions `Directions` (angle et canal Angle, ou tangente autour d'un centre ; turbulence par le bruit de `noise`, ondulation sinusoïdale ; sans fonction transcendante), écart ≥ nervure minimale entre rubans, ligne qui ne revient pas sur elle-même, semis complet à la Jobard-Lefer (ADR-0009). |
| `veins` | Nervures de feuille (ADR-0016) : colonisation de l'espace (attracteurs Poisson-disc gardés selon la couverture, croissance par pas, direction privilégiée du canal Angle sans fonction transcendante), lissage laplacien des chaînes, largeurs du tronc aux pointes selon la longueur restante × canal Taille, élagage exact (zone utile, écart ≥ nervure minimale hors du voisinage d'une même fourche, ramifications courtes), rubans des chaînes réunis par racine. |
| `solve` | Solveur de taux d'ouverture : dichotomie sur la taille de base ou l'espacement (facteur ou écart d'un pas lié à la taille), nervure mini respectée, meilleur réglage si la cible est hors d'atteinte ; sécante sur le taux visé du labyrinthe de Turing (une seule simulation). |
| `script` | Dispositions scriptées (Rhai en bac à sable) : germes, curseurs déclarés, aléatoire de la graine, erreurs situées. |
| `curve` | Tracés : aplatissement à congés, subdivision, décalage parallèle, distance et côté (avec prolongement), placement à espacement variable le long d'un tracé (centré, réparti sur un tracé fermé, ou depuis son début : côtés d'un anneau polygonal). |
| `raster` | Image d'un contrôleur : décodage base64, luminance bilinéaire en un point de la plaque ; réglages (niveaux, gamma, seuil) ; force des contours du mode Contours (flou, Sobel, normalisation, étendue par chanfrein ; ADR-0006). |
| `rng` | Aléatoire reproductible (SplitMix64) et tirage attaché à une position. |
| `noise` | Bruit du contrôleur Bruit : Perlin 2D fractal (1 à 6 octaves), gradients tirés par hachage entier, sans fonction transcendante (identique en natif et en WebAssembly), valeur dans `[0, 1]`. |
| `shape` | Forme d'un trou à une taille et un angle donnés : âme (point, segment, polygone, ou chemin d'arcs : fente courbe, lentille, ellipse), arrondi, rayon englobant (taille de référence du pas lié : diamètre du cercle circonscrit, `reference_diameter`), aire ; distance exacte entre âmes, arcs compris. Formes de base (cercle, rectangle, polygone, étoile, fente, ellipse, losange, croix, chevron, feuille) et anneau à ponts, une perforation par arc (`PreparedShape::pieces`). `PreparedShape`, préparée une fois par calcul : forme dessinée (calques facettisés, symétries, union / soustraction, réponse au canal Taille, pivot ; contour mis en cache par taille), morphing (contours rééchantillonnés et appariés, exacts aux deux bouts) ; forme importée d'un SVG / DXF. |
| `field` | Contrôleurs préparés (tracés aplatis, image décodée et cartes de contours, bruit) ; poids avec options (côté, prolongement, remplissage, image, bruit, répétition périodique) ; mélange pondéré par canal, symétrie, paliers, bornes du canal, disparition aléatoire (ADR-0004, ADR-0006) ; aperçu du poids d'un contrôleur sur une grille ; crêtes d'une répétition (carrés marchants sur la distance). |
| `pipeline` | Calcul par étages avec cache (simulation du labyrinthe de Turing → germes → trous → mesures → découpe → pièces STEP) ; îlots d'une perforation du labyrinthe retirés par les booléens ; labyrinthe et nervures toujours découpés au contour de la zone ; dispersion des formes ; messages du calcul ; empreinte de la géométrie (au micromètre). |
| `fit` | Contours exacts des découpes : arcs retrouvés sur les cercles connus (trous, gardes, zone, plaque), raccords recalés sur les intersections exactes, segments alignés fusionnés (RDP). |
| `brep` | Boucles exactes (segments et arcs) orientées matière à gauche : aire, boîte, décalage du fond (dépouille), coupe de plusieurs boucles par une droite (dalles, encoches à travers les trous). |
| `solid` | Pièces de l'export STEP : plaque ou dalles, îlots, parois en dépouille ; contrôles `draft.collapse`, `draft.pierce`, `tiles.draft` et perforations en cause pour le canevas. |
| `trig` | Cosinus, sinus, arc tangente (degrés), exponentielle, logarithme et puissance sans bibliothèque mathématique (quatre opérations, racine carrée, `floor`, `round`) : résultats identiques au bit près en natif et en WebAssembly ; utilisés par les générateurs de gravure et les dispositions Turing, lignes fluides, nervures. |
| `engrave` | Couche de gravure (ADR-0021, ADR-0022) : validation des calques ; `generate` (générateurs en polylignes sur la région du masque, vue de leur centre : Vagues, Rosette, Grain d'orge, Moiré, Rose des vents, Soleil, Spirales, Spirographe, Clous de Paris ; échantillonnage adaptatif à la flèche ; amplitude et déphasage du soleil, des spirales et du spirographe lus par l'interface `Modulation`), `modulate` (R-035, ADR-0023 : canaux des contrôleurs suivis par un calque — `Controls` —, familles de lignes et d'anneaux modulées sur une grille de colonnes commune, écart intégré le long de la normale, ondulation mélangée avec un second générateur de même nature, borne des traits voisins comptée), `presets` (préréglages, tirage au hasard et portrait guilloché adaptés au masque), `near` (traits voisins plus proches que l'outil : croisements des courbes entières, grille de morceaux), `region` (masque ∩ plaque réduite de la marge, privé des obstacles élargis de la garde, tracés à l'extérieur du contour exact), `clip` (découpe de polylignes ouvertes ou fermées par une région pair-impair, grille d'arêtes, ordre et sens gardés), simplification RDP itérative, `order` (plus proche voisin depuis le coin bas gauche, sens alterné, boucles prises par leur sommet le plus proche) ; mesures (traits, longueurs, temps estimé) et empreinte des traits. |
| `metrics` | Taux d'ouverture, tailles, nervures exactes et chevauchements (grille de répartition), trous à fusionner ; pour les longs polygones du labyrinthe, grille de segments à borne resserrée. |
| `export` | `Drawing` (contours intérieurs : trous simples, découpes exactes, éléments découpés ; traits gravés ordonnés), `svg` (projet embarqué dans `<metadata>` ; groupe `engrave` avant les découpes ; gravure seule ; silhouette en un chemin pair-impair pour les vignettes), `dxf` (R12 ; calque `ENGRAVE` en premier ; gravure seule), `step` (AP214, B-Rep explicite, ADR-0008), `zip` (archive stockée, une dalle par fichier), lecture du projet d'un SVG (ADR-0003). |
| `issue` | `Issue` : code, gravité, champ, valeur, nombre. |

Cycle d'un calcul :

```text
Project ─► validate ─► erreurs ? ─oui─► aucun trou, messages
                          │ non
                          ▼
        simulation (labyrinthe de Turing seulement : préréglage, échelle,
                    direction, graine, plaque, canaux Espacement et Angle)
          ─► germes (plaque, disposition, contrôleurs d'espacement ;  cache par égalité
                forme et canal Taille si le pas est lié à la taille)
          ─► trous : dispersion (tirée au germe), zone (centre déplacé),
                     taille (canal Taille × dispersion), taille mini, disparition,
                     angle (canal Angle + disposition + dispersion), forme,
                     zone (trou entier), garde des éléments de plaque
          ─► mesures (trous, nervure mini, chevauchements)
          ─► découpe : union des trous qui se chevauchent ou dépassent (Découper),
                       arcs retrouvés (`fit`)
          ─► pièces STEP (seulement avec dépouille ou dalles) : contrôles, coupes
          ─► gravure (calques visibles, en cache par calque) : générateur,
                     région permise (masque, marge, contours découpés et zones
                     réservées élargis de la garde), découpe, simplification ;
                     ordre de gravure et mesures
          ─► Frame : trous, découpes, mesures, statistiques, messages, pièces,
                     traits gravés
```

### `fabvents-cli`

Binaire `fabvents` : `info` (mesures de la gravure comprises), `export` (selon l'extension ; `--engraving` : gravure seule en SVG ou DXF), `solve`, `template` (gabarits de ventilateur, motifs de la galerie, `--list`), `engrave` (préréglage, tirage au hasard, générateur de départ ou portrait guilloché `--portrait` sur un calque de gravure, `--list`), `example`, et `mcp` (serveur Model Context Protocol, JSON-RPC 2.0 ligne à ligne sur stdio : guide, galerie, nouveau projet, préréglages de gravure, calcul, solveur, aperçu PNG, export). Aperçu PNG rendu sans fenêtre par `tiny-skia`.

### `fabvents-desktop`

Application Tauri 2 : la même interface et le même moteur WebAssembly dans une fenêtre native ; commandes Rust pour les fenêtres d'ouverture et d'enregistrement (greffon `dialog`), l'enregistrement sur place et les fichiers récents (`recent.json` dans le dossier de données). L'interface les appelle par `window.__TAURI__` ([desktop.ts](../ui/src/lib/desktop.ts)) ; dans un navigateur, elle télécharge comme avant.

### `fabvents-wasm`

Pont `wasm-bindgen` : `Engine.compute(json)` renvoie la géométrie à dessiner en tableaux plats (cercles `x, y, r` ; autres contours et découpes facettisés à 0,02 mm ; contours de la plaque et de la zone perforée ; perforations en cause et coupes des dalles de l'export STEP ; traits gravés dans l'ordre de gravure : points, débuts, calque et fermeture de chaque trait) et un rapport JSON (mesures, statistiques, messages, empreinte de la géométrie ; mesures et empreinte de la gravure) ; `export_svg`, `export_dxf`, `export_engraving_svg` et `export_engraving_dxf` (gravure seule), `export_step` et `export_step_zip` (date de l'en-tête fournie par l'interface : le moteur n'a pas d'horloge), `read_project` (JSON ou SVG FabVents), `import_outline` (SVG ou DXF quelconque), `import_shape` et `shape_preview` (atelier de formes), `controller_preview` (aperçu d'un contrôleur Bruit ou d'une image traitée en niveaux de 0 à 1), `controller_crests` (crêtes d'une répétition, polylignes séparées par `NaN`), `solve_open_ratio`, `script_example`, `fan_template`, `gallery_ids`, `gallery_apply` et `gallery_thumbnail` (galerie de motifs), `engrave_presets`, `engrave_preset`, `engrave_random`, `engrave_generator` et `engrave_mask_center` (générateurs de gravure adaptés au masque d'un calque), `engrave_portrait` (portrait guilloché : projet modifié), `example_project`, `default_project`. Les erreurs sortent par leur code stable, traduit par l'interface. Le `Pipeline` reste en mémoire entre deux appels : seul l'étage modifié est recalculé.

## Interface (`ui/`)

Svelte 5 (runes) + Vite + TypeScript, icônes `@lucide/svelte`, police Inter : même pile que FabSpeed et FabCAM. Les jetons de [app.css](../ui/src/app.css), [Section](../ui/src/components/Section.svelte), [Segmented](../ui/src/components/Segmented.svelte), [Popover](../ui/src/components/Popover.svelte), les infobulles, la langue et le thème sont repris de FabSpeed ; seule la couleur d'identité change.

```text
┌ Barre d'application : logo · Fichier · projet · Plan/En situation · mm/pouces · FR/EN · thème · aide · Exporter ┐
├ Motif (gauche) ──┬─ Canevas ─────────────────────────────────────────┬─ Inspecteur (droite) ────┤
│ 1 Plaque         │   Outils : sélection, main, point, ligne,       │ Élément sélectionné      │
│ 2 Disposition    │   courbe, image, bruit, règle ; onglets Taille,  │   ou canal affiché       │
│ 3 Forme          │   Espacement, Angle, Chemin                      │ Mesures                  │
│ 4 Bords          │                                                  │ Messages                 │
│ 5 Fabrication    │                                                  │ Gravure (mesures)        │
│ 6 Gravure        │   Onglet Gravure (7) : masques des calques       │                          │
│                  │ En situation : photo + plaque en perspective     │ Photo, matière, fond,    │
│                  │                                                  │ image                    │
├──────────────────┴──────────────────────────────────────────────────┴──────────────────────────┤
│ Barre d'état : moteur · perforations · temps de calcul · position du curseur                   │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- **État** : [store.svelte.ts](../ui/src/lib/store.svelte.ts). Toute modification passe par `edit()` (une étape d'annulation, fusionnée quand la même valeur change de suite) ou par un geste `begin()` … `end()` (glisser une poignée, faire défiler un libellé). Le projet est sauvegardé dans le navigateur 400 ms après chaque changement et repris au lancement.
- **Moteur** : [engine.ts](../ui/src/lib/engine.ts) et [engine.worker.ts](../ui/src/lib/engine.worker.ts). Un seul calcul en cours ; si le projet change entre-temps, seul le plus récent est envoyé. Les tableaux de géométrie sont transférés sans copie.
- **Canevas** : [Canvas.svelte](../ui/src/components/Canvas.svelte), Canvas 2D, un chemin par famille (cercles, polygones), redessiné à la trame suivante. Couleurs lues dans les jetons du thème. Le contrôleur Bruit sélectionné montre son bruit sous le motif, le contrôleur Image son image traitée (niveaux, gamma, seuil ou contours) à la place de l'image brute (niveaux calculés par le moteur, `controller_preview`, rendus entre les jetons `--noise-low` et `--noise-high`) ; un contrôleur répété sélectionné montre ses crêtes en pointillés fins (`controller_crests`, jeton `--ctrl-reach`). Recadrage automatique tant que l'utilisateur n'a pas touché à la vue. Il édite les **éléments** de l'onglet affiché (`store.items`) : contrôleurs du canal, tracés de la disposition Chemin, ou racines des Nervures (onglet Racines, à la place de Chemin). Le centre d'un tourbillon de lignes fluides est une poignée à part, visible et déplaçable dans tous les onglets (prioritaire sur le corps d'un élément, pas sur ses poignées). Poignées, distances, déplacements, conversions et mise à l'échelle : [geometry.ts](../ui/src/lib/geometry.ts) ; images : [image.ts](../ui/src/lib/image.ts) (réduction à 200 px, luminance en base64, rendu mis en cache) ; menu contextuel : [ContextMenu.svelte](../ui/src/components/ContextMenu.svelte).
- **Aperçu en situation** (R-032, ADR-0019) : mode de l'espace de travail (`store.workspace`, sélecteur Plan / En situation de la barre d'application). [SituationView.svelte](../ui/src/components/SituationView.svelte) remplace le canevas (photo, quatre coins de la plaque, zoom et déplacement de la vue), [SituationPanel.svelte](../ui/src/components/SituationPanel.svelte) l'inspecteur (photo, matière, fond, export). État et persistance : [situation.svelte.ts](../ui/src/lib/situation.svelte.ts) (photo et placement dans IndexedDB, effacés quand `store.projectSeq` change, c'est-à-dire à l'ouverture d'un autre projet ; matière et fond dans `fabvents.situation.v1`) ; rendu Canvas 2D commun à la vue (copie réduite de la photo) et à l'export (photo entière) : [situation-render.ts](../ui/src/lib/situation-render.ts) ; homographie (module pur, `npm test`) : [homography.ts](../ui/src/lib/homography.ts) ; textures des aspects (données de rendu, pas des jetons) : [materials.ts](../ui/src/lib/materials.ts) ; mire de contrôle : [ui/test/mire.mjs](../ui/test/mire.mjs).
- **Gravure** (R-033, ADR-0021) : section 6 du panneau gauche, [EngravingSection.svelte](../ui/src/components/EngravingSection.svelte) (liste des calques : ajouter, dupliquer, supprimer, réordonner, montrer / masquer ; réglages du calque choisi `store.engraveSel` ; avance, tolérance sous « Avancé ») ; onglet **Gravure** du canevas (touche 7) : les masques en cadran (géométrie `ring` de [geometry.ts](../ui/src/lib/geometry.ts) : centre, rayon extérieur, rayon intérieur) ou en tracé fermé sont des éléments du canevas (`ItemKey` `engrave`), un tracé fermé dessiné devient le masque du calque choisi ; traits dessinés à leur épaisseur d'outil au jeton `--engrave-stroke` ; mesures de la gravure dans l'inspecteur ; menu Exporter : gravure seule (SVG / DXF). R-034 : choix du générateur ([GeneratorPicker.svelte](../ui/src/components/GeneratorPicker.svelte), pictogrammes [EngraveGlyph.svelte](../ui/src/components/EngraveGlyph.svelte)), préréglages ([EngravePresets.svelte](../ui/src/components/EngravePresets.svelte)) et « Au hasard » calculés par le moteur (`store.applyEngraveGenerator`, graine gardée dans `store.engraveSeeds`, hors du projet), centre du masque ou point choisi, déplaçable par sa poignée dans l'onglet Gravure (même poignée que le centre du tourbillon des lignes fluides). R-035 : « Suivre les contrôleurs » (quatre boutons bascule Amplitude, Écart, Phase, Mélange ; `store.setEngraveFollow`), second générateur du mélange (`GeneratorPicker` en mode `blend`, filtré par nature) et ses réglages d'ondulation ; portrait guilloché en tête du menu des préréglages (`store.engravePortrait`, ou `store.addPortraitImage` après choix d'une image, une étape d'annulation) ; l'inspecteur signale qu'un contrôleur agit aussi sur la gravure (`store.engraveFollowers`).
- **Atelier de formes** : [ShapeWorkshop.svelte](../ui/src/components/ShapeWorkshop.svelte), fenêtre de dessin d'une forme par calques (vue SVG, aperçu du moteur par `shape_preview`, primitives de [shapes.ts](../ui/src/lib/shapes.ts)) ; ouverte sur la forme ou sur la cible du morphing (`store.workshop`).
- **Préréglages** : [presets.svelte.ts](../ui/src/lib/presets.svelte.ts) (bibliothèque du poste, fichier `fabvents.presets`) et `store.applyPreset` (motif mis à l'échelle de la plaque en cours, une étape d'annulation).
- **Galerie de motifs** (R-028, ADR-0020) : [GalleryDialog.svelte](../ui/src/components/GalleryDialog.svelte) (Fichier → Galerie…, une vignette, un titre et une description par motif), [gallery.svelte.ts](../ui/src/lib/gallery.svelte.ts) (vignettes du moteur calculées une à une dans le worker, d'avance 1,5 s après le lancement et à l'ouverture du menu Fichier, gardées pour la session) et `store.applyGallery` (projet adapté par le moteur, `gallery_apply`, une étape d'annulation).
- **Calcul en cours** : au-delà de 250 ms (labyrinthe de Turing, grands motifs), la barre d'état affiche « Calcul… » (`EngineClient.onBusy`, `store.computing`).
- **Calcul différé** : si le premier calcul d'un geste dépasse 60 ms, les suivants attendent le relâchement (`store.deferred`) ; la barre d'état le signale.
- **Champs numériques** : [NumField.svelte](../ui/src/components/NumField.svelte), unités converties à l'affichage seulement, flèches, défilement par le libellé, soulignés en rouge quand le moteur signale une erreur sur leur champ.
- **Langues** : `t('clé')`, [fr.ts](../ui/src/lib/locales/fr.ts) de référence, [en.ts](../ui/src/lib/locales/en.ts) vérifié par TypeScript ; messages du moteur rendus par [issues.ts](../ui/src/lib/issues.ts).

## Décisions

Voir [adr/](adr) : workspace Rust et interface Svelte de l'écosystème FabSpeed (0001), moteur en WebAssembly dans un Web Worker (0002), formats de fichiers (0003), contrôleurs multi-canaux et mélange pondéré (0004), trous en âme + arrondi (0005), options des contrôleurs (0006), découpe et éléments de plaque (0007), export STEP en B-Rep explicite (0008), Voronoï, lignes fluides et maillage (0009), atelier de formes et morphing (0010), bureau et automatisation (0011), alternance de la grille (0012), spirale logarithmique, anneaux polygonaux et grille ondulée (0013), pas lié à la taille (0014), labyrinthe de Turing (0015), nervures de feuille (0016), tuiles de Truchet (0017), disposition le long du contour (0018), aperçu en situation sur photo (0019), galerie de motifs (0020), couche de gravure (0021), générateurs guillochés et préréglages (0022), gravure modulée par les contrôleurs (0023).
