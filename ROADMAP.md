<!-- Généré par FabBoard depuis roadmap/ : ne pas modifier à la main. -->

**But de la v1.0** : une application de bureau (et une version web sans installation) qui reprend les fonctions utiles de SolidVents pour les makers et les fablabs : motifs de perforation paramétriques pilotés par des contrôleurs posés sur le canevas, contrôles de fabrication, exports laser / CNC (SVG, DXF) et CAO (STEP). Sans compte ni abonnement : les fonctions « Pro » de SolidVents sont incluses.

**Principes** (détail dans [AGENTS.md](AGENTS.md)) :

- moteur Rust pur et déterministe (`fabvents-core`), testé, sans IO ni interface ;
- même écosystème que FabSpeed : Svelte 5, jetons *Professional Workshop UI*, français et anglais, thème sombre de référence et thème clair, Tauri pour le bureau ;
- les valeurs saisies ne sont jamais corrigées en silence : le moteur signale, l'interface montre ;
- millimètres en interne, pouces à l'affichage ;
- un jalon = une version testable, livrée avec sa liste de vérifications.

La source fonctionnelle est l'inventaire de [docs/FEATURES.md](docs/FEATURES.md) (chaque fonction y a son identifiant et son jalon).

**Avancement : 7 livrés sur 48** (15 %)

## Restant à faire

1. **[R-008 v1.0 — Publication : builds et release GitHub](roadmap/items/R-008-v1-0-installeurs-signes-documentation-et-tests.md)** · À tester · jalon v1.0
   Release GitHub v1.0.0 en brouillon : application de bureau pour macOS (Apple Silicon), Windows et Linux, construite par un workflow sur tag, installeurs non signés.
2. **[R-015 Contrôleur Bruit et dispersion](roadmap/items/R-015-controleur-bruit.md)** · À tester · jalon v1.1
   Un contrôleur Bruit qui fait varier doucement taille, espacement, angle ou forme sur toute la plaque, et une dispersion aléatoire trou par trou, reproductibles par leur graine.
3. **[R-016 Répétition des contrôleurs (bandes, vagues, ondes)](roadmap/items/R-016-repetition-des-controleurs-bandes-vagues-ondes.md)** · À tester · jalon v1.1
   Option qui rend périodique le dégradé d'un contrôleur : ondes concentriques, bandes parallèles ou qui suivent une courbe.
4. **[R-019 Alternance en damier sur la grille](roadmap/items/R-019-alternance-en-damier-sur-la-grille.md)** · À tester · jalon v1.1
   Rotation et décalage alternés une case sur deux, par rangée ou par colonne : vannerie de fentes, triangles alternés.
