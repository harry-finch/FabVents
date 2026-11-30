<!-- Généré par FabBoard depuis roadmap/ : ne pas modifier à la main. -->

**But de la v1.0** : une application de bureau (et une version web sans installation) qui reprend les fonctions utiles de SolidVents pour les makers et les fablabs : motifs de perforation paramétriques pilotés par des contrôleurs posés sur le canevas, contrôles de fabrication, exports laser / CNC (SVG, DXF) et CAO (STEP). Sans compte ni abonnement : les fonctions « Pro » de SolidVents sont incluses.

**Principes** (détail dans [AGENTS.md](AGENTS.md)) :

- moteur Rust pur et déterministe (`fabvents-core`), testé, sans IO ni interface ;
- même écosystème que FabSpeed : Svelte 5, jetons *Professional Workshop UI*, français et anglais, thème sombre de référence et thème clair, Tauri pour le bureau ;
- les valeurs saisies ne sont jamais corrigées en silence : le moteur signale, l'interface montre ;
- millimètres en interne, pouces à l'affichage ;
- un jalon = une version testable, livrée avec sa liste de vérifications.

La source fonctionnelle est l'inventaire de [docs/FEATURES.md](docs/FEATURES.md) (chaque fonction y a son identifiant et son jalon).

**Avancement : 7 livrés sur 33** (21 %)

## Restant à faire

1. **[R-008 v1.0 — Publication : builds et release GitHub](roadmap/items/R-008-v1-0-installeurs-signes-documentation-et-tests.md)** · À tester · jalon v1.0
   Release GitHub v1.0.0 en brouillon : application de bureau pour macOS (Apple Silicon), Windows et Linux, construite par un workflow sur tag, installeurs non signés.
2. **[R-013 v1.0 — Documentation utilisateur FR / EN](roadmap/items/R-013-v1-0-documentation-utilisateur-fr-en.md)** · Idée · jalon v1.0
   Documentation utilisateur en français et en anglais, issue du découpage de R-008.
