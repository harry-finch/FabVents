# Journal de développement

## 2026-10-23 — v0.1 : tranche verticale

**Entrées.** Conversation de recherche sur SolidVents (`docs/research/2026-10-22-conversation-gemini-solidvents.md`, hors dépôt) : inventaire des fonctions et pistes techniques. FabSpeed comme référence d'ergonomie et d'architecture (skills `professional-workshop-ui`, `project-documentation`).

**Choix.**
- Interface Svelte 5 au lieu de l'`egui` proposé par la recherche, pour être dans le même écosystème que FabSpeed (ADR-0001).
- Moteur Rust compilé en WebAssembly et exécuté dans un Web Worker : pas de serveur, l'interface ne se fige jamais, version web statique possible (ADR-0002).
- Trous décrits par une âme (point, segment, polygone) et un arrondi : aires, nervures et contours exacts, cercles et arcs conservés dans les exports (ADR-0005).
- Mélange pondéré des contrôleurs vers leur valeur cible plutôt que les modes `Max / Add / Multiply` de la recherche (ADR-0004).
- DXF R12 plutôt que l'AC1015 minimal de la recherche, refusé par AutoCAD sans tables complètes (ADR-0003). `EXTRUDED_AREA_SOLID` écarté pour le STEP à venir (peu lu par les importeurs AP214).
- Valeurs hors domaine signalées par code (`value.must_be_positive`, `layout.too_many_holes`…), jamais bridées en silence ; trous trop petits retirés et comptés.

**Vérification.**
- 46 tests (moteur, pont WebAssembly). DXF de l'exemple et d'une plaque ronde à fentes audités par ezdxf (R12, `$INSUNITS = 4`, calques, 0 erreur) ; SVG rendus par Inkscape (120 mm → 453,5 px, échelle juste) et DXF rendus par ezdxf : orientation et arcs identiques.
- Dans le navigateur (onglet de développement) : déplacement d'un point de taille, ligne d'angle, passage en fente, annuler / rétablir, thème clair, anglais, exports SVG / DXF / projet (contenus inspectés), relecture d'un SVG exporté, plaque ronde. Grande grille 600 × 400 mm au pas de 3 mm : 29 121 trous calculés en 17 ms, rendu sous 8 ms par image.

**Défauts corrigés pendant la vérification.**
- Vue cadrée sur la taille initiale du panneau : le canevas recadre tant que l'utilisateur n'a ni zoomé ni déplacé la vue.
- Sélecteur de motif tronqué à 1 100 px : passé sur toute la largeur du panneau.
- Avertissement Svelte `assignment_value_stale` au changement de forme.
- Taux d'ouverture affiché à 238 % sur une grille qui se chevauche : valeur conservée mais signalée (couleur d'avertissement, infobulle).

**Non fait.** Import dans LightBurn, FreeCAD et Fusion 360 ; découpe réelle.

## 2026-10-23 — v0.2 : dispositions et contrôleurs

v0.1 testée et validée par l'utilisateur.