5. **[R-017 Disposition Maillage (nid d'abeille à nervure réglée)](roadmap/items/R-017-disposition-maillage-nid-d-abeille-a-nervure.md)** · À tester · jalon v1.1
   Réseau de cellules hexagonales, carrées, triangulaires ou en losange où l'on règle la nervure, pas la taille du trou.
6. **[R-018 Disposition Rayons (réseau polaire)](roadmap/items/R-018-disposition-rayons-reseau-polaire.md)** · À tester · jalon v1.1
   Anneaux dont les perforations sont alignées sur des rayons, nombre fixe ou doublé, avec torsion : grilles de haut-parleur et rosaces.
7. **[R-020 Nouvelles formes : anneau à ponts, losange, croix, chevron, ellipse, feuille](roadmap/items/R-020-nouvelles-formes-anneau-a-ponts-losange-croix.md)** · À tester · jalon v1.1
   Six formes simples de plus, à contours exacts ; l'anneau est interrompu par des ponts pour que son centre tienne.
8. **[R-029 Spirale logarithmique et anneaux polygonaux](roadmap/items/R-029-spirale-logarithmique-et-anneaux-polygonaux.md)** · À tester · jalon v1.1
   Spirale qui s'ouvre de plus en plus vite, avec un espacement autosimilaire possible, et anneaux carrés, hexagonaux ou polygonaux.
9. **[R-030 Grille ondulée](roadmap/items/R-030-grille-ondulee.md)** · À tester · jalon v1.1
   Les rangées de la grille suivent une sinusoïde (amplitude, longueur d'onde, déphasage), à pas constant le long de la vague.
10. **[R-031 Pas lié à la taille (proportionnel ou écart constant)](roadmap/items/R-031-pas-lie-a-la-taille-proportionnel-ou-ecart.md)** · À tester · jalon v1.1
   Le pas suit la taille des trous, en facteur ou avec une nervure constante, pour garder les proportions quand la taille change.
11. **[R-021 Disposition Labyrinthe de Turing](roadmap/items/R-021-disposition-labyrinthe-de-turing.md)** · À tester · jalon v1.2
   Labyrinthes, empreintes et bandes par réaction-diffusion, orientés et mis à l'échelle localement par les contrôleurs.
12. **[R-022 Disposition Nervures de feuille](roadmap/items/R-022-disposition-nervures-de-feuille.md)** · À tester · jalon v1.2
   Fentes ramifiées et effilées qui poussent depuis des racines, sans îlot par construction.
13. **[R-023 Disposition Truchet](roadmap/items/R-023-disposition-truchet.md)** · À tester · jalon v1.2
   Labyrinthe de fentes en quarts de cercle orientés au hasard ou par une image, interrompus par des ponts pour éviter les îlots.
14. **[R-024 Disposition Le long du contour](roadmap/items/R-024-disposition-le-long-du-contour.md)** · À tester · jalon v1.2
   Rangées de perforations parallèles au contour de la zone utile, y compris un contour libre importé.
15. **[R-025 Lignes fluides : turbulence, ondulation, tourbillon](roadmap/items/R-025-lignes-fluides-turbulence-ondulation-tourbillon.md)** · À tester · jalon v1.3
   Turbulence, ondulation et direction autour d'un centre pour les lignes fluides, avec un semis qui comble les zones vides.
16. **[R-026 Voronoï étiré](roadmap/items/R-026-voronoi-etire.md)** · À tester · jalon v1.3
   Cellules de Voronoï allongées dans une direction (bois, écorce), nervure exacte conservée.
17. **[R-027 Image : gamma, seuil, niveaux et contours](roadmap/items/R-027-image-gamma-seuil-niveaux-et-contours.md)** · À tester · jalon v1.3
   Réglages de l'image pour des logos lisibles, et mode Contours où la force des bords pilote un canal.
18. **[R-032 Aperçu en situation sur photo](roadmap/items/R-032-apercu-en-situation-sur-photo.md)** · À tester · jalon v1.3
   Poser la plaque en perspective sur la photo d'un mur ou d'un meuble, avec la matière, le fond ou un rétroéclairage, et exporter l'image.
19. **[R-028 Galerie de motifs intégrée](roadmap/items/R-028-galerie-de-motifs-integree.md)** · À tester · jalon v1.3
   Une douzaine de motifs prêts à l'emploi dans le menu Fichier, adaptés à la plaque en cours, aussi dans la CLI et le MCP.
20. **[R-033 Couche de gravure (traits guillochés)](roadmap/items/R-033-couche-de-gravure-traits-guilloches.md)** · À tester · jalon v1.4
   Nouvelle couche de traits gravés sur la plaque, avec masque en cadran, évitement des perforations, exports DXF / SVG / PNG ordonnés et temps de gravure estimé ; premier générateur : Vagues.
21. **[R-034 Générateurs guillochés et préréglages](roadmap/items/R-034-generateurs-guilloches-et-prereglages.md)** · À tester · jalon v1.4
   Rosette, grain d'orge, moiré, rose des vents, soleil, spirales, spirographe et clous de Paris, avec une quinzaine de préréglages et un tirage au hasard reproductible.
22. **[R-035 Gravure modulée par les contrôleurs (portrait guilloché)](roadmap/items/R-035-gravure-modulee-par-les-controleurs-portrait.md)** · À tester · jalon v1.4
   Les contrôleurs pilotent l'amplitude, l'écart, la phase et le mélange des traits gravés ; une image module l'amplitude pour un portrait façon billet de banque.
23. **[R-036 Perforations le long des courbes guillochées](roadmap/items/R-036-perforations-le-long-des-courbes-guillochees.md)** · À tester · jalon v1.4
   La disposition Chemin prend pour source un générateur guilloché, lié ou non à un calque de gravure, pour des rosettes ou des spirographes de trous.
24. **[R-038 Plaque sans perforation (gravure seule)](roadmap/items/R-038-plaque-sans-perforation-gravure-seule.md)** · À tester · jalon v1.4
   Une case Perforer dans la section Disposition : décochée, la plaque n'a plus de perforation et garde sa gravure, ses réglages de motif étant conservés.
25. **[R-039 Contrastes et cibles conformes (AA)](roadmap/items/R-039-contrastes-et-cibles-conformes-aa.md)** · À tester · jalon v1.5
   Texte atténué et bouton principal au contraste AA en thème sombre, bords de champs visibles, cibles d'au moins 24 px, jetons documentés dans le design system.
26. **[R-040 Retouches d'interface relevées par l'audit](roadmap/items/R-040-retouches-d-interface-relevees-par-l-audit.md)** · À tester · jalon v1.5
   Sélecteurs à 4 options en 2 × 2, doublons de texte retirés, aides exactes, bascules de gravure en cases à cocher, garde-fous et pied de l'atelier de formes.
27. **[R-041 Saisie non bridée dans les champs](roadmap/items/R-041-saisie-non-bridee-dans-les-champs.md)** · À tester · jalon v1.5
   Une valeur tapée hors bornes est transmise au moteur et signalée telle quelle, au lieu d'être ramenée en silence au minimum.
28. **[R-042 Clavier et lecteur d'écran](roadmap/items/R-042-clavier-et-lecteur-d-ecran.md)** · À tester · jalon v1.5
   Une tabulation par groupe et les flèches dedans, F6 entre les zones, zone principale et titres déclarés, messages du moteur annoncés.
29. **[R-043 Panneau Motif plus court (divulgation progressive)](roadmap/items/R-043-panneau-motif-plus-court-divulgation-progressive.md)** · À tester · jalon v1.5
   Variations, forme cible, mode de pas et export STEP repliés avec un résumé quand ils sont actifs : le panneau tient en moins de 1 100 px.
30. **[R-044 Onglets et sections sans collision](roadmap/items/R-044-onglets-et-sections-sans-collision.md)** · À tester · jalon v1.5
   Onglets du canevas renommés (Fixations, Morphing), stables d'une disposition à l'autre, et liés aux sections du panneau (Gravure).
31. **[R-045 Mesures toujours visibles](roadmap/items/R-045-mesures-toujours-visibles.md)** · À tester · jalon v1.5
   Mesures fixées en bas de l'inspecteur, taux d'ouverture et nervure dans la barre d'état, mesures adaptées à la disposition.
32. **[R-048 Inspecteur de contrôleur épuré](roadmap/items/R-048-inspecteur-de-controleur-epure.md)** · À tester · jalon v1.5
   Seuls les canaux actifs sont dépliés, une ligne « Agir aussi sur » ajoute un canal, et les contrôleurs peuvent être renommés.
33. **[R-046 Sélecteurs illustrés et groupés](roadmap/items/R-046-selecteurs-illustres-et-groupes.md)** · À tester · jalon v1.5
   Dispositions et générateurs groupés par famille avec vignettes du moteur ; nom de la forme choisie affiché sous la grille.
34. **[R-047 Contrôle avant export et réexport rapide](roadmap/items/R-047-controle-avant-export-et-reexport-rapide.md)** · À tester · jalon v1.5
   Le menu Exporter rappelle les avertissements (îlots, nervures fines) et ⌘E réexporte le dernier format.
35. **[R-049 Aide à jour et premier lancement guidé](roadmap/items/R-049-aide-a-jour-et-premier-lancement-guide.md)** · À tester · jalon v1.5
   Aide réécrite pour les fonctions v1.1–v1.4 et trois bulles discrètes au premier lancement, rejouables depuis l'aide.
36. **[R-050 Vagues distordues (gravure)](roadmap/items/R-050-vagues-distordues-gravure.md)** · À tester · jalon v1.4
   Le générateur Vagues reçoit une distorsion par bruit lisse : lignes organiques, façon courbes de niveau, qui se resserrent sans jamais se croiser.
37. **[R-051 Truchet gravé (traits continus)](roadmap/items/R-051-truchet-grave-traits-continus.md)** · À tester · jalon v1.4
   Nouveau générateur de gravure : labyrinthe de quarts de cercle raccordés en traits continus (boucles et méandres), avec symétrie et pilotage par image.
38. **[R-052 Truchet gravé : bord fermé](roadmap/items/R-052-truchet-grave-bord-ferme.md)** · À tester · jalon v1.4
   Option qui ne garde que des tuiles entières et referme les extrémités du bord deux par deux : toutes les courbes deviennent des boucles fermées, réseau ajustable au masque.
39. **[R-037 Rubans découpés le long des courbes guillochées](roadmap/items/R-037-rubans-decoupes-le-long-des-courbes-guillochees.md)** · Idée · jalon v1.4
   Découper en fentes les familles guillochées qui ne se croisent pas (vagues, soleil, spirales), avec des ponts pour les rosettes fermées.
40. **[R-014 v1.0 — Tests de bout en bout de l'interface](roadmap/items/R-014-v1-0-tests-de-bout-en-bout-de-l-interface.md)** · Idée · jalon v1.0
   Tests de bout en bout de l'interface, issus du découpage de R-008.
41. **[R-013 v1.0 — Documentation utilisateur FR / EN](roadmap/items/R-013-v1-0-documentation-utilisateur-fr-en.md)** · Idée · jalon v1.0
   Documentation utilisateur en français et en anglais, issue du découpage de R-008.

## Actions à faire

- [ ] [A-006](roadmap/actions/A-006-installer-et-ouvrir-la-v1-0-0-sur-macos.md) Installer et ouvrir la v1.0.0 sur macOS (tester, R-008)
- [ ] [A-007](roadmap/actions/A-007-installer-et-ouvrir-la-v1-0-0-sur-windows.md) Installer et ouvrir la v1.0.0 sur Windows (tester, R-008)
- [ ] [A-008](roadmap/actions/A-008-installer-et-ouvrir-la-v1-0-0-sur-linux.md) Installer et ouvrir la v1.0.0 sur Linux (tester, R-008)
- [ ] [A-009](roadmap/actions/A-009-relire-les-notes-de-release-v1-0-0-et-lever-le.md) Relire les notes de release v1.0.0 et lever le brouillon (valider, R-008)
- [ ] [A-010](roadmap/actions/A-010-appliquer-un-bruit-sur-la-taille-d-une-grille.md) Appliquer un bruit sur la taille d'une grille hexagonale et juger le rendu organique. (tester, R-015)
- [ ] [A-011](roadmap/actions/A-011-piloter-l-angle-de-fentes-par-un-bruit-et-juger.md) Piloter l'angle de fentes par un bruit et juger le rendu. (tester, R-015)
- [ ] [A-012](roadmap/actions/A-012-disperser-l-angle-et-la-position-d-une-grille-de.md) Disperser l'angle et la position d'une grille de feuilles et juger le rendu. (tester, R-015)
- [ ] [A-013](roadmap/actions/A-013-creer-des-bandes-alternees-de-fentes.md) Créer des bandes alternées de fentes horizontales et verticales avec une ligne prolongée en créneau, et juger le résultat. (tester, R-016)
- [ ] [A-014](roadmap/actions/A-014-creer-des-ondes-concentriques-de-taille-autour-d.md) Créer des ondes concentriques de taille autour d'un point, et juger le résultat. (tester, R-016)
- [ ] [A-015](roadmap/actions/A-015-faire-un-nid-d-abeille-sur-un-gabarit-de.md) Faire un nid d'abeille sur un gabarit de ventilateur de 120 mm et juger le rendu. (tester, R-017)
- [ ] [A-016](roadmap/actions/A-016-decouper-ou-imprimer-une-petite-plaque-en.md) Découper ou imprimer une petite plaque en maillage et vérifier la nervure à l'atelier. (tester, R-017)
- [ ] [A-017](roadmap/actions/A-017-dessiner-une-grille-de-haut-parleur-de-100-mm-en.md) Dessiner une grille de haut-parleur de 100 mm en mode Doublement et juger le rendu. (tester, R-018)
- [ ] [A-018](roadmap/actions/A-018-composer-une-vannerie-de-fentes-et-une-mosaique.md) Composer une vannerie de fentes et une mosaïque de triangles alternés, et juger le rendu. (tester, R-019)
- [ ] [A-019](roadmap/actions/A-019-essayer-les-six-formes-sur-une-grille-et-juger.md) Essayer les six formes sur une grille et juger leur dessin. (tester, R-020)
- [ ] [A-020](roadmap/actions/A-020-decouper-une-plaque-d-anneaux-a-ponts-et.md) Découper une plaque d'anneaux à ponts et vérifier que les ponts tiennent. (tester, R-020)
- [ ] [A-021](roadmap/actions/A-021-composer-une-spirale-logarithmique-autosimilaire.md) Composer une spirale logarithmique autosimilaire et des anneaux carrés sur une plaque carrée, et juger le rendu. (tester, R-029)
- [ ] [A-022](roadmap/actions/A-022-composer-une-grille-de-fentes-ondulees-et.md) Composer une grille de fentes ondulées et orientées et juger le rendu. (tester, R-030)
- [ ] [A-023](roadmap/actions/A-023-regler-une-grille-en-ecart-constant-faire-varier.md) Régler une grille en écart constant, faire varier la taille et vérifier que la nervure reste celle demandée. (tester, R-031)
- [ ] [A-024](roadmap/actions/A-024-composer-un-labyrinthe-et-une-empreinte-orientee.md) Composer un labyrinthe et une empreinte orientée par une courbe, et juger le rendu. (tester, R-021)
- [ ] [A-025](roadmap/actions/A-025-mesurer-le-temps-de-calcul-sur-une-grande-plaque.md) Mesurer le temps de calcul sur une grande plaque dans l'application de bureau. (tester, R-021)
- [ ] [A-026](roadmap/actions/A-026-decouper-une-plaque-labyrinthe-et-verifier-la.md) Découper une plaque labyrinthe et vérifier la tenue des nervures. (tester, R-021)
- [ ] [A-027](roadmap/actions/A-027-composer-une-feuille-depuis-une-racine-en-bas-de.md) Composer une feuille depuis une racine en bas de plaque et juger le rendu. (tester, R-022)
- [ ] [A-028](roadmap/actions/A-028-decouper-une-plaque-en-nervures-et-verifier-sa.md) Découper une plaque en nervures et vérifier sa rigidité. (tester, R-022)
- [ ] [A-029](roadmap/actions/A-029-composer-un-truchet-aleatoire-et-un-truchet.md) Composer un Truchet aléatoire et un Truchet piloté par une image, et juger le rendu. (tester, R-023)
- [ ] [A-030](roadmap/actions/A-030-importer-un-contour-libre-et-le-remplir-le-long.md) Importer un contour libre et le remplir le long du contour, puis juger le rendu. (tester, R-024)
- [ ] [A-031](roadmap/actions/A-031-essayer-les-trois-prereglages-et-juger-leur.md) Essayer les trois préréglages et juger leur rendu. (tester, R-025)
- [ ] [A-032](roadmap/actions/A-032-composer-un-voronoi-etire-facon-bois-et-juger-le.md) Composer un Voronoï étiré façon bois et juger le rendu. (tester, R-026)
- [ ] [A-033](roadmap/actions/A-033-importer-un-logo-de-l-utilisateur-l-accentuer.md) Importer un logo de l'utilisateur, l'accentuer par le mode Contours et juger la lisibilité. (tester, R-027)
- [ ] [A-034](roadmap/actions/A-034-poser-un-claustra-sur-une-photo-de-mur-de-chez.md) Poser un claustra sur une photo de mur de chez vous et juger le réalisme du rendu. (tester, R-032)
- [ ] [A-035](roadmap/actions/A-035-essayer-le-retroeclairage-sur-un-caisson-et.md) Essayer le rétroéclairage sur un caisson et juger le rendu. (tester, R-032)
- [ ] [A-036](roadmap/actions/A-036-parcourir-la-galerie-et-dire-quels-motifs-garder.md) Parcourir la galerie et dire quels motifs garder, retoucher ou ajouter. (valider, R-028)
- [ ] [A-037](roadmap/actions/A-037-graver-des-vagues-sur-une-chute-au-laser-ou-a-la.md) Graver des vagues sur une chute au laser ou à la fraise en V depuis le DXF, et vérifier l'ordre gravure puis découpe. (tester, R-033)
- [ ] [A-038](roadmap/actions/A-038-ouvrir-le-svg-dans-lightburn-et-verifier-que-la.md) Ouvrir le SVG dans LightBurn et vérifier que la gravure arrive sur son propre calque. (tester, R-033)
- [ ] [A-039](roadmap/actions/A-039-tracer-une-gravure-seule-au-traceur-si-vous-en.md) Tracer une gravure seule au traceur, si vous en avez un. (tester, R-033)
- [ ] [A-040](roadmap/actions/A-040-parcourir-les-prereglages-et-dire-lesquels.md) Parcourir les préréglages et dire lesquels garder, retoucher ou ajouter. (valider, R-034)
- [ ] [A-041](roadmap/actions/A-041-graver-un-cadran-rosette-ou-grain-d-orge-et.md) Graver un cadran (rosette ou grain d'orge) et juger la finesse du rendu à l'atelier. (tester, R-034)
- [ ] [A-042](roadmap/actions/A-042-faire-un-portrait-guilloche-a-partir-d-une-photo.md) Faire un portrait guilloché à partir d'une photo de votre choix et juger sa lisibilité à l'écran. (tester, R-035)
- [ ] [A-043](roadmap/actions/A-043-graver-ce-portrait-et-juger-le-rendu-reel.md) Graver ce portrait et juger le rendu réel. (tester, R-035)
- [ ] [A-044](roadmap/actions/A-044-composer-une-facade-d-enceinte-avec-une-rosette.md) Composer une façade d'enceinte avec une rosette de trous accordée à un cadran gravé, et juger le rendu. (tester, R-036)
- [ ] [A-045](roadmap/actions/A-045-installer-le-build-macos-des-v1-1-a-v1-4.md) Installer le build macOS des v1.1 à v1.5 (tester)
- [ ] [A-046](roadmap/actions/A-046-faire-une-plaque-seulement-gravee-cadran.md) Faire une plaque seulement gravée (cadran guilloché) et l'exporter en DXF. (tester, R-038)
- [ ] [A-047](roadmap/actions/A-047-comparer-l-interface-avant-apres-en-theme-sombre.md) Comparer l'interface avant / après en thème sombre et juger la lisibilité et le rendu du bouton Exporter. (tester, R-039)
- [ ] [A-048](roadmap/actions/A-048-parcourir-l-application-a-1100-px-de-large-et.md) Parcourir l'application à 1100 px de large et signaler toute troncature ou doublon restant. (valider, R-040)
- [ ] [A-049](roadmap/actions/A-049-taper-une-valeur-negative-ou-nulle-dans-quelques.md) Taper une valeur négative ou nulle dans quelques champs et juger le message. (tester, R-041)
- [ ] [A-050](roadmap/actions/A-050-regler-une-plaque-complete-sans-souris-forme.md) Régler une plaque complète sans souris (forme, disposition, un contrôleur, export) et dire ce qui bloque. (tester, R-042)
- [ ] [A-051](roadmap/actions/A-051-si-possible-parcourir-l-application-avec.md) Si possible, parcourir l'application avec VoiceOver (⌘F5) quelques minutes. (tester, R-042)
- [ ] [A-052](roadmap/actions/A-052-refaire-quelques-motifs-habituels-et-dire-si-un.md) Refaire quelques motifs habituels et dire si un réglage manque à portée de main. (tester, R-043)
- [ ] [A-053](roadmap/actions/A-053-ajouter-un-trou-de-fixation-et-un-calque-de.md) Ajouter un trou de fixation et un calque de gravure en partant de zéro, et dire si le chemin est évident. (tester, R-044)
- [ ] [A-054](roadmap/actions/A-054-regler-un-controleur-avec-beaucoup-d-options-et.md) Régler un contrôleur avec beaucoup d'options et vérifier que le taux reste lisible pendant le réglage. (tester, R-045)
- [ ] [A-055](roadmap/actions/A-055-choisir-une-disposition-et-une-forme-que-vous.md) Choisir une disposition et une forme que vous connaissez mal, et dire si les vignettes et les noms aident. (tester, R-046)
- [ ] [A-056](roadmap/actions/A-056-exporter-une-plaque-avec-des-avertissements-puis.md) Exporter une plaque avec des avertissements, puis retoucher et réexporter avec ⌘E ; dire si le rappel est utile sans être gênant. (tester, R-047)
- [ ] [A-057](roadmap/actions/A-057-poser-un-controleur-qui-agit-sur-deux-canaux-et.md) Poser un contrôleur qui agit sur deux canaux et dire si l'inspecteur est plus clair. (tester, R-048)
- [ ] [A-058](roadmap/actions/A-058-relire-la-nouvelle-aide-et-les-trois-bulles-et.md) Relire la nouvelle aide et les trois bulles, et corriger le ton ou le contenu. (valider, R-049)
- [ ] [A-059](roadmap/actions/A-059-composer-un-champ-de-lignes-distordues.md) Composer un champ de lignes distordues comparable à votre exemple et juger le rendu. (tester, R-050)
- [ ] [A-060](roadmap/actions/A-060-graver-ou-tracer-une-petite-plaque-et-juger-la.md) Graver ou tracer une petite plaque et juger la finesse du résultat. (tester, R-050)
- [ ] [A-061](roadmap/actions/A-061-composer-un-labyrinthe-de-truchet-grave.md) Composer un labyrinthe de Truchet gravé comparable à votre exemple et juger le rendu. (tester, R-051)
- [ ] [A-062](roadmap/actions/A-062-graver-une-petite-plaque-et-verifier-que-les.md) Graver une petite plaque et vérifier que les traits sont continus. (tester, R-051)
- [ ] [A-063](roadmap/actions/A-063-graver-ou-tracer-une-plaque-truchet-sans.md) Graver ou tracer une plaque Truchet sans perforation et vérifier que toutes les courbes se referment au bord. (tester, R-052)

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