3. **[R-014 v1.0 — Tests de bout en bout de l'interface](roadmap/items/R-014-v1-0-tests-de-bout-en-bout-de-l-interface.md)** · Idée · jalon v1.0
   Tests de bout en bout de l'interface, issus du découpage de R-008.
4. **[R-015 Contrôleur Bruit et dispersion](roadmap/items/R-015-controleur-bruit.md)** · Spécifiée · jalon v1.1
   Un contrôleur Bruit qui fait varier doucement taille, espacement, angle ou forme sur toute la plaque, et une dispersion aléatoire trou par trou, reproductibles par leur graine.
5. **[R-016 Répétition des contrôleurs (bandes, vagues, ondes)](roadmap/items/R-016-repetition-des-controleurs-bandes-vagues-ondes.md)** · Spécifiée · jalon v1.1
   Option qui rend périodique le dégradé d'un contrôleur : ondes concentriques, bandes parallèles ou qui suivent une courbe.
6. **[R-017 Disposition Maillage (nid d'abeille à nervure réglée)](roadmap/items/R-017-disposition-maillage-nid-d-abeille-a-nervure.md)** · Spécifiée · jalon v1.1
   Réseau de cellules hexagonales, carrées, triangulaires ou en losange où l'on règle la nervure, pas la taille du trou.
7. **[R-018 Disposition Rayons (réseau polaire)](roadmap/items/R-018-disposition-rayons-reseau-polaire.md)** · Spécifiée · jalon v1.1
   Anneaux dont les perforations sont alignées sur des rayons, nombre fixe ou doublé, avec torsion : grilles de haut-parleur et rosaces.
8. **[R-019 Alternance en damier sur la grille](roadmap/items/R-019-alternance-en-damier-sur-la-grille.md)** · Spécifiée · jalon v1.1
   Rotation et décalage alternés une case sur deux, par rangée ou par colonne : vannerie de fentes, triangles alternés.
9. **[R-020 Nouvelles formes : anneau à ponts, losange, croix, chevron, ellipse, feuille](roadmap/items/R-020-nouvelles-formes-anneau-a-ponts-losange-croix.md)** · Spécifiée · jalon v1.1
   Six formes simples de plus, à contours exacts ; l'anneau est interrompu par des ponts pour que son centre tienne.
10. **[R-029 Spirale logarithmique et anneaux polygonaux](roadmap/items/R-029-spirale-logarithmique-et-anneaux-polygonaux.md)** · Spécifiée · jalon v1.1
   Spirale qui s'ouvre de plus en plus vite, avec un espacement autosimilaire possible, et anneaux carrés, hexagonaux ou polygonaux.
11. **[R-030 Grille ondulée](roadmap/items/R-030-grille-ondulee.md)** · Spécifiée · jalon v1.1
   Les rangées de la grille suivent une sinusoïde (amplitude, longueur d'onde, déphasage), à pas constant le long de la vague.
12. **[R-031 Pas lié à la taille (proportionnel ou écart constant)](roadmap/items/R-031-pas-lie-a-la-taille-proportionnel-ou-ecart.md)** · Spécifiée · jalon v1.1
   Le pas suit la taille des trous, en facteur ou avec une nervure constante, pour garder les proportions quand la taille change.
13. **[R-021 Disposition Labyrinthe de Turing](roadmap/items/R-021-disposition-labyrinthe-de-turing.md)** · Spécifiée · jalon v1.2
   Labyrinthes, empreintes et bandes par réaction-diffusion, orientés et mis à l'échelle localement par les contrôleurs.
14. **[R-022 Disposition Nervures de feuille](roadmap/items/R-022-disposition-nervures-de-feuille.md)** · Spécifiée · jalon v1.2
   Fentes ramifiées et effilées qui poussent depuis des racines, sans îlot par construction.
15. **[R-023 Disposition Truchet](roadmap/items/R-023-disposition-truchet.md)** · Spécifiée · jalon v1.2
   Labyrinthe de fentes en quarts de cercle orientés au hasard ou par une image, interrompus par des ponts pour éviter les îlots.
16. **[R-024 Disposition Le long du contour](roadmap/items/R-024-disposition-le-long-du-contour.md)** · Spécifiée · jalon v1.2
   Rangées de perforations parallèles au contour de la zone utile, y compris un contour libre importé.
17. **[R-025 Lignes fluides : turbulence, ondulation, tourbillon](roadmap/items/R-025-lignes-fluides-turbulence-ondulation-tourbillon.md)** · Spécifiée · jalon v1.3
   Turbulence, ondulation et direction autour d'un centre pour les lignes fluides, avec un semis qui comble les zones vides.
18. **[R-026 Voronoï étiré](roadmap/items/R-026-voronoi-etire.md)** · Spécifiée · jalon v1.3
   Cellules de Voronoï allongées dans une direction (bois, écorce), nervure exacte conservée.
19. **[R-027 Image : gamma, seuil, niveaux et contours](roadmap/items/R-027-image-gamma-seuil-niveaux-et-contours.md)** · Spécifiée · jalon v1.3
   Réglages de l'image pour des logos lisibles, et mode Contours où la force des bords pilote un canal.
20. **[R-032 Aperçu en situation sur photo](roadmap/items/R-032-apercu-en-situation-sur-photo.md)** · Spécifiée · jalon v1.3
   Poser la plaque en perspective sur la photo d'un mur ou d'un meuble, avec la matière, le fond ou un rétroéclairage, et exporter l'image.
21. **[R-028 Galerie de motifs intégrée](roadmap/items/R-028-galerie-de-motifs-integree.md)** · Spécifiée · jalon v1.3
   Une douzaine de motifs prêts à l'emploi dans le menu Fichier, adaptés à la plaque en cours, aussi dans la CLI et le MCP.
22. **[R-033 Couche de gravure (traits guillochés)](roadmap/items/R-033-couche-de-gravure-traits-guilloches.md)** · Spécifiée · jalon v1.4
   Nouvelle couche de traits gravés sur la plaque, avec masque en cadran, évitement des perforations, exports DXF / SVG / PNG ordonnés et temps de gravure estimé ; premier générateur : Vagues.
23. **[R-034 Générateurs guillochés et préréglages](roadmap/items/R-034-generateurs-guilloches-et-prereglages.md)** · Spécifiée · jalon v1.4
   Rosette, grain d'orge, moiré, rose des vents, soleil, spirales, spirographe et clous de Paris, avec une quinzaine de préréglages et un tirage au hasard reproductible.
24. **[R-035 Gravure modulée par les contrôleurs (portrait guilloché)](roadmap/items/R-035-gravure-modulee-par-les-controleurs-portrait.md)** · Spécifiée · jalon v1.4
   Les contrôleurs pilotent l'amplitude, l'écart, la phase et le mélange des traits gravés ; une image module l'amplitude pour un portrait façon billet de banque.
25. **[R-036 Perforations le long des courbes guillochées](roadmap/items/R-036-perforations-le-long-des-courbes-guillochees.md)** · Spécifiée · jalon v1.4
   La disposition Chemin prend pour source un générateur guilloché, lié ou non à un calque de gravure, pour des rosettes ou des spirographes de trous.
26. **[R-037 Rubans découpés le long des courbes guillochées](roadmap/items/R-037-rubans-decoupes-le-long-des-courbes-guillochees.md)** · Idée · jalon v1.4
   Découper en fentes les familles guillochées qui ne se croisent pas (vagues, soleil, spirales), avec des ponts pour les rosettes fermées.

## Actions à faire

- [ ] [A-006](roadmap/actions/A-006-installer-et-ouvrir-la-v1-0-0-sur-macos.md) Installer et ouvrir la v1.0.0 sur macOS (tester, R-008)
- [ ] [A-007](roadmap/actions/A-007-installer-et-ouvrir-la-v1-0-0-sur-windows.md) Installer et ouvrir la v1.0.0 sur Windows (tester, R-008)
- [ ] [A-008](roadmap/actions/A-008-installer-et-ouvrir-la-v1-0-0-sur-linux.md) Installer et ouvrir la v1.0.0 sur Linux (tester, R-008)
- [ ] [A-009](roadmap/actions/A-009-relire-les-notes-de-release-v1-0-0-et-lever-le.md) Relire les notes de release v1.0.0 et lever le brouillon (valider, R-008)

## Livré

### v0.1 : Tranche verticale

- [R-001 v0.1 — Tranche verticale (jalon 1)](roadmap/items/R-001-v0-1-tranche-verticale-jalon-1.md) · livrée le 2026-10-23
  Dessiner une grille de ventilation à trous de taille variable et l'envoyer à la découpeuse laser, de bout en bout.

### v0.2 : Dispositions et contrôleurs

- [R-002 v0.2 — Dispositions et contrôleurs (jalon 2)](roadmap/items/R-002-v0-2-dispositions-et-controleurs-jalon-2.md) · livrée le 2026-10-23
  Six nouvelles dispositions, contrôleurs courbe et image, canal Espacement, options de remplissage et de disparition, outil Règle.

### v0.3 : Contours et découpe

- [R-003 v0.3 — Contours et découpe (jalon 3)](roadmap/items/R-003-v0-3-contours-et-decoupe-jalon-3.md) · livrée le 2026-10-23
  Contours ellipse, importés ou dessinés, découpe au contour, trous de fixation et zones réservées, gabarits de ventilateurs, export PNG, zone perforée.

### v0.4 : Export STEP

- [R-004 v0.4 — Export STEP (jalon 4)](roadmap/items/R-004-v0-4-export-step-jalon-4.md) · livrée le 2026-11-06
  Plaque extrudée en B-Rep explicite, découpage en dalles, angle de dépouille, arcs exacts dans le DXF, fiches de validation.

### v0.5 : Voronoï et lignes fluides

- [R-005 v0.5 — Voronoï et lignes fluides (jalon 5)](roadmap/items/R-005-v0-5-voronoi-et-lignes-fluides-jalon-5.md) · livrée le 2026-11-06
  Disposition Voronoï à nervures d'épaisseur variable et disposition en lignes fluides (rubans d'épaisseur variable).

### v0.6 : Atelier de formes et morphing

- [R-006 v0.6 — Atelier de formes et morphing (jalon 6)](roadmap/items/R-006-v0-6-atelier-de-formes-et-morphing-jalon-6.md) · livrée le 2026-11-07
  Éditeur de formes (plume, Bézier, primitives cotées, symétries, calques) et canal Forme avec morphing.

### v0.7 : Bureau et automatisation

- [R-007 v0.7 — Bureau et automatisation (jalon 7)](roadmap/items/R-007-v0-7-bureau-et-automatisation-jalon-7.md) · livrée le 2026-11-16
  Application de bureau Tauri, bibliothèque de préréglages, CLI et serveur MCP, solveur de taux d'ouverture, dispositions scriptées.

## Écarté

- [R-009 v1.0 — Pièces d'exemple validées à l'atelier](roadmap/items/R-009-v1-0-pieces-d-exemple-validees-a-l-atelier.md)
  Pièces d'exemple fabriquées et validées : laser (contreplaqué 3 mm, acrylique), CNC (alu, MDF), impression 3D.
- [R-010 Wrap — projection d'un motif sur une face 3D courbe](roadmap/items/R-010-wrap-projection-d-un-motif-sur-une-face-3d.md)
  Projeter un motif sur une face 3D courbe d'un STEP importé. Hors périmètre de la v1.0, à réévaluer après.
- [R-011 Comptes, nuage, place de marché](roadmap/items/R-011-comptes-nuage-place-de-marche.md)
  Comptes utilisateur, nuage et place de marché. Hors périmètre de la v1.0, à réévaluer après.
- [R-012 Figure de FabVents dans l'application](roadmap/items/R-012-figure-de-fabvents-dans-l-application.md)
  Poser la figure de la plaque perforée (état vide de l'espace de travail, premier lancement, À propos), selon la skill fab-illustration-system. À spécifier.