**Choix.**
- Format de projet v2, purement additif : les fichiers v1 se lisent sans migration (test `version_1_files_are_read`).
- Options géométriques sur le contrôleur (côté, prolongement, remplissage), options de canal sur l'influence (inversion et contraste d'image, symétrie et paliers d'angle, disparition aléatoire) : ADR-0006.
- Aléatoire : Bridson à rayon variable, deux points au moins à la moyenne de leurs espacements locaux ; graine SplitMix64. Disparition aléatoire tirée par position (au micromètre) : une perforation garde son tirage quand le reste bouge.
- Fibonacci à espacement variable : chaque point compte `√3/2 · s²` d'aire, le rayon suit l'aire cumulée ; densité juste à 3 % près (test), variation radiale seulement.
- Hachures croisées refaites en treillis (fentes au milieu des arêtes) : la première version, deux familles décalées d'un demi-pas, superposait des fentes aux croisements (vu au rendu).
- Images : luminance réduite à 200 px de côté au plus, en base64 dans le projet (≈ 40 Ko), décodée dans le moteur (décodeur base64 maison, sans dépendance).
- Interface : le canevas édite des « éléments » (contrôleurs du canal, ou tracés de l'onglet Chemin) ; module `geometry.ts` pour les poignées, distances, déplacements et conversions ; calcul différé décidé sur le premier calcul du geste en cours (et non sur le dernier calcul, qui pouvait inclure une disposition lente).

**Vérification.** 76 tests ; rendus Inkscape des cinq nouvelles dispositions ; parcours dans le navigateur (voir STATUS). Mesures natives : `cargo run --release -p fabvents-core --example bench -- projet.json`.

**Défauts corrigés pendant la vérification.**
- Points d'un anneau concentrique sous l'arc (polyligne) : ramenés sur le cercle exact.
- Nombre de points le long d'un chemin sensible à l'arrondi (8 espacements donnaient 8 points au lieu de 9) : marge d'arrondi.
- Image étirée par le redimensionnement de la plaque : elle suit désormais la plaque par son centre et garde ses proportions.
- Libellés tronqués ou sur deux lignes (cible, départ, rotation, côté, nom de disposition).

**Non fait.** Import dans LightBurn, FreeCAD et Fusion 360 ; découpe réelle.

## 2026-10-23 — v0.3 : contours et découpe

v0.2 testée et validée par l'utilisateur.

**Choix** (ADR-0007).
- Booléens `i_overlay` limités aux trous qui se chevauchent ou dépassent de la zone en mode Découper ; les autres trous gardent leurs cercles et arcs exacts.
- Plaque, zone perforée et éléments de plaque décrits en régions âme + arrondi : contenance et écarts exacts, arêtes vérifiées pour les contours concaves.
- Zone perforée séparée du contour (disque ou rectangle), utile aux grilles de ventilateur.
- Import SVG (`roxmltree`, `svgtypes` : transformations, unités mm / px) et DXF (polylignes à *bulge*, cercles, ellipses, lignes et arcs chaînés, `$INSUNITS`) : le plus grand contour fermé devient la plaque, les autres des trous découpés.
- Gabarits de ventilateur d'après les entraxes standard (32 à 124,5 mm) : plaque carrée, zone circulaire, 4 trous de fixation à garde 1,5 mm, grille hexagonale.
- PNG rendu par l'interface (Canvas 2D, règle *evenodd* pour les îlots), 300 dpi plafonné à 8 192 px.

**Vérification.** 97 tests ; rendus Inkscape du gabarit 120 mm et du mode Découper ; parcours dans le navigateur (voir STATUS).

**Défauts corrigés pendant la vérification.**
- Aire d'un disque découpé à 2 825 mm² au lieu de 2 827 : facettisation de la découpe passée de 0,01 à 0,002 mm.
- Libellés « Par le centre » / « Trous entiers » et sélecteur de zone qui débordaient du panneau : libellés courts (« Centre », « Entiers »), titre de zone au-dessus du sélecteur.
- Trous de fixation d'un gabarit hors de la plaque après import d'un contour : nouvel avertissement `features.outside`.

## 2026-10-23 — v0.3 validée, identité retenue

v0.3 testée et validée par l'utilisateur. Logo et couleur d'identité (vert chartreuse `#B5D93A`) retenus. Dépôt publié sur GitHub (public, GPL-3.0-or-later).

## 2026-10-23 — Skill `fab-design-system`

Thème, style graphique et philosophie UX de la famille Fab réunis dans une skill réutilisable (`.agents/skills/fab-design-system/`), tirée du code de FabSpeed et de FabVents : dix références (philosophie, jetons sombre / clair, typographie, mise en page, composants, interactions, textes et langues, canevas, identité et logo, revue) et un kit de démarrage Svelte 5 (jetons, thème, langues, unités, infobulles, onze composants) qui passe `svelte-check` et `vite build`. Relevé au passage : les logos de FabCAM (bleu) et de KiPartManager (ambre) sont proches des couleurs de sens ; la skill demande une teinte distincte pour toute nouvelle application.

## 2026-11-06 — v0.4 : export STEP

**Choix** (ADR-0008).
- Générateur STEP maison en B-Rep explicite plutôt que `truck` : faces planes, cylindriques et coniques exactes, cercles en deux demi-arcs.
- Dépouille sur les perforations : fond décalé côté matière, contrôles `draft.collapse` / `draft.pierce` avec les perforations en cause sur le canevas.
- Dalles : coupes entre les perforations si possible, sinon à travers avec des encoches exactes (une grille en quinconce n'a aucune coupe libre) ; refusées à travers une paroi en dépouille (`tiles.draft`).
- Arcs retrouvés sur les découpes (`fit`) : le mode Découper passe de 2 449 à 94 faces planes, et le SVG et le DXF y gagnent des arcs vrais. Congés des tracés exacts (`curve::contour`).
- Format de projet v4 (dépouille et dalles dans `fabrication`), additif.

**Vérification.** 121 tests ; neuf cas validés dans FreeCAD ([fiche](docs/validation/step-freecad.md)) ; parcours dans le navigateur (voir STATUS).

**Défauts corrigés pendant la vérification.**
- Coupes de dalles introuvables sur une grille en quinconce (premier essai : coupes seulement entre les perforations) : coupe de toutes les boucles à la fois, à travers les perforations.
- Îlots en triangle d'arcs concaves refusés par FreeCAD : coordonnées à 10 décimales au lieu de 7.
- Raccords entre deux arcs restés en petits segments : tolérance « sur le cercle » portée à 3 µm et raccords recalés sur l'intersection exacte.
- Trou de fixation à cheval sur le bord : solide invalide ; export STEP refusé (`export.step_features_outside`).

## 2026-11-06 — v0.4 validée ; v0.5 : Voronoï et lignes fluides

v0.4 validée par l'utilisateur.

**Choix** (ADR-0009).
- Voronoï maison par demi-plans, relaxation de Lloyd pondérée par la densité ; perforation = cellule réduite (âme convexe) + congé (arrondi) : nervures exactes, STEP à cylindres aux sommets sans code dédié.
- Lignes fluides : lignes de courant semées sur une transverse, écart minimal entre lignes, rubans de largeur variable nettoyés par `i_overlay`.
- La disposition peut imposer le contour d'une perforation (`Seed::shape`) ; les canaux Taille, Espacement et Angle y règlent nervure / largeur, densité / écart, direction.

**Vérification.** 129 tests ; cinq panneaux STEP valides dans FreeCAD ; rendus Inkscape ; parcours dans le navigateur ; mesures natives (930 cellules en 23 ms).

**Défauts corrigés pendant la vérification.**
- Cellules manquantes le long d'un bord : la boîte des cellules, élargie de la demi-nervure, plaçait la perforation exactement sur la marge (test « trou entier » au millionième) ; boîte ramenée à la zone perforable.
- Mesure des nervures entre rubans en 1,1 s (toutes les paires de segments) : grille de segments limitée au rayon de recherche, 50 ms.
- Rubans qui se chevauchaient quand la largeur augmente : écart minimal entre lignes porté à 1,25 largeur.

## 2026-11-06 — v0.5 validée ; v0.6 : atelier de formes et morphing

v0.5 validée par l'utilisateur.

**Choix** (ADR-0010).
- Forme dessinée par calques (union, soustraction, symétries, réponse au canal Taille, pivot), combinée par `i_overlay` ; préparée une fois par calcul (`PreparedShape`), puis seulement placée par trou.
- Canal Forme : contours rééchantillonnés à 128 points et appariés, exacts aux deux bouts.
- Atelier de formes en fenêtre modale, aperçu calculé par le moteur ; chaque geste est une étape d'annulation.
- Format de projet v5, additif.

**Vérification.** 136 tests ; trois panneaux STEP valides dans FreeCAD ; parcours dans le navigateur ; mesures natives.

**Défauts corrigés pendant la vérification.**
- Mesure des nervures en 260 ms (croix) et 820 ms (morphing) : borne par les sommets en vis-à-vis et filtrage des segments, 24 ms et 51 ms ; grille de segments gardée pour les rubans.
- Disque obtenu par congés 0,24 % trop petit : flèche des calques ramenée de 0,01 à 0,004 mm.
- Rangées de formes qui passaient à la ligne dans le panneau (six et sept boutons) ; étiquette du canevas du canal Forme en mm au lieu de %.
- Contrôle FreeCAD complet trop lent sur 150 000 faces planes : validation sur un panneau de 60 mm.

## 2026-11-07 — v0.6 validée ; v0.7 : bureau et automatisation

v0.6 validée par l'utilisateur.

**Choix** (ADR-0011).
- Solveur de taux d'ouverture dans le moteur : dichotomie sur la taille de base ou l'espacement, sans jamais passer sous la nervure mini ; meilleur réglage rendu et signalé si la cible est hors d'atteinte.
- Préréglages dans l'interface (bibliothèque du poste, fichier `fabvents.presets`), adaptés à la plaque en cours.
- Crate `fabvents-cli` : binaire `fabvents` (info, export, solve, template) et serveur MCP sur stdio, sans framework ; aperçu PNG par `tiny-skia`.
- Dispositions scriptées en Rhai (bac à sable), curseurs déclarés par le script ; messages du moteur avec un champ `detail`.
- Application de bureau Tauri 2 : l'interface et le moteur WebAssembly tels quels, commandes Rust pour les fichiers.

**Vérification.** 151 tests ; parcours dans le navigateur ; CLI et session MCP réelle ; application de bureau construite.

**Défauts corrigés pendant la vérification.**
- Préréglage non appliqué : le projet venait d'une liste réactive (proxy Svelte) que `structuredClone` refuse ; instantané à la place, et geste d'annulation fermé même en cas d'erreur.
- Cible du canal Forme mise à l'échelle comme une longueur au redimensionnement (100 % → 141 %) : seules les cibles Taille et Espacement suivent l'échelle.
- Moteur WebAssembly à 3,2 Mo avec Rhai : fermetures et entiers 32 bits retirés, 2,8 Mo.
- CLI Tauri 2.12 incompatible avec Rust 1.88 : 2.11.5 épinglée.

## 2026-11-07 — Ménage du dépôt

Builds retirés (`target/` : 6,5 Go, `ui/dist`, schémas Tauri générés), cache Python versionné par erreur, icônes Windows Store inutilisées, skill `github-upstream-workflow` (propre au fork de FabCAM) ; `.dmg` de la v0.7 gardé dans `dist-desktop/` (hors Git). Le logo n'est plus marqué provisoire ; la CLI s'installe par `cargo install --path crates/fabvents-cli`. Corrigé : `cargo test --workspace` échouait sur un dépôt neuf (l'application de bureau exigeait l'interface construite) ; le script de build pose une page d'attente.

## 2026-11-30 — v1.1 : contrôleurs et réseaux

Feuille de route étendue de R-015 à R-037 après l'examen de HoleSnap, MuralDXF et Guilloché Atelier ; spécifications validées par l'utilisateur, développement délégué lot par lot à des agents (skill `chef-orchestre`), chaque lot contrôlé (tests, clippy, `npm run check`) et commité par l'orchestrateur.

**Choix.**
- Format de projet v6 relevé une fois pour toute la série v1.1 à v1.4 ; nouveaux champs optionnels, non écrits à leur valeur par défaut. `pipeline::fingerprint` (FNV-1a au micron) et 18 empreintes de projets v1.0 figées par test : toute option désactivée doit rendre la géométrie de la v1.0.
- Bruit de Perlin maison (aucune dépendance, aucune fonction transcendante), identique en natif et en WebAssembly (empreintes comparées par Node). Dispersion tirée par position, après les canaux.
- Répétition : onde × atténuation, la portée reste l'enveloppe ; créneau centré sur la crête. Crêtes en aperçu par *marching squares*.
- Triangles alternés : pavage exact seulement en grille carrée en damier (ADR-0012) — écart à la spécification, noté dans R-019.
- Maillage : pas = diamètre du cercle inscrit nervure comprise ; cellule réduite par homothétie autour du centre inscrit puis arrondie : âme + arrondi exacts (ADR-0009).
- Âmes en arc de cercle et en lentille (ADR-0005) : anneau à ponts (un trou par arc), feuille ; coins rentrants vifs ; ellipse en biarcs à 0,002 mm.
- Spirale logarithmique, anneaux polygonaux (pas entre côtés parallèles), grille ondulée à pas curviligne (table d'abscisse curviligne, Simpson) : ADR-0013.
- Pas lié à la taille : diamètre du cercle circonscrit comme référence, espacement local lu à la taille locale (ADR-0014).

**Vérification.** 247 tests ; FreeCAD relit les STEP du maillage, des rayons et des six formes (un solide valide chacun). Extension Chrome indisponible : interface contrôlée par captures de Chrome sans fenêtre piloté en CDP (1440 et 1100 px, thèmes sombre et clair).

**Défauts corrigés pendant la vérification.** Contrôles segmentés qui débordaient du panneau (spirale, rayons) et barre de défilement horizontale : boutons dimensionnés à leur texte, sélecteurs longs en pleine largeur ; libellés tronqués raccourcis (« Pas radial », « Pointes », « Bras », « Anneau », « Largeur pont »).

**Non fait.** Vérifications de l'utilisateur (actions FabBoard), découpes réelles.

## 2026-12-01 — v1.2 : générateurs organiques

**Choix.**
- Turing : Gray-Scott en f32, pochoir 3 × 3 à poids positifs (anisotropie ≤ 5,8), sinus et cosinus polynomiaux pour le déterminisme natif / wasm ; simulation dans son propre étage de cache, seuil par quantiles (taux visé sans resimuler) ; découpe toujours au contour ; îlots rattachés au contour qui les entoure (ADR-0015). `metrics::measure_regions` pour mesurer les nervures entre contours libres.
- Nervures : colonisation de l'espace, largeur selon la longueur restante jusqu'à la pointe la plus lointaine, élagage exact final (aucun îlot, écart ≥ nervure minimale) ; rubans de `flow::ribbon_widths` (ADR-0016).
- Truchet : tirage par indices entiers de tuile (et non par position calculée) pour un tirage identique natif / wasm ; arrêt à pont / 2 du bord sur l'axe de la fente (ADR-0017).
- Le long du contour : zone rognée pas à pas (i_overlay) avec simplification à 0,002 mm ; retrait de la première rangée d'un demi-pas par défaut (ajout à la spécification : une rangée posée sur le contour serait retirée en mode « entiers ») ; perforations trop serrées non posées et signalées (ADR-0018).
- Barre d'outils du canevas : paliers de compactage mesurés (zoom réduit, outils secondaires dans « Plus d'outils », onglets en menu).

**Vérification.** 299 tests ; FreeCAD relit les STEP des quatre dispositions ; empreintes identiques natif / wasm ; temps mesurés dans Chrome sans fenêtre : Turing 0,4 à 0,6 s (200 × 150, échelle 4), nervures 16 à 70 ms, contour de 5 000 sommets 1,1 s. Captures des quatre dispositions à 1440 et 1100 px.

**Limites.** STEP du labyrinthe lourds (contours facettisés) ; pas de solveur pour les nervures ; le côté de tuile du Truchet ne permet d'approcher le taux visé que par paliers.

## 2026-12-01 — v1.3 : raffinements et galerie

**Choix.**
- Lignes fluides : les règles v1.3 (nervure garantie entre rubans, pas de ligne refermée en anneau) s'appliquent dès qu'un réglage v1.3 est présent ; un ancien projet garde le semis et le code d'origine. Trigonométrie polynomiale (`cos_sin_deg`, `atan2_deg`) : la première version avec `sin` / `atan2` de la bibliothèque différait entre natif et wasm sur un projet (ADR-0009).
- Voronoï étiré : cellules calculées dans l'espace comprimé puis ramenées ; nervure et congé appliqués sur la plaque ; la taille de cellule reste celle d'une cellule ronde de même aire.
- Image : niveaux → gamma → seuil, puis inversion, contraste, tout ou rien ; contours par Sobel après flou, normalisés au maximum, élargis par chanfrein (ADR-0006). La case « Seuil » de l'image devient « Tout ou rien ».
- Aperçu en situation : interface seulement ; homographie (Hartley), contours exacts projetés, cercles en ellipses tangentes sous 0,2 px d'écart ; photo réduite à 2 560 px pour l'affichage, pleine résolution à l'export ; IndexedDB (ADR-0019). Premier outillage de tests TypeScript (`npm test`).
- Galerie : facteur d'échelle amorti (racine quatrième du rapport des aires) et nervures fixes, plutôt que la règle des préréglages qui affinait trop les petites plaques (ADR-0020).

**Vérification.** 335 tests Rust, 10 tests TypeScript ; empreintes natif / wasm identiques ; FreeCAD sur les STEP du Voronoï étiré et du tourbillon ; tous les motifs de la galerie sains sur 200 × 150 et sur un disque de 120 mm ; vignettes en 0,83 s à froid ; aperçu en situation fluide (16,7 ms par image en déplaçant un coin) ; captures à 1440 et 1100 px.

**Limites.** Contours d'image normalisés au maximum global (un pixel isolé affaiblit les autres) ; labyrinthe de la galerie avec îlots signalés ; aperçu en situation non mesuré dans le WebView de l'application de bureau.

## 2026-12-01 — v1.4 : gravure et guilloché

**Choix.**
- Couche de gravure : `Project.engraving` (calques, avance, tolérance), étage de pipeline en cache après la découpe ; découpe des traits maison (i_overlay fusionnait les traits qui se croisent) ; obstacles tracés à l'extérieur du contour exact pour garantir la garde ; ordre au plus proche voisin avec sens alterné ; DXF `ENGRAVE` (couleur 7) et SVG `engrave` (`#000000`) avant les découpes (ADR-0021).
- Générateurs : formules dans l'ADR-0022 ; module `trig` (cos, sin, atan2, exp, ln, pow sans libm) pour des empreintes identiques natif / wasm (57 projets comparés) ; mesure des traits trop proches par grille, en ignorant les familles qui se croisent.
- Modulation : canaux suivis calque par calque ; écart intégré le long de la normale sur une grille de colonnes, ondulation bornée là où deux traits se croiseraient (signalé) ; mélange seulement entre générateurs de même nature (ADR-0023). `field` et `raster` passent aussi par `trig`.
- Chemin guilloché : courbes prises avant l'évitement des perforations (pas de dépendance circulaire), échantillonnées à 0,8 µm ; conversion en tracés à géométrie identique (ADR-0024).

**Vérification.** 405 tests Rust, 10 TypeScript ; FreeCAD sur la façade d'enceinte (1 solide, volume exact) ; captures de chaque générateur, du portrait et de la façade à 1440 et 1100 px.

**Défauts corrigés pendant la vérification.** Bouton Préréglages et nom du générateur tronqués à 1100 px (tirage en icône, sélecteur en pleine largeur) ; « -0,0 % » affiché sans perforation.

**Limites.** Gravure absente du STEP ; DXF lourds pour les gravures denses ; conversion en tracés très chargée en nœuds ; portrait à juger à l'œil et à la gravure.

## 2026-12-02 — v1.5 : ergonomie

Audit UX complet (skill `ux-modern-expert`) : 31 captures, passe d'accessibilité dans la page, calcul des contrastes des jetons ; 17 améliorations regroupées en 11 éléments (R-039 à R-049), spécifiées, validées et développées en 7 lots.

**Choix.**
- Contrastes : `--text-muted` #8c8c8c et bouton principal `--accent-strong` #2b74c9 en sombre ; `--border-control` à 3:1 ; ratios vérifiés par un test qui lit `app.css`. Les valeurs sont reportées dans la skill fab-design-system, kit de démarrage compris.
- Saisie : la valeur tapée part au moteur (« −20 mm n'est pas accepté ») ; les gestes (flèches, libellé) gardent les bornes ; un plantage sur une plaque de largeur négative est corrigé ; les curseurs de script hors bornes sont signalés au lieu d'être bridés.
- Clavier : `use:roving` (un arrêt par groupe, option spatiale pour les grilles), zones F6, lien d'évitement, `main` et `h2`, régions `aria-live` polie et assertive.
- Divulgation : `Disclosure` avec résumé non neutre et mémoire par poste. Quatre ajouts à la spécification pour passer sous 1 100 px : zone perforée repliée, Gravure repliée sans calque, Perforer dans l'en-tête de la Disposition, import de contour avec Libre seulement.
- Onglets : Fixations et Morphing, 7 onglets toujours visibles à la même place (atténués avec la raison), pastille au lieu du compteur ; Gravure ouvre la section ⑥. Conséquence : Image, Bruit et Règle passent dans « … » à 1440 px.
- Inspecteur : zone haute qui défile, Mesures, Gravure et Messages fixées en bas ; canaux actifs seulement et « Agir aussi sur » ; `Controller.name` facultatif, ignoré par les clés de cache.
- Sélecteurs illustrés : module `thumbs` (vignettes de disposition et de générateur), cartes groupées, navigation spatiale (ADR-0025).
- Export : ligne de contrôle (îlots, puis dépouille, puis nervures), ⌘E, « Projet FabVents » retiré du menu Exporter ; aide en 8 étapes, bulles de premier lancement non modales.

**Vérification.** 422 tests Rust, 100 tests TypeScript ; vérifications dans la page par le pilote Chromium sans fenêtre de Playwright (le Chrome du poste ne démarre plus en mode sans fenêtre depuis sa mise à jour) : contrastes, cibles ≥ 24 px, hauteur du panneau, tabulations, onglets, rappel avant export, bulles.

**Non fait.** VoiceOver, application de bureau (lien de l'aide dans la vue web Tauri, ⌘E qui écrit dans le dernier dossier).
